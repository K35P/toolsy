use heic_decoder::{decode, probe};
use image::DynamicImage;
use moxcms::ColorProfile;

/// Limit of the `image` crate for the other formats: 512 MB of RGBA pixels.
const MAX_PIXELS: usize = 128 * 1024 * 1024;
/// Code of the Display P3 primaries, for files that carry no ICC profile.
const DISPLAY_P3: u16 = 12;

/// Looks at the content, because photos sent around are often renamed to .jpg.
/// AVIF files have the same structure, and tell so in their list of brands.
pub fn is_heic(data: &[u8]) -> bool {
    let Some((header, rest)) = data.split_at_checked(8) else {
        return false;
    };
    if &header[4..] != b"ftyp" {
        return false;
    }
    let length = u32::from_be_bytes([header[0], header[1], header[2], header[3]]) as usize;
    let brands = &rest[..length.saturating_sub(8).min(rest.len())];
    !brands
        .as_chunks()
        .0
        .iter()
        .any(|brand| matches!(brand, b"avif" | b"avis"))
}

/// Pixels as they must be shown, already rotated, with the profile that describes their colors.
pub fn read(data: &[u8]) -> Result<(DynamicImage, Option<ColorProfile>), String> {
    let unreadable = |error| format!("imageUnreadable: {error}");
    let info = probe(data).map_err(unreadable)?;
    if info.width.saturating_mul(info.height) > MAX_PIXELS {
        return Err("tooLarge".into());
    }
    let photo = decode(data).map_err(unreadable)?;
    let (width, height) = (photo.width as u32, photo.height as u32);
    let image = if photo.alpha.is_some() {
        let mut pixels = photo.to_rgba8().map_err(unreadable)?;
        if pixels.premultiplied {
            unpremultiply(&mut pixels.data);
        }
        image::RgbaImage::from_raw(width, height, pixels.data).map(DynamicImage::ImageRgba8)
    } else {
        let pixels = photo.to_rgb8().map_err(unreadable)?;
        image::RgbImage::from_raw(width, height, pixels.data).map(DynamicImage::ImageRgb8)
    };
    let profile = match &photo.metadata.icc_profile {
        // A broken profile is not a reason to refuse an otherwise readable image.
        Some(profile) => ColorProfile::new_from_slice(profile).ok(),
        None => photo
            .color_info
            .filter(|color| color.color_primaries == DISPLAY_P3)
            .map(|_| ColorProfile::new_display_p3()),
    };
    Ok((image.ok_or("imageUnreadable")?, profile))
}

fn unpremultiply(pixels: &mut [u8]) {
    for [red, green, blue, alpha] in pixels.as_chunks_mut().0 {
        let alpha = u32::from(*alpha);
        for channel in [red, green, blue] {
            let value = (u32::from(*channel) * 255 + alpha / 2).checked_div(alpha);
            *channel = value.unwrap_or(0).min(255) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::commands::{decode_input, encode_image, kept_format};
    use std::path::{Path, PathBuf};

    /// Written by macOS. Red over blue, 96x64, to be turned by 90 degrees clockwise.
    const ROTATED: &[u8] = include_bytes!("fixtures/rotated.heic");
    /// Written by macOS. Green, 64x64, with the right half transparent.
    const TRANSPARENT: &[u8] = include_bytes!("fixtures/transparent.heic");

    fn saved(name: &str, data: &[u8]) -> PathBuf {
        let path = std::env::temp_dir().join(format!("toolsy-{}-{name}", std::process::id()));
        std::fs::write(&path, data).unwrap();
        path
    }

    fn assert_close(actual: [u8; 4], expected: [u8; 4]) {
        assert!(
            actual.iter().zip(expected).all(|(a, b)| a.abs_diff(b) <= 6),
            "expected {expected:?}, got {actual:?}"
        );
    }

    #[test]
    fn photos_are_rotated_once_even_with_the_wrong_extension() {
        for name in ["photo.heic", "photo.jpg"] {
            let path = saved(name, ROTATED);
            let image = decode_input(&path).unwrap().to_rgba8();
            assert_eq!(image.dimensions(), (64, 96), "{name}");
            // The bottom goes to the left, the top to the right.
            assert_close(image.get_pixel(8, 48).0, [30, 60, 200, 255]);
            assert_close(image.get_pixel(56, 48).0, [200, 30, 30, 255]);
            std::fs::remove_file(path).unwrap();
        }
    }

    #[test]
    fn transparency_is_kept() {
        let path = saved("transparent.heic", TRANSPARENT);
        let image = decode_input(&path).unwrap();
        assert_eq!(kept_format(&path, &image), "png");
        let image = image.to_rgba8();
        assert_close(image.get_pixel(8, 32).0, [20, 160, 90, 255]);
        assert_eq!(image.get_pixel(56, 32).0[3], 0);
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn premultiplied_colors_are_restored() {
        let mut pixels = [100, 50, 0, 128, 7, 7, 7, 0, 9, 8, 7, 255];
        unpremultiply(&mut pixels);
        assert_eq!(pixels, [199, 100, 0, 128, 0, 0, 0, 0, 9, 8, 7, 255]);
    }

    #[test]
    fn heic_cannot_be_written_and_becomes_jpeg() {
        let opaque = DynamicImage::new_rgb8(4, 4);
        assert_eq!(kept_format(Path::new("a.HEIC"), &opaque), "jpg");
        assert_eq!(kept_format(Path::new("a.WebP"), &opaque), "webp");
    }

    #[test]
    fn only_heic_content_is_recognized() {
        assert!(is_heic(ROTATED));
        let pixels = DynamicImage::new_rgb8(16, 16);
        for format in ["avif", "jpg", "png"] {
            assert!(!is_heic(&encode_image(&pixels, format, 50).unwrap()));
        }
        assert!(!is_heic(b""));
    }

    #[test]
    fn damaged_photos_are_refused_without_crashing() {
        for length in 0..ROTATED.len() {
            assert!(read(&ROTATED[..length]).is_err(), "{length} bytes");
        }
        for position in 0..ROTATED.len() {
            let mut data = ROTATED.to_vec();
            data[position] ^= 0xff;
            let _ = read(&data);
        }
    }
}
