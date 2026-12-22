use crate::edit::Crop;
use image::{
    imageops::{self, FilterType},
    DynamicImage, Rgba, RgbaImage,
};
use serde::Deserialize;

/// The shorter side of an area is split in this many cells at most: with 5, large text can still
/// be guessed.
const CELLS: u32 = 3;
/// Small areas, such as a line of text, get cells of this size at least: in pixels, and as a
/// fraction of the shorter side of the image. The editor uses the same values.
const MIN_CELL: u32 = 16;
const MIN_CELL_FRACTION: u32 = 40;

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Style {
    /// Opaque black: nothing of the original is left.
    Solid,
    Pixels,
    Blur,
}

#[derive(Clone, Copy, Deserialize)]
pub struct HiddenArea {
    #[serde(flatten)]
    pub area: Crop,
    pub style: Style,
}

/// Replaces the pixels of the areas, in order. The original ones cannot be taken back from the
/// result, unlike with a layer drawn on top.
pub fn redact(image: DynamicImage, areas: &[HiddenArea]) -> DynamicImage {
    if areas.is_empty() {
        return image;
    }
    let has_alpha = image.color().has_alpha();
    let mut canvas = image.into_rgba8();
    for hidden in areas {
        let (x, y, width, height) = covered_pixels(canvas.dimensions(), hidden.area);
        let cover = match hidden.style {
            Style::Solid => RgbaImage::from_pixel(width, height, Rgba([0, 0, 0, 255])),
            style => {
                let cells = average_cells(&canvas, (x, y, width, height));
                // Both start from the averages, so a blur keeps no more details than a mosaic.
                let filter = match style {
                    Style::Blur => FilterType::Triangle,
                    _ => FilterType::Nearest,
                };
                imageops::resize(&cells, width, height, filter)
            }
        };
        imageops::replace(&mut canvas, &cover, i64::from(x), i64::from(y));
    }
    let canvas = DynamicImage::ImageRgba8(canvas);
    if has_alpha {
        canvas
    } else {
        DynamicImage::ImageRgb8(canvas.into_rgb8())
    }
}

/// Every pixel touched by the area, even in part. Always inside the image, and never empty.
fn covered_pixels((width, height): (u32, u32), area: Crop) -> (u32, u32, u32, u32) {
    let side = |start: f64, length: f64, total: u32| {
        // Values such as 0.1 + 0.2 must not add one more pixel.
        const ROUNDING: f64 = 1e-6;
        let from = (start * f64::from(total) + ROUNDING).floor().max(0.0) as u32;
        let from = from.min(total.saturating_sub(1));
        let to = ((start + length) * f64::from(total) - ROUNDING)
            .ceil()
            .max(0.0) as u32;
        let to = to.clamp(from + 1, total.max(from + 1));
        (from, to - from)
    };
    let (x, covered_width) = side(area.x, area.width, width);
    let (y, covered_height) = side(area.y, area.height, height);
    (x, y, covered_width, covered_height)
}

/// Columns and rows of the cells that cover an area.
fn cell_grid(image: (u32, u32), (width, height): (u32, u32)) -> (u32, u32) {
    let cell = width
        .min(height)
        .div_ceil(CELLS)
        .max(image.0.min(image.1) / MIN_CELL_FRACTION)
        .max(MIN_CELL);
    (width.div_ceil(cell), height.div_ceil(cell))
}

/// A small image with the average color of each cell.
fn average_cells(image: &RgbaImage, (left, top, width, height): (u32, u32, u32, u32)) -> RgbaImage {
    let (columns, rows) = cell_grid(image.dimensions(), (width, height));
    RgbaImage::from_fn(columns, rows, |column, row| {
        let bounds = |index: u32, count: u32, length: u32| {
            let edge =
                |index: u32| (u64::from(index) * u64::from(length) / u64::from(count)) as u32;
            edge(index)..edge(index + 1)
        };
        let (mut sums, mut alphas, mut count) = ([0u64; 3], 0u64, 0u64);
        for y in bounds(row, rows, height) {
            for x in bounds(column, columns, width) {
                let [red, green, blue, alpha] = image.get_pixel(left + x, top + y).0;
                // The color of invisible pixels must not come out.
                for (sum, channel) in sums.iter_mut().zip([red, green, blue]) {
                    *sum += u64::from(channel) * u64::from(alpha);
                }
                alphas += u64::from(alpha);
                count += 1;
            }
        }
        if alphas == 0 {
            return Rgba([0; 4]);
        }
        let [red, green, blue] = sums.map(|sum| ((sum + alphas / 2) / alphas) as u8);
        Rgba([red, green, blue, ((alphas + count / 2) / count) as u8])
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    const ALL: [Style; 3] = [Style::Solid, Style::Pixels, Style::Blur];

    fn hidden(x: f64, y: f64, width: f64, height: f64, style: Style) -> HiddenArea {
        HiddenArea {
            area: Crop {
                x,
                y,
                width,
                height,
            },
            style,
        }
    }

    /// Black and white columns, one pixel wide: the finest detail there can be.
    fn stripes(width: u32, height: u32) -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(width, height, |x, _| {
            Rgb([if x % 2 == 0 { 0 } else { 255 }; 3])
        }))
    }

    #[test]
    fn only_the_pixels_of_the_area_change() {
        for style in ALL {
            let image = redact(stripes(200, 100), &[hidden(0.25, 0.2, 0.5, 0.4, style)]);
            assert!(!image.color().has_alpha());
            let (image, original) = (image.into_rgb8(), stripes(200, 100).into_rgb8());
            for (x, y, pixel) in image.enumerate_pixels() {
                if (50..150).contains(&x) && (20..60).contains(&y) {
                    match style {
                        Style::Solid => assert_eq!(pixel.0, [0; 3]),
                        // The stripes are gone: only their average is left.
                        _ => assert!((115..=140).contains(&pixel[0]), "{x} {y} {pixel:?}"),
                    }
                } else {
                    assert_eq!(pixel, original.get_pixel(x, y));
                }
            }
        }
    }

    #[test]
    fn mosaic_has_large_flat_cells() {
        let gradient = DynamicImage::ImageRgb8(RgbImage::from_fn(300, 300, |x, y| {
            Rgb([(x * 255 / 299) as u8, (y * 255 / 299) as u8, 0])
        }));
        let image = redact(gradient, &[hidden(0.0, 0.0, 1.0, 1.0, Style::Pixels)]).into_rgb8();
        let colors: std::collections::HashSet<_> = image.pixels().map(|pixel| pixel.0).collect();
        assert_eq!(colors.len(), (CELLS * CELLS) as usize);
        assert_eq!(image.get_pixel(0, 0), image.get_pixel(99, 99));
        assert_ne!(image.get_pixel(0, 0), image.get_pixel(100, 0));
    }

    /// Letters need more rows than these to be told apart.
    #[test]
    fn lines_of_any_height_are_left_with_a_few_cells() {
        for (width, height) in [(400, 300), (3000, 2000), (1000, 4000)] {
            for line in 1..=width.min(height) {
                let (columns, rows) = cell_grid((width, height), (width, line));
                assert!((1..=CELLS).contains(&rows), "{line}: {rows}");
                assert!(columns <= width.div_ceil(MIN_CELL));
                // Nor when the text is vertical.
                let (columns, _) = cell_grid((width, height), (line, height));
                assert!((1..=CELLS).contains(&columns), "{line}: {columns}");
            }
        }
    }

    #[test]
    fn partly_covered_pixels_are_hidden_too() {
        let area = |x, y, width, height| Crop {
            x,
            y,
            width,
            height,
        };
        assert_eq!(
            covered_pixels((100, 100), area(0.105, 0.1, 0.1, 0.2)),
            (10, 10, 11, 20)
        );
        assert_eq!(
            covered_pixels((10, 10), area(0.1 + 0.2, 0.0, 0.1, 1.0)),
            (3, 0, 1, 10)
        );
        // Outside of the image, or without a size.
        assert_eq!(
            covered_pixels((100, 50), area(-1.0, 2.0, 0.0, 0.0)),
            (0, 49, 1, 1)
        );
        assert_eq!(
            covered_pixels((100, 50), area(0.9, 0.9, 5.0, 5.0)),
            (90, 45, 10, 5)
        );
        assert_eq!(
            covered_pixels((1, 1), area(0.0, 0.0, 1.0, 1.0)),
            (0, 0, 1, 1)
        );
        for (width, height) in [(1, 1), (3, 500), (500, 2)] {
            for style in ALL {
                let image = redact(stripes(width, height), &[hidden(0.0, 0.0, 1.0, 1.0, style)]);
                assert_eq!((image.width(), image.height()), (width, height));
            }
        }
    }

    #[test]
    fn invisible_colors_do_not_come_out() {
        // Transparent pixels can still carry a color: here it is a secret one.
        let image = DynamicImage::ImageRgba8(RgbaImage::from_fn(100, 100, |x, _| {
            Rgba(if x < 50 {
                [255, 0, 0, 0]
            } else {
                [0, 0, 255, 255]
            })
        }));
        for style in ALL {
            let hidden = hidden(0.0, 0.0, 1.0, 1.0, style);
            let result = redact(image.clone(), &[hidden]);
            assert!(result.color().has_alpha());
            for pixel in result.into_rgba8().pixels() {
                assert_eq!(pixel[0], 0, "{pixel:?}");
                if let Style::Solid = style {
                    assert_eq!(pixel.0, [0, 0, 0, 255]);
                }
            }
        }
    }

    #[test]
    fn overlapping_areas_are_applied_in_order() {
        let areas = [
            hidden(0.0, 0.0, 1.0, 1.0, Style::Solid),
            hidden(0.0, 0.0, 1.0, 1.0, Style::Blur),
        ];
        let image = redact(stripes(50, 50), &areas).into_rgb8();
        assert!(image.pixels().all(|pixel| pixel.0 == [0; 3]));
    }
}
