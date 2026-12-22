//! Photoshop files. Only the merged picture is read, which Photoshop saves next to the layers
//! so that other programs can show the document as it looks.

use image::{DynamicImage, RgbImage, RgbaImage};
use moxcms::{ColorProfile, DataColorSpace, Layout, TransformOptions};

/// Limit of the `image` crate for the other formats: 512 MB of RGBA pixels.
const MAX_PIXELS: u64 = 128 * 1024 * 1024;
const DAMAGED: &str = "imageUnreadable: PSD";
/// Image resources: ICC profile, and whether the merged picture was saved.
const ICC_PROFILE: u16 = 1039;
const VERSION_INFO: u16 = 1057;

pub fn is_psd(data: &[u8]) -> bool {
    data.starts_with(b"8BPS")
}

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, length: usize) -> Result<&'a [u8], String> {
        let (taken, rest) = self.0.split_at_checked(length).ok_or(DAMAGED)?;
        self.0 = rest;
        Ok(taken)
    }

    fn u16(&mut self) -> Result<u16, String> {
        self.take(2).map(|b| u16::from_be_bytes([b[0], b[1]]))
    }

    fn u32(&mut self) -> Result<u32, String> {
        self.take(4)
            .map(|b| u32::from_be_bytes([b[0], b[1], b[2], b[3]]))
    }

    /// Content of a section that starts with its length.
    fn section(&mut self) -> Result<Reader<'a>, String> {
        let length = self.u32()? as usize;
        self.take(length).map(Reader)
    }

    /// The same, where large documents (PSB) use 8 bytes for the length.
    fn large_section(&mut self, is_large: bool) -> Result<Reader<'a>, String> {
        if is_large && self.u32()? != 0 {
            return Err(DAMAGED.into());
        }
        self.section()
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    Bitmap,
    Gray,
    Indexed,
    Rgb,
    Cmyk,
}

/// Pixels in sRGB, or in the colors of the returned profile.
pub fn read(data: &[u8]) -> Result<(DynamicImage, Option<ColorProfile>), String> {
    let mut file = Reader(data);
    file.take(4)?;
    let is_large = match file.u16()? {
        1 => false,
        2 => true,
        _ => return Err(DAMAGED.into()),
    };
    file.take(6)?;
    let channels = usize::from(file.u16()?);
    let (height, width) = (file.u32()?, file.u32()?);
    let depth = file.u16()?;
    let mode = match file.u16()? {
        0 => Mode::Bitmap,
        // Duotone files are shown in shades of gray by programs that do not know the inks.
        1 | 8 => Mode::Gray,
        2 => Mode::Indexed,
        3 => Mode::Rgb,
        4 => Mode::Cmyk,
        mode => return Err(format!("formatUnsupported: PSD, color mode {mode}")),
    };
    if !matches!(
        (mode, depth),
        (Mode::Bitmap, 1) | (Mode::Indexed, 8) | (Mode::Gray | Mode::Rgb | Mode::Cmyk, 8 | 16)
    ) {
        return Err(format!("formatUnsupported: PSD, {depth} bit"));
    }
    if width == 0 || height == 0 {
        return Err(DAMAGED.into());
    }
    if u64::from(width) * u64::from(height) > MAX_PIXELS {
        return Err("tooLarge".into());
    }

    let palette = file.section()?.0;
    let resources = Resources::read(file.section()?)?;
    if !resources.has_merged_picture {
        return Err("psdNotMerged".into());
    }
    let has_transparency = has_transparency(file.large_section(is_large)?, is_large);

    let colors = match mode {
        Mode::Bitmap | Mode::Gray | Mode::Indexed => 1,
        Mode::Rgb => 3,
        Mode::Cmyk => 4,
    };
    let has_alpha = has_transparency && channels > colors;
    let used = colors + usize::from(has_alpha);
    if channels < used {
        return Err(DAMAGED.into());
    }
    let size = Size {
        width: width as usize,
        height: height as usize,
        depth: usize::from(depth),
    };
    let planes = read_planes(file, &size, channels, used, is_large)?;

    let count = size.width * size.height;
    let mut profile = resources.profile;
    let mut rgb = Vec::with_capacity(count * 3);
    match mode {
        Mode::Bitmap | Mode::Gray => {
            profile = None;
            rgb.extend(planes[0].iter().flat_map(|&gray| [gray; 3]));
        }
        Mode::Indexed => {
            // All the reds come first, then the greens and the blues.
            if palette.len() < 768 {
                return Err(DAMAGED.into());
            }
            rgb.extend(planes[0].iter().flat_map(|&index| {
                let index = usize::from(index);
                [palette[index], palette[index + 256], palette[index + 512]]
            }));
        }
        Mode::Rgb => {
            for index in 0..count {
                rgb.extend([planes[0][index], planes[1][index], planes[2][index]]);
            }
        }
        Mode::Cmyk => rgb = cmyk_to_rgb(&planes, count, profile.take().as_ref()),
    }

    let image = if has_alpha {
        let pixels = rgb
            .as_chunks::<3>()
            .0
            .iter()
            .zip(&planes[colors])
            .flat_map(|(&[red, green, blue], &alpha)| {
                let clean = |channel| remove_white(channel, alpha);
                [clean(red), clean(green), clean(blue), alpha]
            })
            .collect();
        RgbaImage::from_raw(width, height, pixels).map(DynamicImage::ImageRgba8)
    } else {
        RgbImage::from_raw(width, height, rgb).map(DynamicImage::ImageRgb8)
    };
    Ok((image.ok_or(DAMAGED)?, profile))
}

/// The merged picture is blended with white where the document is transparent.
fn remove_white(channel: u8, alpha: u8) -> u8 {
    let (channel, alpha) = (i32::from(channel), i32::from(alpha));
    if alpha == 0 {
        return 0;
    }
    (((channel - 255 + alpha) * 255 + alpha / 2) / alpha).clamp(0, 255) as u8
}

struct Resources {
    profile: Option<ColorProfile>,
    has_merged_picture: bool,
}

impl Resources {
    fn read(mut section: Reader) -> Result<Self, String> {
        let mut resources = Resources {
            profile: None,
            has_merged_picture: true,
        };
        while section.0.len() >= 12 {
            section.take(4)?;
            let id = section.u16()?;
            // Name and content are padded to an even length.
            let name_length = usize::from(section.take(1)?[0]);
            section.take(name_length + usize::from(name_length % 2 == 0))?;
            let content = section.section()?.0;
            if content.len() % 2 == 1 && !section.0.is_empty() {
                section.take(1)?;
            }
            match id {
                // A broken profile is not a reason to refuse an otherwise readable image.
                ICC_PROFILE => resources.profile = ColorProfile::new_from_slice(content).ok(),
                VERSION_INFO => resources.has_merged_picture = content.get(4) != Some(&0),
                _ => {}
            }
        }
        Ok(resources)
    }
}

/// A negative number of layers tells that the first extra channel is the transparency of the
/// merged picture. Otherwise it is a selection saved by the user.
fn has_transparency(mut layers: Reader, is_large: bool) -> bool {
    layers
        .large_section(is_large)
        .and_then(|mut info| info.u16())
        .is_ok_and(|count| (count as i16) < 0)
}

struct Size {
    width: usize,
    height: usize,
    depth: usize,
}

/// The first `used` channels, with one byte for each pixel.
fn read_planes(
    mut file: Reader,
    size: &Size,
    channels: usize,
    used: usize,
    is_large: bool,
) -> Result<Vec<Vec<u8>>, String> {
    let row_length = (size.width * size.depth).div_ceil(8);
    let compression = file.u16()?;
    let mut row_lengths = Vec::new();
    match compression {
        0 => {}
        1 => {
            // Checked before reading, as the size could be invented.
            let entry = if is_large { 4 } else { 2 };
            let mut table = Reader(file.take(size.height * channels * entry)?);
            for _ in 0..size.height * used {
                row_lengths.push(if is_large {
                    table.u32()? as usize
                } else {
                    usize::from(table.u16()?)
                });
            }
        }
        _ => return Err(format!("formatUnsupported: PSD, compression {compression}")),
    }

    let mut planes = Vec::with_capacity(used);
    let mut row = Vec::with_capacity(row_length);
    for channel in 0..used {
        let mut plane = Vec::new();
        for y in 0..size.height {
            let bytes = if compression == 0 {
                file.take(row_length)?
            } else {
                let packed = file.take(row_lengths[channel * size.height + y])?;
                unpack(packed, row_length, &mut row)?;
                &row
            };
            match size.depth {
                // In bitmaps 1 is black.
                1 => plane.extend(
                    (0..size.width).map(|x| match bytes[x / 8] >> (7 - x % 8) & 1 {
                        1 => 0,
                        _ => 255,
                    }),
                ),
                16 => plane.extend(bytes.as_chunks::<2>().0.iter().map(|&sample| {
                    let sample = u32::from(u16::from_be_bytes(sample));
                    ((sample * 255 + 32_767) / 65_535) as u8
                })),
                _ => plane.extend_from_slice(bytes),
            }
        }
        planes.push(plane);
    }
    Ok(planes)
}

/// `PackBits`: runs of the same byte, and sequences copied as they are.
fn unpack(packed: &[u8], length: usize, row: &mut Vec<u8>) -> Result<(), String> {
    row.clear();
    let mut packed = Reader(packed);
    while row.len() < length {
        match packed.take(1)?[0] as i8 {
            -128 => {}
            count @ 0.. => row.extend_from_slice(packed.take(count as usize + 1)?),
            count => {
                let byte = packed.take(1)?[0];
                row.resize(row.len() + 1 + usize::from(count.unsigned_abs()), byte);
            }
        }
    }
    row.truncate(length);
    Ok(())
}

fn cmyk_to_rgb(planes: &[Vec<u8>], count: usize, profile: Option<&ColorProfile>) -> Vec<u8> {
    let transform = profile
        .filter(|profile| profile.color_space == DataColorSpace::Cmyk)
        .and_then(|profile| {
            profile
                .create_transform_8bit(
                    Layout::Rgba,
                    &ColorProfile::new_srgb(),
                    Layout::Rgb,
                    TransformOptions::default(),
                )
                .ok()
        });
    if let Some(transform) = transform {
        // Photoshop saves the paper left without ink, profiles expect the ink.
        let inks = (0..count)
            .flat_map(|index| [0, 1, 2, 3].map(|plane: usize| 255 - planes[plane][index]))
            .collect::<Vec<_>>();
        let mut rgb = vec![0; count * 3];
        if transform.transform(&inks, &mut rgb).is_ok() {
            return rgb;
        }
    }
    (0..count)
        .flat_map(|index| {
            let black = u16::from(planes[3][index]);
            [0, 1, 2]
                .map(|plane: usize| ((u16::from(planes[plane][index]) * black + 127) / 255) as u8)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 2x1 pixels, not compressed.
    fn document(
        mode: u16,
        depth: u16,
        palette: &[u8],
        planes: &[&[u8]],
        resource: &[u8],
    ) -> Vec<u8> {
        let mut file = b"8BPS\0\x01\0\0\0\0\0\0".to_vec();
        file.extend((planes.len() as u16).to_be_bytes());
        file.extend([0, 0, 0, 1, 0, 0, 0, 2]);
        file.extend(depth.to_be_bytes());
        file.extend(mode.to_be_bytes());
        for section in [palette, resource, &[]] {
            file.extend((section.len() as u32).to_be_bytes());
            file.extend(section);
        }
        file.extend([0, 0]);
        file.extend(planes.concat());
        file
    }

    fn colors(file: &[u8]) -> Vec<u8> {
        read(file).unwrap().0.to_rgb8().into_raw()
    }

    #[test]
    fn every_color_mode_is_read() {
        let rgb = document(3, 8, &[], &[&[1, 4], &[2, 5], &[3, 6]], &[]);
        assert_eq!(colors(&rgb), [1, 2, 3, 4, 5, 6]);
        let deep = document(1, 16, &[], &[&[255, 255, 128, 128]], &[]);
        assert_eq!(colors(&deep), [255, 255, 255, 128, 128, 128]);
        let bitmap = document(0, 1, &[], &[&[0b1000_0000]], &[]);
        assert_eq!(colors(&bitmap), [0, 0, 0, 255, 255, 255]);
        let mut palette = [0; 768];
        (palette[7], palette[256 + 7], palette[512 + 7]) = (10, 20, 30);
        let indexed = document(2, 8, &palette, &[&[7, 0]], &[]);
        assert_eq!(colors(&indexed), [10, 20, 30, 0, 0, 0]);
        // No ink at all, then only cyan.
        let cmyk = document(
            4,
            8,
            &[],
            &[&[255, 0], &[255, 255], &[255, 255], &[255, 255]],
            &[],
        );
        assert_eq!(colors(&cmyk), [255, 255, 255, 0, 255, 255]);
    }

    #[test]
    fn a_saved_selection_is_not_transparency() {
        let file = document(1, 8, &[], &[&[50, 60], &[0, 255]], &[]);
        assert!(!read(&file).unwrap().0.color().has_alpha());
    }

    #[test]
    fn files_without_the_merged_picture_are_refused() {
        let resource = b"8BIM\x04\x21\0\0\0\0\0\x05\0\0\0\x01\0\0";
        let file = document(1, 8, &[], &[&[255, 255]], resource);
        assert_eq!(read(&file).unwrap_err(), "psdNotMerged");
    }

    #[test]
    fn invented_sizes_do_not_fill_the_memory() {
        let mut file = document(3, 8, &[], &[&[1, 4], &[2, 5], &[3, 6]], &[]);
        file[14..22].copy_from_slice(&[0, 0, 0x20, 0, 0, 0, 0x20, 0]);
        assert!(read(&file).is_err());
        file[14..22].fill(0xff);
        assert_eq!(read(&file).unwrap_err(), "tooLarge");
    }

    #[test]
    fn white_is_removed_from_transparent_colors() {
        assert_eq!(remove_white(255, 0), 0);
        assert_eq!(remove_white(40, 255), 40);
        assert_eq!(remove_white(255, 100), 255);
        // Black at half transparency over white.
        assert_eq!(remove_white(127, 128), 0);
    }
}
