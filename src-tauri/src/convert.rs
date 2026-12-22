use crate::{
    animation::{encode_gif, Animation},
    commands::{
        decode_input, decode_svg, eight_bits, encode_image, is_svg, run_tool, ConversionResult,
        ToolOutput,
    },
    settings::SettingsStore,
};
use image::{
    codecs::{
        ico::{IcoEncoder, IcoFrame},
        pnm::{PnmEncoder, PnmSubtype, SampleEncoding},
    },
    imageops::{self, FilterType},
    DynamicImage, ExtendedColorType, GenericImageView, ImageFormat, RgbImage, RgbaImage,
};
use serde::Deserialize;
use std::{io::Cursor, path::Path, sync::Mutex};
use tauri::{AppHandle, State};

/// Sides of the pictures inside an icon: Windows and browsers pick the closest one.
const ICON_SIDES: [u32; 6] = [16, 32, 48, 64, 128, 256];
const LARGEST_ICON: u32 = 256;

/// Color put behind transparent pictures, in the formats that cannot be transparent.
#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Background {
    White,
    Black,
}

#[tauri::command]
pub async fn convert_image(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    input_path: String,
    format: String,
    quality: u8,
    background: Background,
) -> Result<ConversionResult, String> {
    run_tool(&app, &settings, input_path, move |input| {
        Ok(ToolOutput {
            bytes: convert(input, &format, quality.clamp(1, 100), background)?,
            extension: format,
        })
    })
    .await
}

fn convert(
    input: &Path,
    format: &str,
    quality: u8,
    background: Background,
) -> Result<Vec<u8>, String> {
    if matches!(format, "gif" | "webp") {
        if let Some(animation) = Animation::open(input)? {
            return match format {
                "gif" => animation.to_gif(),
                _ => animation.to_webp(quality),
            };
        }
    }
    // Drawings have no pixels of their own, so small ones must not become blurred icons.
    let image = if format == "ico" && is_svg(input) {
        decode_svg(input, LARGEST_ICON)?
    } else {
        decode_input(input)?
    };
    let (width, height) = image.dimensions();
    // The JPEG XL encoder needs at least two pixels on each side.
    let is_too_small = format == "jxl" && width.min(height) < 2;
    if is_too_small || width.max(height) > longest_side(format) {
        return Err("sizeUnsupported".into());
    }
    match format {
        "jpeg" => encode_image(&flatten(image, background), "jpeg", quality),
        "png" | "webp" | "avif" | "tiff" => encode_image(&image, format, quality),
        "gif" => encode_gif(&image),
        "jxl" => encode_jxl(&image),
        "ico" => encode_ico(&image),
        "bmp" => write(&flatten(image, background), ImageFormat::Bmp),
        "ppm" => encode_ppm(&flatten(image, background)),
        "tga" => write(&eight_bits(&image), ImageFormat::Tga),
        "qoi" => write(&eight_bits(&image), ImageFormat::Qoi),
        _ => Err(format!("formatUnsupported: {format}")),
    }
}

/// Limits written in the formats themselves.
fn longest_side(format: &str) -> u32 {
    match format {
        "webp" => 16_383,
        "jpeg" => 65_500,
        "gif" | "tga" => 65_535,
        _ => u32::MAX,
    }
}

fn flatten(image: DynamicImage, background: Background) -> DynamicImage {
    if !image.color().has_alpha() {
        return DynamicImage::ImageRgb8(image.into_rgb8());
    }
    let behind = match background {
        Background::White => 255,
        Background::Black => 0,
    };
    let rgba = image.into_rgba8();
    let (width, height) = rgba.dimensions();
    DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, |x, y| {
        let [red, green, blue, alpha] = rgba.get_pixel(x, y).0.map(u32::from);
        let blend = |channel| ((channel * alpha + behind * (255 - alpha) + 127) / 255) as u8;
        image::Rgb([blend(red), blend(green), blend(blue)])
    }))
}

fn write(image: &DynamicImage, format: ImageFormat) -> Result<Vec<u8>, String> {
    let mut bytes = Cursor::new(Vec::new());
    image
        .write_to(&mut bytes, format)
        .map_err(|e| format!("encodingFailed: {e}"))?;
    Ok(bytes.into_inner())
}

fn encode_ppm(image: &DynamicImage) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let encoder =
        PnmEncoder::new(&mut bytes).with_subtype(PnmSubtype::Pixmap(SampleEncoding::Binary));
    image
        .write_with_encoder(encoder)
        .map_err(|e| format!("encodingFailed: {e}"))?;
    Ok(bytes)
}

/// Without loss: the encoders that lose detail need libjxl, or a license Toolsy cannot use.
fn encode_jxl(image: &DynamicImage) -> Result<Vec<u8>, String> {
    use zune_core::{bit_depth::BitDepth, colorspace::ColorSpace, options::EncoderOptions};

    let (width, height) = image.dimensions();
    let (pixels, colors) = if image.color().has_alpha() {
        (image.to_rgba8().into_raw(), ColorSpace::RGBA)
    } else {
        (image.to_rgb8().into_raw(), ColorSpace::RGB)
    };
    let options = EncoderOptions::new(width as usize, height as usize, colors, BitDepth::Eight);
    let mut bytes = Vec::new();
    zune_jpegxl::JxlSimpleEncoder::new(&pixels, options)
        .encode(&mut bytes)
        .map_err(|e| format!("encodingFailed: {e:?}"))?;
    Ok(bytes)
}

/// Every usual size up to the one of the image, which is centered in a transparent square.
fn encode_ico(image: &DynamicImage) -> Result<Vec<u8>, String> {
    let longest = image.width().max(image.height());
    let frames = ICON_SIDES
        .into_iter()
        .filter(|&side| side <= longest.max(ICON_SIDES[0]))
        .map(|side| {
            let picture = image.resize(side, side, FilterType::Lanczos3).into_rgba8();
            let mut square = RgbaImage::new(side, side);
            let margin = |length: u32| i64::from((side - length) / 2);
            imageops::replace(
                &mut square,
                &picture,
                margin(picture.width()),
                margin(picture.height()),
            );
            IcoFrame::as_png(square.as_raw(), side, side, ExtendedColorType::Rgba8)
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("encodingFailed: {e}"))?;
    let mut bytes = Vec::new();
    IcoEncoder::new(&mut bytes)
        .encode_images(&frames)
        .map_err(|e| format!("encodingFailed: {e}"))?;
    Ok(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{AnimationDecoder, Rgba};
    use std::path::PathBuf;

    const FORMATS: [&str; 12] = [
        "jpeg", "png", "webp", "avif", "gif", "tiff", "jxl", "ico", "bmp", "tga", "qoi", "ppm",
    ];
    const RED: [u8; 4] = [200, 30, 30, 255];
    const GREEN: [u8; 4] = [30, 160, 60, 255];
    const BLUE: [u8; 4] = [30, 60, 200, 255];

    fn saved(name: &str, data: &[u8]) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("toolsy-convert-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(name);
        std::fs::write(&path, data).unwrap();
        path
    }

    fn assert_close(actual: Rgba<u8>, expected: [u8; 4], tolerance: u8, name: &str) {
        assert!(
            (actual.0.iter().zip(expected)).all(|(a, b)| a.abs_diff(b) <= tolerance),
            "{name}: expected {expected:?}, got {actual:?}"
        );
    }

    /// Four areas of 32x24 pixels: red, green, blue and transparent.
    fn sample() -> DynamicImage {
        DynamicImage::ImageRgba8(RgbaImage::from_fn(64, 48, |x, y| {
            Rgba(match (x < 32, y < 24) {
                (true, true) => RED,
                (false, true) => GREEN,
                (true, false) => BLUE,
                (false, false) => [0; 4],
            })
        }))
    }

    fn convert_sample(format: &str, background: Background) -> RgbaImage {
        let mut png = Cursor::new(Vec::new());
        sample().write_to(&mut png, ImageFormat::Png).unwrap();
        // A name for each test case, as they run at the same time.
        let source = saved(&format!("{format}-{}.png", background as u8), png.get_ref());
        let bytes = convert(&source, format, 95, background).unwrap();
        let output = saved(
            &format!("{format}-{}.out.{format}", background as u8),
            &bytes,
        );
        decode_input(&output).unwrap().to_rgba8()
    }

    #[test]
    fn every_format_can_be_written_and_read_again() {
        for format in FORMATS {
            let image = convert_sample(format, Background::White);
            let is_opaque = matches!(format, "jpeg" | "bmp" | "ppm");
            let (left, top, scale) = match format {
                // 64 pixels wide, so the height is centered in a square.
                "ico" => (0, 8, 64),
                _ => (0, 0, 48),
            };
            assert_eq!(image.dimensions(), (64, scale), "{format}");
            let pixel = |x: u32, y: u32| *image.get_pixel(left + x, top + y);
            assert_close(pixel(16, 12), RED, 8, format);
            assert_close(pixel(48, 12), GREEN, 8, format);
            assert_close(pixel(16, 36), BLUE, 8, format);
            if is_opaque {
                assert_close(pixel(48, 36), [255; 4], 2, format);
            } else {
                assert_eq!(pixel(48, 36).0[3], 0, "{format}");
            }
        }
    }

    #[test]
    fn transparent_areas_get_the_chosen_background() {
        let image = convert_sample("bmp", Background::Black);
        assert_eq!(image.get_pixel(48, 36).0, [0, 0, 0, 255]);
        let half = DynamicImage::ImageRgba8(RgbaImage::from_pixel(1, 1, Rgba([200, 0, 0, 128])));
        let flat = flatten(half, Background::White);
        assert_eq!(flat.to_rgb8().get_pixel(0, 0).0, [227, 127, 127]);
    }

    /// Files written by macOS (PSD, JPEG 2000, OpenEXR, TGA, ICO) and by Pillow (DDS).
    #[test]
    fn files_of_other_programs_are_read() {
        let files: [(&str, &[u8], u8); 6] = [
            ("a.psd", include_bytes!("fixtures/transparent.psd"), 0),
            ("a.jp2", include_bytes!("fixtures/transparent.jp2"), 4),
            ("a.exr", include_bytes!("fixtures/transparent.exr"), 1),
            ("a.dds", include_bytes!("fixtures/transparent.dds"), 6),
            ("a.tga", include_bytes!("fixtures/transparent.tga"), 0),
            ("a.ico", include_bytes!("fixtures/transparent.ico"), 0),
        ];
        for (name, data, tolerance) in files {
            let image = decode_input(&saved(name, data)).unwrap().to_rgba8();
            let top = if name == "a.ico" { 8 } else { 0 };
            assert_eq!(image.dimensions(), (64, 48 + top * 2), "{name}");
            assert_close(*image.get_pixel(16, 12 + top), RED, tolerance, name);
            assert_close(*image.get_pixel(48, 12 + top), GREEN, tolerance, name);
            assert_close(*image.get_pixel(16, 36 + top), BLUE, tolerance, name);
            assert_eq!(image.get_pixel(48, 36 + top).0[3], 0, "{name}");
        }
    }

    #[test]
    fn the_content_counts_more_than_the_extension() {
        for (name, data) in [
            (
                "psd.jpg",
                include_bytes!("fixtures/transparent.psd").as_slice(),
            ),
            ("jp2.png", include_bytes!("fixtures/transparent.jp2")),
        ] {
            assert_eq!(
                decode_input(&saved(name, data)).unwrap().width(),
                64,
                "{name}"
            );
        }
    }

    #[test]
    fn damaged_files_are_refused_without_crashing() {
        let jxl = encode_jxl(&sample()).unwrap();
        for (name, data) in [
            (
                "cut.psd",
                include_bytes!("fixtures/transparent.psd").as_slice(),
            ),
            ("cut.jp2", include_bytes!("fixtures/transparent.jp2")),
            ("cut.exr", include_bytes!("fixtures/transparent.exr")),
            ("cut.jxl", &jxl),
        ] {
            for step in 0..60 {
                let position = data.len() * step / 60;
                // Some decoders show what they can: only a crash is a failure.
                let _ = decode_input(&saved(name, &data[..position]));
                let mut changed = data.to_vec();
                changed[position] ^= 0xff;
                let _ = decode_input(&saved(name, &changed));
            }
        }
    }

    #[test]
    fn shades_of_gray_and_16_bit_images_are_converted() {
        let gray = DynamicImage::ImageLuma8(image::GrayImage::from_pixel(8, 8, image::Luma([90])));
        let deep = DynamicImage::ImageRgb16(image::ImageBuffer::from_pixel(
            8,
            8,
            image::Rgb([90 * 257; 3]),
        ));
        for (name, image) in [("gray", gray), ("deep", deep)] {
            let mut png = Cursor::new(Vec::new());
            image.write_to(&mut png, ImageFormat::Png).unwrap();
            for format in FORMATS {
                let source = saved(&format!("{name}-{format}.png"), png.get_ref());
                let bytes = convert(&source, format, 90, Background::White).unwrap();
                let output = decode_input(&saved(&format!("{name}.{format}"), &bytes)).unwrap();
                let pixel = *output.to_rgba8().get_pixel(4, 4);
                assert_close(pixel, [90, 90, 90, 255], 3, &format!("{name} {format}"));
            }
        }
    }

    #[test]
    fn icons_hold_the_sizes_that_fit() {
        let sides = |image: &DynamicImage| {
            let icon = encode_ico(image).unwrap();
            let count = usize::from(icon[4]);
            // One entry of 16 bytes for each picture, where 0 means 256.
            (0..count).map(|i| icon[6 + i * 16]).collect::<Vec<_>>()
        };
        assert_eq!(
            sides(&DynamicImage::new_rgba8(500, 200)),
            [16, 32, 48, 64, 128, 0]
        );
        assert_eq!(sides(&DynamicImage::new_rgba8(50, 20)), [16, 32, 48]);
        assert_eq!(sides(&DynamicImage::new_rgba8(5, 2)), [16]);
    }

    #[test]
    fn small_drawings_become_sharp_icons() {
        let drawing = br##"<svg xmlns="http://www.w3.org/2000/svg" width="24" height="24"><rect width="24" height="24" fill="#c81e1e"/></svg>"##;
        let source = saved("small.svg", drawing);
        let icon = convert(&source, "ico", 80, Background::White).unwrap();
        assert_eq!(icon[4], 6);
        let png = convert(&source, "png", 80, Background::White).unwrap();
        assert_eq!(
            image::load_from_memory(&png).unwrap().dimensions(),
            (24, 24)
        );
    }

    #[test]
    fn impossible_sizes_are_refused() {
        let mut png = Cursor::new(Vec::new());
        let long = DynamicImage::new_rgb8(17_000, 1);
        long.write_to(&mut png, ImageFormat::Png).unwrap();
        let source = saved("long.png", png.get_ref());
        for format in ["webp", "jxl"] {
            let result = convert(&source, format, 80, Background::White);
            assert_eq!(result.unwrap_err(), "sizeUnsupported", "{format}");
        }
        assert!(convert(&source, "png", 80, Background::White).is_ok());
    }

    /// A ball that moves on a transparent background, played three times. Written by Pillow.
    #[test]
    fn animations_keep_frames_times_and_repetitions() {
        let source = saved("ball.webp", include_bytes!("fixtures/animated.webp"));
        let gif = saved(
            "ball.gif",
            &convert(&source, "gif", 80, Background::White).unwrap(),
        );
        // From GIF to WebP and back, to check both writers with both readers.
        let webp = convert(&gif, "webp", 80, Background::White).unwrap();
        let webp = saved("ball-again.webp", &webp);
        let last = saved(
            "ball-again.gif",
            &convert(&webp, "gif", 80, Background::White).unwrap(),
        );

        for path in [gif, last] {
            let file = std::io::BufReader::new(std::fs::File::open(&path).unwrap());
            let decoder = image::codecs::gif::GifDecoder::new(file).unwrap();
            assert!(matches!(
                decoder.loop_count(),
                image::metadata::LoopCount::Finite(count) if count.get() == 3
            ));
            let frames = decoder.into_frames().collect_frames().unwrap();
            assert_eq!(frames.len(), 10);
            for (index, frame) in frames.iter().enumerate() {
                let (time, unit) = frame.delay().numer_denom_ms();
                assert_eq!(time / unit, 50 + 10 * index as u32);
                // The ball is 40 pixels wide and moves by 8, leaving nothing behind.
                let ball = 8 * index as u32;
                let red = [200, 40 + 15 * index as u8, 60, 255];
                assert_close(*frame.buffer().get_pixel(ball + 20, 40), red, 3, "ball");
                assert_eq!(frame.buffer().get_pixel(ball + 20, 5).0[3], 0);
                if index > 0 {
                    assert_eq!(frame.buffer().get_pixel(ball - 4, 40).0[3], 0, "{index}");
                }
            }
        }
    }

    #[test]
    fn formats_without_animation_get_the_first_frame() {
        let source = saved("first.webp", include_bytes!("fixtures/animated.webp"));
        for format in ["jpeg", "png", "avif"] {
            let bytes = convert(&source, format, 90, Background::White).unwrap();
            let image = decode_input(&saved(&format!("first.{format}"), &bytes)).unwrap();
            assert_close(
                *image.to_rgba8().get_pixel(20, 40),
                [200, 40, 60, 255],
                8,
                format,
            );
        }
    }
}
