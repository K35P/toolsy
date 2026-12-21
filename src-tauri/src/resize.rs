use crate::{
    commands::{
        decode_input, encode_image, kept_format, lowercase_extension, run_tool, ConversionResult,
        ToolOutput,
    },
    compress::{reject_animation, without_metadata},
    settings::SettingsStore,
};
use fast_image_resize::{ResizeOptions, Resizer};
use image::{DynamicImage, GenericImageView};
use serde::Deserialize;
use std::{fs, path::Path, sync::Mutex};
use tauri::{AppHandle, State};

const MAX_PIXELS: u64 = 100_000_000;
/// High enough to hide the second encoding of lossy formats.
pub(crate) const QUALITY: u8 = 90;

#[derive(Clone, Copy, Deserialize)]
#[serde(tag = "mode", rename_all = "camelCase")]
pub enum Target {
    Percent {
        percent: u32,
    },
    /// Fits in the given sides and keeps the proportions. A missing side has no limit.
    Contain {
        width: Option<u32>,
        height: Option<u32>,
        enlarge: bool,
    },
    /// Exactly this size, cutting what exceeds around the center.
    Cover {
        width: u32,
        height: u32,
    },
}

#[tauri::command]
pub async fn resize_image(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    input_path: String,
    target: Target,
) -> Result<ConversionResult, String> {
    run_tool(&app, &settings, input_path, move |input| {
        resize(input, target)
    })
    .await
}

fn resize(input: &Path, target: Target) -> Result<ToolOutput, String> {
    let original = fs::read(input).map_err(|e| format!("fileUnreadable: {e}"))?;
    reject_animation(&original)?;
    let image = decode_input(input)?;
    let size = target_size(image.dimensions(), target)?;
    if size == image.dimensions() {
        return Ok(ToolOutput {
            bytes: without_metadata(original)?,
            extension: lowercase_extension(input),
        });
    }
    let extension = kept_format(input, &image);
    Ok(ToolOutput {
        bytes: encode_image(&scale(&image, size)?, &extension, QUALITY)?,
        extension,
    })
}

fn target_size((width, height): (u32, u32), target: Target) -> Result<(u32, u32), String> {
    let scaled = |factor: f64| {
        let side = |length: u32| (f64::from(length) * factor).round().max(1.0) as u32;
        (side(width), side(height))
    };
    let size = match target {
        Target::Percent { percent } => scaled(f64::from(percent) / 100.0),
        Target::Contain {
            width: max_width,
            height: max_height,
            enlarge,
        } => {
            let factor = [(max_width, width), (max_height, height)]
                .into_iter()
                .filter_map(|(max, length)| Some(f64::from(max?) / f64::from(length)))
                .reduce(f64::min)
                .ok_or("sizeMissing")?;
            scaled(if enlarge { factor } else { factor.min(1.0) })
        }
        Target::Cover { width, height } => (width, height),
    };
    if size.0 == 0 || size.1 == 0 || u64::from(size.0) * u64::from(size.1) > MAX_PIXELS {
        return Err("tooLarge".into());
    }
    Ok(size)
}

/// Lanczos resampling. Different proportions are cut around the center, never stretched.
pub(crate) fn scale(
    image: &DynamicImage,
    (width, height): (u32, u32),
) -> Result<DynamicImage, String> {
    let (source, mut output) = if image.color().has_alpha() {
        (
            DynamicImage::ImageRgba8(image.to_rgba8()),
            DynamicImage::new_rgba8(width, height),
        )
    } else {
        (
            DynamicImage::ImageRgb8(image.to_rgb8()),
            DynamicImage::new_rgb8(width, height),
        )
    };
    let options = ResizeOptions::new().fit_into_destination(Some((0.5, 0.5)));
    Resizer::new()
        .resize(&source, &mut output, &options)
        .map_err(|e| format!("resizeFailed: {e}"))?;
    Ok(output)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba, RgbaImage};

    fn contain(width: Option<u32>, height: Option<u32>, enlarge: bool) -> Target {
        Target::Contain {
            width,
            height,
            enlarge,
        }
    }

    #[test]
    fn target_sizes_keep_the_proportions() {
        let size = |target| target_size((4000, 3000), target).unwrap();
        assert_eq!(size(Target::Percent { percent: 25 }), (1000, 750));
        assert_eq!(size(contain(Some(1000), None, false)), (1000, 750));
        assert_eq!(size(contain(None, Some(300), false)), (400, 300));
        assert_eq!(size(contain(Some(1000), Some(300), false)), (400, 300));
        assert_eq!(size(contain(Some(8000), None, false)), (4000, 3000));
        assert_eq!(size(contain(Some(8000), None, true)), (8000, 6000));
        assert_eq!(
            target_size((5000, 2), Target::Percent { percent: 1 }),
            Ok((50, 1))
        );
    }

    #[test]
    fn invalid_or_huge_sizes_are_rejected() {
        let huge = Target::Cover {
            width: 20_000,
            height: 20_000,
        };
        let empty = Target::Cover {
            width: 0,
            height: 10,
        };
        assert!(target_size((10, 10), huge).is_err());
        assert!(target_size((10, 10), empty).is_err());
        assert!(target_size((10, 10), contain(None, None, true)).is_err());
    }

    #[test]
    fn cover_cuts_the_sides_instead_of_stretching() {
        // Red, green and blue vertical bands: a square cut keeps only the green one.
        let image = DynamicImage::ImageRgb8(RgbImage::from_fn(300, 100, |x, _| {
            let mut color = [0, 0, 0];
            color[(x / 100) as usize] = 255;
            Rgb(color)
        }));
        let square = scale(&image, (50, 50)).unwrap().to_rgb8();
        assert_eq!(square.dimensions(), (50, 50));
        // The outermost pixels blend with the band that was cut away.
        assert!(square
            .enumerate_pixels()
            .filter(|(x, _, _)| (3..47).contains(x))
            .all(|(_, _, pixel)| pixel.0 == [0, 255, 0]));
    }

    #[test]
    fn invisible_pixels_do_not_bleed_into_visible_ones() {
        // Transparent red next to opaque white must not give a pink edge.
        let image = DynamicImage::ImageRgba8(RgbaImage::from_fn(64, 64, |x, _| {
            Rgba(if x < 31 {
                [255, 0, 0, 0]
            } else {
                [255, 255, 255, 255]
            })
        }));
        let small = scale(&image, (16, 16)).unwrap().to_rgba8();
        assert!(small
            .pixels()
            .filter(|pixel| pixel[3] > 8)
            .all(|pixel| pixel[1] > 230));
    }

    #[test]
    fn files_keep_their_format_and_unchanged_images_their_bytes() {
        let dir = std::env::temp_dir().join(format!("toolsy-resize-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        for format in ["jpg", "png", "webp", "avif", "tif"] {
            let path = dir.join(format!("photo.{format}"));
            let bytes = encode_image(&DynamicImage::new_rgb8(80, 60), format, 80).unwrap();
            fs::write(&path, &bytes).unwrap();
            let half = resize(&path, Target::Percent { percent: 50 }).unwrap();
            assert_eq!(half.extension, format);
            let same = resize(&path, contain(Some(500), None, false)).unwrap();
            assert!(same.bytes == bytes, "{format} was encoded again");
            fs::write(&path, half.bytes).unwrap();
            assert_eq!(decode_input(&path).unwrap().dimensions(), (40, 30));
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
