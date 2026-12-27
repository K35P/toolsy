use crate::{
    commands::{
        decode_input, encode_image, kept_format, lowercase_extension, run_tool, ConversionResult,
        ToolOutput,
    },
    metadata::{remove, Removal},
    pdf::PdfCache,
    pdf_compress,
    settings::SettingsStore,
};
use image::{codecs::webp::WebPDecoder, DynamicImage, GenericImageView};
use std::{
    fs,
    io::Cursor,
    path::Path,
    sync::{Arc, Mutex},
};
use tauri::{AppHandle, State};

/// Halving the 1-100 quality range seven times is enough to reach every value.
const MAX_SEARCH_STEPS: usize = 7;

/// Images and PDF files.
#[tauri::command]
pub async fn compress_file(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    cache: State<'_, Arc<PdfCache>>,
    input_path: String,
    quality: u8,
    max_bytes: Option<u64>,
) -> Result<ConversionResult, String> {
    let cache = Arc::clone(&cache);
    run_tool(&app, &settings, input_path, move |input| {
        let quality = quality.clamp(1, 100);
        if lowercase_extension(input) == "pdf" {
            let password = cache.password(input)?;
            return Ok(ToolOutput {
                bytes: pdf_compress::compress(input, password.as_deref(), quality, max_bytes)?,
                extension: "pdf".into(),
            });
        }
        compress(input, quality, max_bytes)
    })
    .await
}

/// Tools that re-encode a single frame would silently drop the animation.
pub(crate) fn reject_animation(data: &[u8]) -> Result<(), String> {
    let animated_webp =
        WebPDecoder::new(Cursor::new(data)).is_ok_and(|decoder| decoder.has_animation());
    if animated_webp || is_animated_png(data) {
        return Err("animatedUnsupported".into());
    }
    Ok(())
}

fn is_animated_png(data: &[u8]) -> bool {
    // The animation control chunk always comes before the image data.
    data.starts_with(b"\x89PNG")
        && data
            .windows(4)
            .take_while(|name| name != b"IDAT")
            .any(|name| name == b"acTL")
}

/// Keeps the format, when it can be written. With `max_bytes` it uses the best quality that fits, or the smallest file.
fn compress(input: &Path, quality: u8, max_bytes: Option<u64>) -> Result<ToolOutput, String> {
    let extension = lowercase_extension(input);
    if !matches!(
        extension.as_str(),
        "jpg"
            | "jpeg"
            | "jfif"
            | "jpe"
            | "png"
            | "webp"
            | "avif"
            | "tif"
            | "tiff"
            | "heic"
            | "heif"
            | "hif"
    ) {
        return Err(format!("formatUnsupported: {extension}"));
    }
    let original = fs::read(input).map_err(|e| format!("fileUnreadable: {e}"))?;
    let original_size = original.len() as u64;
    if max_bytes.is_some_and(|max| original_size <= max) {
        return Ok(ToolOutput {
            bytes: without_metadata(original)?,
            extension,
        });
    }
    reject_animation(&original)?;

    let optimize_png =
        || oxipng::optimize_from_memory(&original, &png_options()).map_err(|e| e.to_string());

    let mut format = extension.clone();
    let mut bytes = if extension == "png" && quality == 100 && max_bytes.is_none() {
        optimize_png()?
    } else {
        let image = decode_input(input)?;
        format = kept_format(input, &image);
        let encode = |quality| match format.as_str() {
            "png" => encode_png(&image, quality),
            _ => encode_image(&image, &format, quality),
        };
        match max_bytes {
            Some(max) => fit_in(max, encode)?,
            None => encode(quality)?,
        }
    };
    // On simple graphics fewer colors can take more space than the lossless version.
    if extension == "png" && bytes.len() as u64 >= original_size {
        bytes = optimize_png()?;
    }
    // Already optimized files can only grow: keep them as they are.
    if bytes.len() as u64 >= original_size {
        return Ok(ToolOutput {
            bytes: without_metadata(original)?,
            extension,
        });
    }
    Ok(ToolOutput {
        bytes,
        extension: format,
    })
}

/// For originals whose pixels are kept as they are: encoding would have removed the metadata.
pub(crate) fn without_metadata(original: Vec<u8>) -> Result<Vec<u8>, String> {
    remove(original, Removal::All)
}

fn fit_in(
    max_bytes: u64,
    encode: impl Fn(u8) -> Result<Vec<u8>, String>,
) -> Result<Vec<u8>, String> {
    let (mut low, mut high) = (1u8, 95u8);
    let mut best = None;
    for _ in 0..MAX_SEARCH_STEPS {
        if low > high {
            break;
        }
        let quality = low + (high - low) / 2;
        let bytes = encode(quality)?;
        if bytes.len() as u64 <= max_bytes {
            best = Some(bytes);
            low = quality + 1;
        } else {
            high = quality - 1;
        }
    }
    match best {
        Some(bytes) => Ok(bytes),
        None => encode(1),
    }
}

fn png_options() -> oxipng::Options {
    oxipng::Options {
        strip: oxipng::StripChunks::Safe,
        ..oxipng::Options::from_preset(2)
    }
}

/// Reduces the number of colors, like pngquant does, and leaves transparency untouched.
fn encode_png(image: &DynamicImage, quality: u8) -> Result<Vec<u8>, String> {
    use quantette::{deps::palette::Srgb, ImageRef, PaletteSize, Pipeline, QuantizeMethod};

    let (width, height) = image.dimensions();
    let source = image.to_rgba8();
    let mut colors = source
        .pixels()
        .map(|pixel| {
            let [red, green, blue, alpha] = pixel.0;
            // The color of invisible pixels does not matter, so it must not use up the palette.
            if alpha == 0 {
                Srgb::new(0, 0, 0)
            } else {
                Srgb::new(red, green, blue)
            }
        })
        .collect::<Vec<Srgb<u8>>>();
    if quality < 100 {
        let palette_size = 8 + u16::from(quality) * 248 / 99;
        colors = Pipeline::new()
            .palette_size(PaletteSize::try_from(palette_size).map_err(|e| e.to_string())?)
            .quantize_method(QuantizeMethod::kmeans())
            .parallel(true)
            .input_image(ImageRef::new(width, height, &colors).map_err(|e| e.to_string())?)
            .output_srgb8_image()
            .into_inner();
    }
    let pixels = colors
        .iter()
        .zip(source.pixels())
        .flat_map(|(color, pixel)| match pixel.0[3] {
            0 => [0; 4],
            alpha => [color.red, color.green, color.blue, alpha],
        })
        .collect();
    // oxipng picks the smallest color type by itself, palette included.
    oxipng::RawImage::new(
        width,
        height,
        oxipng::ColorType::RGBA,
        oxipng::BitDepth::Eight,
        pixels,
    )
    .and_then(|png| png.create_optimized_png(&png_options()))
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgba, RgbaImage};
    use std::path::PathBuf;

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("toolsy-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// Smooth gradient with some noise, and a transparent first row.
    fn sample() -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(200, 160, |x, y| {
            let noise = (x * 31 + y * 17) % 13;
            Rgba([
                (x + noise) as u8,
                (y + noise) as u8,
                ((x + y) / 2) as u8,
                if y == 0 { 0 } else { 255 },
            ])
        }))
    }

    #[test]
    fn every_format_gets_smaller_and_keeps_its_size() {
        let dir = test_dir("compress-test");
        for format in ["jpg", "png", "webp", "avif", "tiff"] {
            let path = dir.join(format!("photo.{format}"));
            let image = DynamicImage::ImageRgb8(sample().to_rgb8());
            fs::write(&path, encode_image(&image, format, 100).unwrap()).unwrap();
            let output = compress(&path, 50, None).unwrap();
            assert_eq!(output.extension, format);
            assert!(
                (output.bytes.len() as u64) < fs::metadata(&path).unwrap().len(),
                "{format} did not shrink"
            );
            fs::write(&path, &output.bytes).unwrap();
            assert_eq!(decode_input(&path).unwrap().dimensions(), (200, 160));
        }
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn png_keeps_transparency_and_can_be_lossless() {
        let dir = test_dir("compress-png-test");
        let path = dir.join("photo.png");
        let source = sample().to_rgba8();
        source.save(&path).unwrap();

        let lossy = compress(&path, 60, None).unwrap().bytes;
        let lossy = image::load_from_memory(&lossy).unwrap().to_rgba8();
        assert!(lossy
            .pixels()
            .zip(source.pixels())
            .all(|(a, b)| a[3] == b[3]));

        let lossless = compress(&path, 100, None).unwrap().bytes;
        let lossless = image::load_from_memory(&lossless).unwrap().to_rgba8();
        assert!(lossless
            .pixels()
            .zip(source.pixels())
            .all(|(a, b)| a == b || (a[3] == 0 && b[3] == 0)));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn size_limit_is_respected_when_possible() {
        let dir = test_dir("compress-limit-test");
        let path = dir.join("photo.jpg");
        fs::write(&path, encode_image(&sample(), "jpg", 100).unwrap()).unwrap();
        let original = fs::metadata(&path).unwrap().len();
        let output = compress(&path, 80, Some(original / 3)).unwrap().bytes;
        assert!(output.len() as u64 <= original / 3);
        // The best quality that fits, not just any small file.
        assert!(output.len() as u64 > original / 6);
        // Files already under the limit are not touched.
        let untouched = compress(&path, 80, Some(original)).unwrap().bytes;
        assert_eq!(untouched, fs::read(&path).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn result_is_never_larger_than_the_original() {
        let dir = test_dir("compress-small-test");
        let path = dir.join("photo.jpg");
        fs::write(&path, encode_image(&sample(), "jpg", 10).unwrap()).unwrap();
        let output = compress(&path, 95, None).unwrap().bytes;
        assert_eq!(output, fs::read(&path).unwrap());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn metadata_is_removed_even_when_the_original_is_kept() {
        let dir = test_dir("compress-metadata-test");
        let path = dir.join("photo.jpg");
        let photo = encode_image(&sample(), "jpg", 10).unwrap();
        let comment = b"\xff\xfe\x00\x08secret";
        fs::write(&path, [&photo[..2], comment, &photo[2..]].concat()).unwrap();
        assert_eq!(compress(&path, 95, None).unwrap().bytes, photo);
        assert_eq!(compress(&path, 95, Some(1 << 20)).unwrap().bytes, photo);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn animated_png_is_rejected() {
        assert!(reject_animation(b"\x89PNG....acTL....IDAT").is_err());
        assert!(reject_animation(b"\x89PNG....IDAT....acTL").is_ok());
    }
}
