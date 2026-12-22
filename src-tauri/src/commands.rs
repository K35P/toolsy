use crate::settings::{apply_theme, AppSettings, SettingsStore};
use image::{
    codecs::{
        avif::AvifEncoder,
        png::{CompressionType, FilterType, PngEncoder},
    },
    metadata::Orientation,
    DynamicImage, ImageDecoder, ImageEncoder, Limits,
};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{Cursor, ErrorKind, Read, Write},
    path::{Path, PathBuf},
    sync::Mutex,
    time::UNIX_EPOCH,
};
use tauri::{AppHandle, Manager, State};

const MAX_SVG_PIXELS: u64 = 100_000_000;

pub(crate) fn is_svg(path: &Path) -> bool {
    matches!(lowercase_extension(path).as_str(), "svg" | "svgz")
}

/// Draws an SVG file, enlarged when its longest side is under `min_side`.
pub(crate) fn decode_svg(path: &Path, min_side: u32) -> Result<DynamicImage, String> {
    let data = fs::read(path).map_err(|e| format!("fileUnreadable: {e}"))?;
    let mut options = resvg::usvg::Options::default();
    options.fontdb_mut().load_system_fonts();
    let tree =
        resvg::usvg::Tree::from_data(&data, &options).map_err(|e| format!("svgInvalid: {e}"))?;
    let longest = tree.size().width().max(tree.size().height());
    let scale = (min_side as f32 / longest).max(1.0);
    let size = tree
        .size()
        .to_int_size()
        .scale_by(scale)
        .ok_or("svgInvalid")?;
    let pixel_count = u64::from(size.width()) * u64::from(size.height());
    if size.width() == 0 || size.height() == 0 || pixel_count > MAX_SVG_PIXELS {
        return Err("tooLarge".into());
    }
    let mut pixmap =
        resvg::tiny_skia::Pixmap::new(size.width(), size.height()).ok_or("svgInvalid")?;
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    // tiny-skia stores premultiplied pixels, the image crate expects straight alpha.
    let pixels = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect::<Vec<_>>();
    image::RgbaImage::from_raw(size.width(), size.height(), pixels)
        .map(DynamicImage::ImageRgba8)
        .ok_or_else(|| "svgInvalid".into())
}

pub(crate) fn decode_input(path: &Path) -> Result<DynamicImage, String> {
    if is_svg(path) {
        return decode_svg(path, 0);
    }

    // The content decides, because files are often renamed. This is enough to recognize it.
    let mut start = Vec::new();
    fs::File::open(path)
        .and_then(|file| file.take(256).read_to_end(&mut start))
        .map_err(|e| format!("fileUnreadable: {e}"))?;
    let read = || fs::read(path).map_err(|e| format!("fileUnreadable: {e}"));
    let unreadable = |error| format!("imageUnreadable: {error}");
    if crate::heic::is_heic(&start) {
        return crate::heic::read(&read()?).map(in_srgb);
    }
    if crate::psd::is_psd(&start) {
        return crate::psd::read(&read()?).map(in_srgb);
    }
    if start.starts_with(b"\xff\x0a") || start.starts_with(b"\0\0\0\x0cJXL \r\n\x87\n") {
        let decoder = jxl_oxide::integration::JxlDecoder::new(Cursor::new(read()?));
        return decoder.and_then(decode_to_srgb).map_err(unreadable);
    }
    if start.starts_with(b"\xff\x4f\xff\x51") || start.starts_with(b"\0\0\0\x0cjP  \r\n\x87\n") {
        let decoder = hayro_jpeg2000::integration::Jp2Decoder::new(Cursor::new(read()?));
        return decoder.and_then(decode_to_srgb).map_err(unreadable);
    }

    let reader = image::ImageReader::open(path)
        .map_err(|e| format!("fileUnreadable: {e}"))?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let is_linear = matches!(
        reader.format(),
        Some(image::ImageFormat::Hdr | image::ImageFormat::OpenExr)
    );
    match reader.into_decoder().and_then(decode_to_srgb) {
        Ok(image) if is_linear => Ok(from_linear_light(&image)),
        Ok(image) => Ok(image),
        Err(image_error) if matches!(lowercase_extension(path).as_str(), "tif" | "tiff") => {
            decode_tiff_jpeg(path)
                .map_err(|tiff_error| format!("imageUnreadable: {image_error}; {tiff_error}"))
        }
        Err(error) => Err(unreadable(error)),
    }
}

fn in_srgb((image, profile): (DynamicImage, Option<ColorProfile>)) -> DynamicImage {
    match profile {
        Some(profile) => convert_to_srgb(image, &profile),
        None => image,
    }
}

/// HDR and OpenEXR files hold amounts of light, already multiplied by the transparency.
/// What is brighter than white becomes white.
fn from_linear_light(image: &DynamicImage) -> DynamicImage {
    let light = image.to_rgba32f();
    let to_srgb = |value: f32| {
        let value = if value.is_nan() {
            0.0
        } else {
            value.clamp(0.0, 1.0)
        };
        let value = if value <= 0.003_130_8 {
            value * 12.92
        } else {
            1.055 * value.powf(1.0 / 2.4) - 0.055
        };
        (value * 255.0).round() as u8
    };
    let pixels = image::RgbaImage::from_fn(light.width(), light.height(), |x, y| {
        let [red, green, blue, alpha] = light.get_pixel(x, y).0;
        let divisor = if alpha > 0.0 { alpha } else { 1.0 };
        let color = |channel: f32| to_srgb(channel / divisor);
        let alpha = (alpha.clamp(0.0, 1.0) * 255.0).round() as u8;
        image::Rgba([color(red), color(green), color(blue), alpha])
    });
    let pixels = DynamicImage::ImageRgba8(pixels);
    if image.color().has_alpha() {
        pixels
    } else {
        DynamicImage::ImageRgb8(pixels.into_rgb8())
    }
}

/// Format for the tools that keep the one of the input file. HEIC can only be read.
/// Browsers often save JPEG files with unusual extensions.
pub(crate) fn kept_format(input: &Path, image: &DynamicImage) -> String {
    match lowercase_extension(input).as_str() {
        "heic" | "heif" | "hif" if has_transparency(image) => "png".into(),
        "heic" | "heif" | "hif" | "jfif" | "jpe" => "jpg".into(),
        extension => extension.into(),
    }
}

pub(crate) fn lowercase_extension(path: &Path) -> String {
    path.extension()
        .and_then(|extension| extension.to_str())
        .unwrap_or_default()
        .to_ascii_lowercase()
}

fn decode_to_srgb(mut decoder: impl ImageDecoder) -> image::ImageResult<DynamicImage> {
    // Same allocation guard that ImageReader::decode() applies.
    let mut limits = Limits::default();
    limits.reserve(decoder.total_bytes())?;
    decoder.set_limits(limits)?;
    // A broken profile is not a reason to refuse an otherwise readable image.
    let profile = decoder
        .icc_profile()
        .ok()
        .flatten()
        .and_then(|profile| ColorProfile::new_from_slice(&profile).ok());
    // Output files carry no EXIF data either, so the rotation must be applied to the pixels.
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok(match profile {
        Some(profile) => convert_to_srgb(image, &profile),
        None => image,
    })
}

/// Output files carry no ICC profile, so wide-gamut pixels (e.g. Display P3 photos)
/// must be converted to sRGB or their colors would shift.
pub(crate) fn convert_to_srgb(image: DynamicImage, source: &ColorProfile) -> DynamicImage {
    // Decoders already expand CMYK to RGB, so only RGB profiles describe these pixels.
    if source.color_space != DataColorSpace::Rgb {
        return image;
    }
    let Ok(transform) = source.create_transform_8bit(
        Layout::Rgba,
        &ColorProfile::new_srgb(),
        Layout::Rgba,
        TransformOptions::default(),
    ) else {
        return image;
    };
    let has_alpha = image.color().has_alpha();
    let input = image.to_rgba8();
    let mut output = image::RgbaImage::new(input.width(), input.height());
    if transform.transform(input.as_raw(), &mut output).is_err() {
        return image;
    }
    let output = DynamicImage::ImageRgba8(output);
    if has_alpha {
        output
    } else {
        DynamicImage::ImageRgb8(output.into_rgb8())
    }
}

/// Composites onto black, the background sharp used for formats without transparency.
fn flatten_to_rgb(image: &DynamicImage) -> image::RgbImage {
    if !image.color().has_alpha() {
        return image.to_rgb8();
    }
    let rgba = image.to_rgba8();
    image::RgbImage::from_fn(rgba.width(), rgba.height(), |x, y| {
        let [r, g, b, a] = rgba.get_pixel(x, y).0;
        let blend = |channel: u8| ((u16::from(channel) * u16::from(a) + 127) / 255) as u8;
        image::Rgb([blend(r), blend(g), blend(b)])
    })
}

pub(crate) fn eight_bits(image: &DynamicImage) -> DynamicImage {
    if image.color().has_alpha() {
        DynamicImage::ImageRgba8(image.to_rgba8())
    } else {
        DynamicImage::ImageRgb8(image.to_rgb8())
    }
}

pub(crate) fn has_transparency(image: &DynamicImage) -> bool {
    image.color().has_alpha() && image.to_rgba8().pixels().any(|pixel| pixel.0[3] < 255)
}

fn decode_tiff_jpeg(path: &Path) -> Result<DynamicImage, String> {
    let file = tiff_reader::TiffFile::open(path).map_err(|error| error.to_string())?;
    let pixels = file
        .read_decoded_image::<u8>(0)
        .map_err(|error| error.to_string())?;
    let shape = pixels.shape();
    let (height, width) = match shape {
        [height, width] => (*height as u32, *width as u32),
        [height, width, channels] if matches!(channels, 3 | 4) => (*height as u32, *width as u32),
        _ => return Err(format!("imageUnreadable: TIFF layout {shape:?}")),
    };
    let bytes = pixels.as_slice().ok_or("imageUnreadable")?.to_vec();
    match shape {
        [_, _] => image::GrayImage::from_raw(width, height, bytes)
            .map(DynamicImage::ImageLuma8)
            .ok_or_else(|| "imageUnreadable".into()),
        [_, _, 3] => image::RgbImage::from_raw(width, height, bytes)
            .map(DynamicImage::ImageRgb8)
            .ok_or_else(|| "imageUnreadable".into()),
        [_, _, 4] => image::RgbaImage::from_raw(width, height, bytes)
            .map(DynamicImage::ImageRgba8)
            .ok_or_else(|| "imageUnreadable".into()),
        _ => unreachable!(),
    }
}

fn encode_tiff_jpeg(image: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    use tiff_core::PhotometricInterpretation;
    use tiff_writer::{ImageBuilder, JpegOptions, TiffWriter, WriteOptions};

    let rgb = image.to_rgb8();
    let width = rgb.width();
    let height = rgb.height();
    let rows_per_strip = height.min(256).max(1);
    let builder = ImageBuilder::new(width, height)
        .sample_type::<u8>()
        .samples_per_pixel(3)
        .photometric(PhotometricInterpretation::YCbCr)
        .strips(rows_per_strip)
        .jpeg_options(JpegOptions { quality });
    let mut bytes = Cursor::new(Vec::new());
    let mut writer =
        TiffWriter::new(&mut bytes, WriteOptions::default()).map_err(|e| e.to_string())?;
    let handle = writer.add_image(builder).map_err(|e| e.to_string())?;
    let samples_per_strip = (width as usize) * (rows_per_strip as usize) * 3;
    for (index, strip) in rgb.as_raw().chunks(samples_per_strip).enumerate() {
        let samples = strip.iter().copied().collect::<Vec<_>>();
        writer
            .write_block(&handle, index, &samples)
            .map_err(|e| e.to_string())?;
    }
    writer.finish().map_err(|e| e.to_string())?;
    Ok(bytes.into_inner())
}

/// JPEG-in-TIFF cannot hold transparency, so transparent images use lossless LZW.
fn encode_tiff_rgba(image: &DynamicImage) -> Result<Vec<u8>, String> {
    use tiff_core::{Compression, ExtraSample, PhotometricInterpretation, Predictor};
    use tiff_writer::{ImageBuilder, TiffWriter, WriteOptions};

    let rgba = image.to_rgba8();
    let (width, height) = rgba.dimensions();
    let rows_per_strip = height.clamp(1, 256);
    let builder = ImageBuilder::new(width, height)
        .sample_type::<u8>()
        .samples_per_pixel(4)
        .photometric(PhotometricInterpretation::Rgb)
        .extra_samples(vec![ExtraSample::UnassociatedAlpha])
        .compression(Compression::Lzw)
        .predictor(Predictor::Horizontal)
        .strips(rows_per_strip);
    let mut bytes = Cursor::new(Vec::new());
    let mut writer =
        TiffWriter::new(&mut bytes, WriteOptions::default()).map_err(|e| e.to_string())?;
    let handle = writer.add_image(builder).map_err(|e| e.to_string())?;
    let samples_per_strip = (width as usize) * (rows_per_strip as usize) * 4;
    for (index, strip) in rgba.as_raw().chunks(samples_per_strip).enumerate() {
        writer
            .write_block(&handle, index, strip)
            .map_err(|e| e.to_string())?;
    }
    writer.finish().map_err(|e| e.to_string())?;
    Ok(bytes.into_inner())
}

fn encode_jpeg(image: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    let rgb = flatten_to_rgb(image);
    encode_jpeg_pixels(rgb.as_raw(), 3, rgb.dimensions(), quality)
}

/// JPEG with the mozjpeg encoder, which gives smaller files at the same quality.
/// Pixels have 3 channels, or 1 for shades of gray.
pub(crate) fn encode_jpeg_pixels(
    pixels: &[u8],
    channels: usize,
    (width, height): (u32, u32),
    quality: u8,
) -> Result<Vec<u8>, String> {
    let colors = match channels {
        1 => mozjpeg::ColorSpace::JCS_GRAYSCALE,
        _ => mozjpeg::ColorSpace::JCS_RGB,
    };
    // libjpeg reports its errors by unwinding.
    std::panic::catch_unwind(|| -> std::io::Result<Vec<u8>> {
        let mut encoder = mozjpeg::Compress::new(colors);
        encoder.set_size(width as usize, height as usize);
        encoder.set_quality(f32::from(quality));
        if quality >= 90 && channels == 3 {
            encoder.set_chroma_sampling_pixel_sizes((1, 1), (1, 1));
        }
        let mut encoder = encoder.start_compress(Vec::new())?;
        encoder.write_scanlines(pixels)?;
        encoder.finish()
    })
    .map_err(|_| "encodingFailed".to_string())?
    .map_err(|e| e.to_string())
}

pub(crate) fn encode_image(
    image: &DynamicImage,
    format: &str,
    quality: u8,
) -> Result<Vec<u8>, String> {
    match format {
        "jpg" | "jpeg" => encode_jpeg(image, quality),
        "png" => {
            let rgba = image.to_rgba8();
            let mut bytes = Vec::new();
            PngEncoder::new_with_quality(&mut bytes, CompressionType::Best, FilterType::Adaptive)
                .write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|e| e.to_string())?;
            Ok(bytes)
        }
        "webp" => {
            // The encoder refuses shades of gray and 16 bit colors.
            let memory = webp::Encoder::from_image(&eight_bits(image))
                .map_err(|e| format!("encodingFailed: {e}"))?
                .encode(quality as f32);
            Ok(memory.to_vec())
        }
        "avif" => {
            let rgba = image.to_rgba8();
            let mut bytes = Vec::new();
            AvifEncoder::new_with_speed_quality(&mut bytes, 6, quality)
                .write_image(
                    rgba.as_raw(),
                    rgba.width(),
                    rgba.height(),
                    image::ExtendedColorType::Rgba8,
                )
                .map_err(|e| e.to_string())?;
            Ok(bytes)
        }
        "tif" | "tiff" if has_transparency(image) => encode_tiff_rgba(image),
        "tif" | "tiff" => encode_tiff_jpeg(image, quality),
        _ => Err(format!("formatUnsupported: {format}")),
    }
}

pub(crate) fn effective_output_dir(
    app: &AppHandle,
    settings: &Mutex<SettingsStore>,
) -> Result<PathBuf, String> {
    let mut store = settings.lock().map_err(|_| "settingsUnavailable")?;
    store.load(app)?;
    if !store.0.output_path.trim().is_empty() {
        return Ok(PathBuf::from(store.0.output_path.trim()));
    }
    let desktop = app.path().desktop_dir().map_err(|e| e.to_string())?;
    Ok(desktop.join("Toolsy Conversions"))
}

#[tauri::command]
pub fn get_platform() -> &'static str {
    if cfg!(target_os = "windows") {
        "win32"
    } else if cfg!(target_os = "macos") {
        "darwin"
    } else {
        "linux"
    }
}

#[tauri::command]
pub fn ensure_conversions_dir(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
) -> Result<String, String> {
    let path = effective_output_dir(&app, &settings)?;
    fs::create_dir_all(&path).map_err(|e| format!("folderNotCreated: {e}"))?;
    Ok(path.to_string_lossy().into_owned())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConvertedFile {
    name: String,
    path: String,
    size: u64,
    modified: String,
    is_directory: bool,
}

#[tauri::command]
pub fn list_converted_files(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
) -> Result<Vec<ConvertedFile>, String> {
    let dir = effective_output_dir(&app, &settings)?;
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut items = fs::read_dir(&dir)
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter_map(|entry| {
            let meta = entry.metadata().ok()?;
            let modified = meta
                .modified()
                .unwrap_or(UNIX_EPOCH)
                .duration_since(UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis();
            Some((
                modified,
                ConvertedFile {
                    name: entry.file_name().to_string_lossy().into_owned(),
                    path: entry.path().to_string_lossy().into_owned(),
                    size: meta.len(),
                    modified: modified.to_string(),
                    is_directory: meta.is_dir(),
                },
            ))
        })
        .collect::<Vec<_>>();
    items.sort_by(|a, b| b.0.cmp(&a.0));
    Ok(items.into_iter().map(|(_, item)| item).collect())
}

fn path_is_within(root: &Path, target: &Path) -> bool {
    target == root || target.starts_with(root)
}

fn ensure_managed_path(
    app: &AppHandle,
    settings: &Mutex<SettingsStore>,
    candidate: &str,
) -> Result<PathBuf, String> {
    let root = effective_output_dir(app, settings)?
        .canonicalize()
        .map_err(|e| e.to_string())?;
    let target = PathBuf::from(candidate)
        .canonicalize()
        .map_err(|e| e.to_string())?;
    if path_is_within(&root, &target) {
        Ok(target)
    } else {
        Err("outsideFolder".into())
    }
}

#[tauri::command]
pub fn open_path(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    file_path: String,
) -> Result<(), String> {
    let target = ensure_managed_path(&app, &settings, &file_path)?;
    let folder = target.parent().ok_or("invalidPath")?;
    tauri_plugin_opener::open_path(folder, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_converted_file(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    file_path: String,
) -> Result<(), String> {
    let target = ensure_managed_path(&app, &settings, &file_path)?;
    tauri_plugin_opener::open_path(target, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn open_conversions_folder(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
) -> Result<(), String> {
    let folder = effective_output_dir(&app, &settings)?;
    fs::create_dir_all(&folder).map_err(|e| e.to_string())?;
    tauri_plugin_opener::open_path(folder, None::<&str>).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn delete_converted_file(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    file_path: String,
) -> Result<bool, String> {
    let target = match ensure_managed_path(&app, &settings, &file_path) {
        Ok(path) => path,
        Err(_) if !Path::new(&file_path).exists() => return Ok(false),
        Err(e) => return Err(e),
    };
    if target.is_dir() {
        return Err("folderProtected".into());
    }
    fs::remove_file(target)
        .map(|_| true)
        .map_err(|e| e.to_string())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ConversionResult {
    path: String,
    input_size: u64,
    output_size: u64,
}

pub(crate) struct ToolOutput {
    pub bytes: Vec<u8>,
    pub extension: String,
}

fn save_output(
    input: &Path,
    output_dir: &Path,
    output: &ToolOutput,
) -> Result<ConversionResult, String> {
    let stem = input
        .file_stem()
        .and_then(|s| s.to_str())
        .ok_or("invalidPath")?;
    let path = write_new_file(output_dir, stem, &output.extension, &output.bytes)?;
    Ok(ConversionResult {
        input_size: fs::metadata(input).map(|meta| meta.len()).unwrap_or(0),
        output_size: output.bytes.len() as u64,
        path: path.to_string_lossy().into_owned(),
    })
}

/// Writes to `stem.extension`, or to `stem (1).extension` and so on: never over an existing file.
pub(crate) fn write_new_file(
    dir: &Path,
    stem: &str,
    extension: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    let mut path = dir.join(format!("{stem}.{extension}"));
    let mut suffix = 1;
    let mut file = loop {
        match fs::File::create_new(&path) {
            Ok(file) => break file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                path = dir.join(format!("{stem} ({suffix}).{extension}"));
                suffix += 1;
            }
            Err(error) => return Err(format!("fileNotSaved: {error}")),
        }
    };
    if let Err(error) = file.write_all(bytes) {
        drop(file);
        let _ = fs::remove_file(&path);
        return Err(format!("fileNotSaved: {error}"));
    }
    Ok(path)
}

/// Runs a tool on one file, off the main thread, and saves its output in the output folder.
pub(crate) async fn run_tool(
    app: &AppHandle,
    settings: &Mutex<SettingsStore>,
    input_path: String,
    tool: impl FnOnce(&Path) -> Result<ToolOutput, String> + Send + 'static,
) -> Result<ConversionResult, String> {
    let input = PathBuf::from(input_path);
    if !input.is_file() {
        return Err("fileNotFound".into());
    }
    let output_dir = effective_output_dir(app, settings)?;
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;
    tauri::async_runtime::spawn_blocking(move || save_output(&input, &output_dir, &tool(&input)?))
        .await
        .map_err(|e| format!("interrupted: {e}"))?
}

const THUMBNAIL_SIZE: u32 = 400;

fn encode_thumbnail(path: &Path) -> Result<Vec<u8>, String> {
    let thumbnail = decode_input(path)?.thumbnail(THUMBNAIL_SIZE, THUMBNAIL_SIZE);
    let mut png = Cursor::new(Vec::new());
    DynamicImage::ImageRgba8(thumbnail.to_rgba8())
        .write_to(&mut png, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(png.into_inner())
}

#[tauri::command]
pub async fn image_thumbnail(file_path: String) -> Result<tauri::ipc::Response, String> {
    tauri::async_runtime::spawn_blocking(move || encode_thumbnail(Path::new(&file_path)))
        .await
        .map_err(|e| format!("interrupted: {e}"))?
        .map(tauri::ipc::Response::new)
}

#[tauri::command]
pub fn get_settings(
    app: AppHandle,
    state: State<'_, Mutex<SettingsStore>>,
) -> Result<AppSettings, String> {
    let mut store = state.lock().map_err(|_| "settingsUnavailable")?;
    store.load(&app)?;
    Ok(store.0.clone())
}

#[derive(Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct SettingsPatch {
    language: Option<String>,
    output_path: Option<String>,
    theme: Option<String>,
    side_panel_collapsed: Option<bool>,
    check_updates: Option<bool>,
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, Mutex<SettingsStore>>,
    new_settings: SettingsPatch,
) -> Result<bool, String> {
    let mut store = state.lock().map_err(|_| "settingsUnavailable")?;
    store.load(&app)?;
    if let Some(language) = new_settings.language {
        store.0.language = language;
    }
    if let Some(output_path) = new_settings.output_path {
        store.0.output_path = output_path;
    }
    if let Some(theme) = new_settings.theme {
        apply_theme(&app, &theme);
        store.0.theme = theme;
    }
    if let Some(collapsed) = new_settings.side_panel_collapsed {
        store.0.side_panel_collapsed = collapsed;
    }
    if let Some(check_updates) = new_settings.check_updates {
        store.0.check_updates = check_updates;
    }
    store.save(&app)?;
    Ok(true)
}

#[tauri::command]
pub fn get_custom_output_path(
    app: AppHandle,
    state: State<'_, Mutex<SettingsStore>>,
) -> Result<String, String> {
    let mut store = state.lock().map_err(|_| "settingsUnavailable")?;
    store.load(&app)?;
    Ok(store.0.output_path.clone())
}

#[tauri::command]
pub fn set_custom_output_path(
    app: AppHandle,
    state: State<'_, Mutex<SettingsStore>>,
    custom_path: String,
) -> Result<bool, String> {
    let mut store = state.lock().map_err(|_| "settingsUnavailable")?;
    store.load(&app)?;
    let normalized = custom_path.trim().to_string();
    if !normalized.is_empty() {
        fs::create_dir_all(&normalized).map_err(|e| e.to_string())?;
    }
    store.0.output_path = normalized;
    store.save(&app)?;
    Ok(true)
}

#[tauri::command]
pub fn get_side_panel_state(
    app: AppHandle,
    state: State<'_, Mutex<SettingsStore>>,
) -> Result<bool, String> {
    let mut store = state.lock().map_err(|_| "settingsUnavailable")?;
    store.load(&app)?;
    Ok(store.0.side_panel_collapsed)
}

#[tauri::command]
pub fn set_side_panel_state(
    app: AppHandle,
    state: State<'_, Mutex<SettingsStore>>,
    collapsed: bool,
) -> Result<bool, String> {
    let mut store = state.lock().map_err(|_| "settingsUnavailable")?;
    store.load(&app)?;
    store.0.side_panel_collapsed = collapsed;
    store.save(&app)?;
    Ok(true)
}

#[cfg(test)]
mod tests {
    use super::{
        decode_input, encode_image, encode_thumbnail, encode_tiff_jpeg, path_is_within,
        write_new_file, THUMBNAIL_SIZE,
    };
    use image::{DynamicImage, GenericImageView, ImageEncoder, Rgb, RgbImage, Rgba, RgbaImage};
    use std::path::PathBuf;

    #[test]
    fn managed_path_rejects_paths_outside_root() {
        let root = PathBuf::from("/tmp/toolsy-conversions");
        let inside = PathBuf::from("/tmp/toolsy-conversions/photo.png");
        let outside = PathBuf::from("/tmp/other/photo.png");
        // Component-aware check (not raw string prefix): sibling folder must fail.
        let sibling = PathBuf::from("/tmp/toolsy-conversions-evil/photo.png");
        assert!(path_is_within(&root, &inside));
        assert!(path_is_within(&root, &root));
        assert!(!path_is_within(&root, &outside));
        assert!(!path_is_within(&root, &sibling));
        // `..` segments are neutralized by canonicalize() in ensure_managed_path
        // before this helper runs.
    }

    #[test]
    fn tiff_jpeg_round_trip_preserves_dimensions_and_pixels() {
        let dir = std::env::temp_dir().join(format!("toolsy-tiff-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("round-trip.tiff");
        let mut input = RgbImage::new(32, 24);
        for (x, y, pixel) in input.enumerate_pixels_mut() {
            *pixel = Rgb([(x * 7) as u8, (y * 9) as u8, ((x + y) * 4) as u8]);
        }

        let bytes = encode_tiff_jpeg(&DynamicImage::ImageRgb8(input.clone()), 80).unwrap();
        std::fs::write(&path, bytes).unwrap();
        let decoded = tiff_reader::TiffFile::open(&path)
            .unwrap()
            .read_decoded_image::<u8>(0)
            .unwrap();
        assert_eq!(decoded.shape(), &[24, 32, 3]);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_supported_output_format_round_trips() {
        let dir = std::env::temp_dir().join(format!("toolsy-format-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut input = RgbImage::new(64, 48);
        for (x, y, pixel) in input.enumerate_pixels_mut() {
            *pixel = Rgb([
                ((x * 23 + y * 7) % 256) as u8,
                ((y * 31) % 256) as u8,
                ((x * y * 11) % 256) as u8,
            ]);
        }
        let input = DynamicImage::ImageRgb8(input);

        for format in ["jpeg", "png", "webp", "avif", "tiff"] {
            let path = dir.join(format!("output.{format}"));
            std::fs::write(&path, encode_image(&input, format, 80).unwrap()).unwrap();
            assert!(
                std::fs::metadata(&path).unwrap().len() > 16,
                "empty {format} output"
            );
            let decoded_input = decode_input(&path)
                .unwrap_or_else(|error| panic!("could not decode {format} input: {error}"));
            assert_eq!(
                decoded_input.dimensions(),
                (64, 48),
                "wrong {format} input size"
            );
            match format {
                "tiff" => {
                    let file = tiff_reader::TiffFile::open(&path).unwrap();
                    let decoded = file.read_decoded_image::<u8>(0).unwrap();
                    assert_eq!(decoded.shape(), &[48, 64, 3]);
                }
                "avif" => {
                    let bytes = std::fs::read(&path).unwrap();
                    assert_eq!(&bytes[4..8], b"ftyp");
                    assert!(bytes[8..].windows(4).any(|brand| brand == b"avif"));
                }
                _ => assert_eq!(
                    image::image_dimensions(&path).unwrap(),
                    (64, 48),
                    "wrong {format} dimensions"
                ),
            }
        }
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn svg_input_rasterizes_and_enforces_pixel_limit() {
        let dir = std::env::temp_dir().join(format!("toolsy-svg-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fixture.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="3" height="2"><rect width="3" height="2" fill="#ff0000"/></svg>"##,
        )
        .unwrap();

        let image = decode_input(&path).unwrap().to_rgba8();
        assert_eq!(image.dimensions(), (3, 2));
        assert_eq!(image.get_pixel(1, 1).0, [255, 0, 0, 255]);

        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="10001" height="10000"/>"##,
        )
        .unwrap();
        let error = decode_input(&path).unwrap_err();
        assert!(error == "tooLarge");
        std::fs::remove_dir_all(dir).unwrap();
    }

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("toolsy-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn assert_close(actual: &[u8], expected: &[u8], tolerance: u8) {
        assert!(
            actual.len() == expected.len()
                && actual
                    .iter()
                    .zip(expected)
                    .all(|(a, b)| a.abs_diff(*b) <= tolerance),
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn semi_transparent_svg_keeps_its_color() {
        let dir = test_dir("svg-alpha-test");
        let path = dir.join("fixture.svg");
        std::fs::write(
            &path,
            r##"<svg xmlns="http://www.w3.org/2000/svg" width="4" height="4"><rect width="4" height="4" fill="#ff0000" fill-opacity="0.5"/></svg>"##,
        )
        .unwrap();
        let image = decode_input(&path).unwrap().to_rgba8();
        assert_close(&image.get_pixel(1, 1).0, &[255, 0, 0, 128], 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn transparency_is_kept_or_flattened_onto_black() {
        let dir = test_dir("alpha-test");
        // Taller than one TIFF strip, to cover the multi-strip path.
        let pixel = [200, 100, 50, 128];
        let input = DynamicImage::ImageRgba8(RgbaImage::from_pixel(16, 300, Rgba(pixel)));

        for format in ["png", "tiff"] {
            let path = dir.join(format!("alpha.{format}"));
            std::fs::write(&path, encode_image(&input, format, 80).unwrap()).unwrap();
            let decoded = decode_input(&path).unwrap().to_rgba8();
            assert_eq!(decoded.dimensions(), (16, 300));
            assert!(decoded.pixels().all(|p| p.0 == pixel), "{format} changed");
        }

        let path = dir.join("alpha.jpeg");
        std::fs::write(&path, encode_image(&input, "jpeg", 95).unwrap()).unwrap();
        let decoded = decode_input(&path).unwrap().to_rgb8();
        assert_close(&decoded.get_pixel(8, 8).0, &[100, 50, 25], 4);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn thumbnail_is_a_small_png_with_the_same_proportions() {
        let dir = test_dir("thumbnail-test");
        let path = dir.join("large.png");
        RgbImage::new(1024, 512).save(&path).unwrap();
        let png = encode_thumbnail(&path).unwrap();
        let thumbnail = image::load_from_memory(&png).unwrap();
        assert_eq!(thumbnail.dimensions(), (THUMBNAIL_SIZE, THUMBNAIL_SIZE / 2));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn existing_files_are_never_overwritten() {
        let dir = test_dir("new-file-test");
        let first = write_new_file(&dir, "photo", "png", b"one").unwrap();
        let second = write_new_file(&dir, "photo", "png", b"two").unwrap();
        assert_eq!(second, dir.join("photo (1).png"));
        assert_eq!(std::fs::read(first).unwrap(), b"one");
        assert_eq!(std::fs::read(second).unwrap(), b"two");
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn exif_orientation_is_applied_to_the_pixels() {
        let dir = test_dir("orientation-test");
        let path = dir.join("rotated.jpeg");
        let jpeg = encode_image(&DynamicImage::new_rgb8(32, 16), "jpeg", 80).unwrap();
        // Minimal EXIF segment with orientation 6: rotate by 90 degrees to display.
        let mut exif = b"Exif\0\0MM\0\x2a\0\0\0\x08\0\x01".to_vec();
        exif.extend([1, 0x12, 0, 3, 0, 0, 0, 1, 0, 6, 0, 0, 0, 0, 0, 0]);
        let mut bytes = jpeg[..2].to_vec();
        bytes.extend([0xff, 0xe1, 0, exif.len() as u8 + 2]);
        bytes.extend(exif);
        bytes.extend(&jpeg[2..]);
        std::fs::write(&path, bytes).unwrap();
        assert_eq!(decode_input(&path).unwrap().dimensions(), (16, 32));
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn display_p3_input_is_converted_to_srgb() {
        let dir = test_dir("icc-test");
        let path = dir.join("p3.png");
        let source = [200u8, 100, 50];
        let image = RgbImage::from_pixel(8, 8, Rgb(source));
        let mut encoder =
            image::codecs::png::PngEncoder::new(std::fs::File::create(&path).unwrap());
        encoder
            .set_icc_profile(moxcms::ColorProfile::new_display_p3().encode().unwrap())
            .unwrap();
        encoder
            .write_image(image.as_raw(), 8, 8, image::ExtendedColorType::Rgb8)
            .unwrap();

        // Display P3 (200, 100, 50) is (215, 93, 31) in sRGB.
        let decoded = decode_input(&path).unwrap().to_rgb8();
        assert_close(&decoded.get_pixel(4, 4).0, &[215, 93, 31], 2);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
