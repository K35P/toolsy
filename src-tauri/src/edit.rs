use crate::{
    commands::{decode_input, encode_image, kept_format, run_tool, ConversionResult, ToolOutput},
    compress::reject_animation,
    redact::{redact, HiddenArea},
    resize::{scale, QUALITY},
    settings::SettingsStore,
};
use image::{imageops, DynamicImage, GenericImageView, RgbaImage};
use resvg::{
    tiny_skia::{Pixmap, Transform},
    usvg::{fontdb, Options, Tree},
};
use serde::Deserialize;
use std::{
    fs,
    path::PathBuf,
    sync::{Arc, Mutex, OnceLock},
};
use tauri::{ipc::Response, AppHandle, State};

const PREVIEW_SIDE: u32 = 1600;
const MARK_PREVIEW_SIDE: f64 = 800.0;
/// Space around the watermark, relative to the shorter side. The editor uses the same value.
const MARGIN: f64 = 0.03;

/// Applied in this order: rotation, mirroring, hidden areas, crop, watermark.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edits {
    /// Clockwise, in degrees.
    rotation: u32,
    mirrored: bool,
    hidden: Vec<HiddenArea>,
    crop: Crop,
    watermark: Option<Watermark>,
}

/// Relative to the size of the image: from 0 to 1.
#[derive(Clone, Copy, Deserialize)]
pub struct Crop {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Deserialize)]
pub struct Watermark {
    source: MarkSource,
    /// Width relative to the image, from 0 to 1.
    size: f64,
    opacity: f64,
    /// 0 is left or top, 0.5 is the center, 1 is right or bottom.
    x: f64,
    y: f64,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum MarkSource {
    Text { text: String, dark: bool },
    Logo { path: PathBuf },
}

/// Size of the image (two little-endian u32) followed by the WebP bytes of a preview.
#[tauri::command]
pub async fn edit_preview(file_path: PathBuf) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let original = fs::read(&file_path).map_err(|e| format!("fileUnreadable: {e}"))?;
        reject_animation(&original)?;
        let image = decode_input(&file_path)?;
        let (width, height) = image.dimensions();
        let preview = if width.max(height) > PREVIEW_SIDE {
            image.thumbnail(PREVIEW_SIDE, PREVIEW_SIDE)
        } else {
            image
        };
        let mut bytes = [width.to_le_bytes(), height.to_le_bytes()].concat();
        // Only 8 bit pixels are accepted by the encoder.
        let preview = DynamicImage::ImageRgba8(preview.into_rgba8());
        bytes.extend(encode_image(&preview, "webp", 90)?);
        Ok(Response::new(bytes))
    })
    .await
    .map_err(|e| format!("interrupted: {e}"))?
}

/// PNG bytes of the watermark alone, without its opacity.
#[tauri::command]
pub async fn watermark_preview(source: MarkSource) -> Result<Response, String> {
    tauri::async_runtime::spawn_blocking(move || {
        let mark = Mark::open(&source)?;
        let (width, height) = mark.size();
        let mark = mark.draw(MARK_PREVIEW_SIDE / width.max(height))?;
        encode_image(&mark.into(), "png", 100).map(Response::new)
    })
    .await
    .map_err(|e| format!("interrupted: {e}"))?
}

#[tauri::command]
pub async fn edit_image(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    input_path: String,
    edits: Edits,
) -> Result<ConversionResult, String> {
    run_tool(&app, &settings, input_path, move |input| {
        let original = fs::read(input).map_err(|e| format!("fileUnreadable: {e}"))?;
        reject_animation(&original)?;
        let image = apply(decode_input(input)?, &edits)?;
        let extension = kept_format(input, &image);
        Ok(ToolOutput {
            bytes: encode_image(&image, &extension, QUALITY)?,
            extension,
        })
    })
    .await
}

fn apply(image: DynamicImage, edits: &Edits) -> Result<DynamicImage, String> {
    let image = match edits.rotation % 360 {
        90 => image.rotate90(),
        180 => image.rotate180(),
        270 => image.rotate270(),
        _ => image,
    };
    let image = if edits.mirrored { image.fliph() } else { image };
    let image = redact(image, &edits.hidden);
    let (x, y, width, height) = crop_pixels(image.dimensions(), edits.crop);
    let image = image.crop_imm(x, y, width, height);
    match &edits.watermark {
        Some(watermark) => add_watermark(image, watermark),
        None => Ok(image),
    }
}

/// Always inside the image, and never empty.
fn crop_pixels((width, height): (u32, u32), crop: Crop) -> (u32, u32, u32, u32) {
    let side = |start: f64, length: f64, total: u32| {
        let pixels = |value: f64| (value * f64::from(total)).round().max(0.0) as u32;
        let from = pixels(start).min(total.saturating_sub(1));
        let to = pixels(start + length).clamp(from + 1, total.max(from + 1));
        (from, to - from)
    };
    let (x, new_width) = side(crop.x, crop.width, width);
    let (y, new_height) = side(crop.y, crop.height, height);
    (x, y, new_width, new_height)
}

fn add_watermark(image: DynamicImage, watermark: &Watermark) -> Result<DynamicImage, String> {
    let mark = Mark::open(&watermark.source)?;
    let (mark_width, mark_height) = mark.size();
    let (width, height) = (f64::from(image.width()), f64::from(image.height()));
    let margin = width.min(height) * MARGIN;
    let (free_width, free_height) = (width - 2.0 * margin, height - 2.0 * margin);
    let factor = (width * watermark.size)
        .min(free_width)
        .min(free_height * mark_width / mark_height)
        / mark_width;

    let mut mark = mark.draw(factor)?;
    let opacity = watermark.opacity.clamp(0.0, 1.0);
    for pixel in mark.pixels_mut() {
        pixel[3] = (f64::from(pixel[3]) * opacity).round() as u8;
    }
    let place = |free: f64, side: u32, position: f64| {
        (margin + (free - f64::from(side)) * position.clamp(0.0, 1.0)).round() as i64
    };
    let x = place(free_width, mark.width(), watermark.x);
    let y = place(free_height, mark.height(), watermark.y);

    let has_alpha = image.color().has_alpha();
    let mut canvas = image.into_rgba8();
    imageops::overlay(&mut canvas, &mark, x, y);
    let canvas = DynamicImage::ImageRgba8(canvas);
    Ok(if has_alpha {
        canvas
    } else {
        DynamicImage::ImageRgb8(canvas.into_rgb8())
    })
}

enum Mark {
    /// Kept as outlines, to be drawn sharp at any size.
    Text(Box<Tree>),
    Logo(DynamicImage),
}

impl Mark {
    fn open(source: &MarkSource) -> Result<Self, String> {
        match source {
            MarkSource::Text { text, dark } => {
                text_outlines(text, *dark).map(|tree| Self::Text(Box::new(tree)))
            }
            MarkSource::Logo { path } => decode_input(path)
                .map(|logo| Self::Logo(DynamicImage::ImageRgba8(logo.into_rgba8())))
                .map_err(|e| format!("logoUnreadable: {e}")),
        }
    }

    fn size(&self) -> (f64, f64) {
        match self {
            Self::Text(tree) => {
                let bounds = tree.root().abs_bounding_box();
                (f64::from(bounds.width()), f64::from(bounds.height()))
            }
            Self::Logo(logo) => (f64::from(logo.width()), f64::from(logo.height())),
        }
    }

    fn draw(&self, factor: f64) -> Result<RgbaImage, String> {
        let (width, height) = self.size();
        let side = |length: f64| (length * factor).round().max(1.0) as u32;
        let (width, height) = (side(width), side(height));
        match self {
            Self::Logo(logo) => Ok(scale(logo, (width, height))?.into_rgba8()),
            Self::Text(tree) => {
                let bounds = tree.root().abs_bounding_box();
                let mut pixmap = Pixmap::new(width, height).ok_or("watermarkFailed")?;
                let factor = factor as f32;
                let transform =
                    Transform::from_translate(-bounds.x(), -bounds.y()).post_scale(factor, factor);
                resvg::render(tree, transform, &mut pixmap.as_mut());
                let pixels = pixmap
                    .pixels()
                    .iter()
                    .flat_map(|pixel| {
                        let color = pixel.demultiply();
                        [color.red(), color.green(), color.blue(), color.alpha()]
                    })
                    .collect();
                RgbaImage::from_raw(width, height, pixels).ok_or_else(|| "watermarkFailed".into())
            }
        }
    }
}

/// System fonts, listed once because it takes a while, and the family used for watermarks.
fn fonts() -> &'static (Arc<fontdb::Database>, String) {
    static FONTS: OnceLock<(Arc<fontdb::Database>, String)> = OnceLock::new();
    FONTS.get_or_init(|| {
        let mut database = fontdb::Database::new();
        database.load_system_fonts();
        let family = [
            "Helvetica Neue",
            "Segoe UI",
            "Arial",
            "Noto Sans",
            "DejaVu Sans",
            "Liberation Sans",
        ]
        .into_iter()
        .find(|name| {
            database.faces().any(|face| {
                face.families
                    .iter()
                    .any(|(family, _)| family.as_str() == *name)
            })
        })
        .map(str::to_string)
        .or_else(|| Some(database.faces().next()?.families.first()?.0.clone()))
        .unwrap_or_default();
        (Arc::new(database), family)
    })
}

fn text_outlines(text: &str, dark: bool) -> Result<Tree, String> {
    let escape = |text: &str| {
        text.chars()
            .filter(|c| !c.is_control())
            .collect::<String>()
            .replace('&', "&amp;")
            .replace('<', "&lt;")
            .replace('"', "&quot;")
    };
    let (database, family) = fonts();
    let color = if dark { "#0c0d10" } else { "#ffffff" };
    let svg = format!(
        r#"<svg xmlns="http://www.w3.org/2000/svg" width="100" height="100"><text x="0" y="100" font-family="{}" font-size="100" font-weight="600" fill="{color}">{}</text></svg>"#,
        escape(family),
        escape(text.trim()),
    );
    let options = Options {
        fontdb: database.clone(),
        ..Options::default()
    };
    let tree = Tree::from_str(&svg, &options).map_err(|e| format!("textUnusable: {e}"))?;
    let bounds = tree.root().abs_bounding_box();
    if !tree.root().has_children() || bounds.width() < 1.0 || bounds.height() < 1.0 {
        return Err("fontMissing".into());
    }
    Ok(tree)
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage, Rgba};

    const FULL: Crop = Crop {
        x: 0.0,
        y: 0.0,
        width: 1.0,
        height: 1.0,
    };

    /// Red, green, blue and white quarters, clockwise from the top left.
    fn quarters() -> DynamicImage {
        DynamicImage::ImageRgb8(RgbImage::from_fn(40, 20, |x, y| {
            Rgb(match (x < 20, y < 10) {
                (true, true) => [255, 0, 0],
                (false, true) => [0, 255, 0],
                (false, false) => [0, 0, 255],
                (true, false) => [255, 255, 255],
            })
        }))
    }

    fn edited(rotation: u32, mirrored: bool, crop: Crop) -> RgbImage {
        let edits = Edits {
            rotation,
            mirrored,
            hidden: Vec::new(),
            crop,
            watermark: None,
        };
        apply(quarters(), &edits).unwrap().into_rgb8()
    }

    #[test]
    fn rotation_comes_before_mirroring_and_crop() {
        let image = edited(90, false, FULL);
        assert_eq!(image.dimensions(), (20, 40));
        assert_eq!(image.get_pixel(0, 0).0, [255, 255, 255]);
        assert_eq!(image.get_pixel(19, 0).0, [255, 0, 0]);

        let mirrored = edited(90, true, FULL);
        assert_eq!(mirrored.get_pixel(0, 0).0, [255, 0, 0]);

        let bottom_right = Crop {
            x: 0.5,
            y: 0.5,
            width: 0.5,
            height: 0.5,
        };
        let cropped = edited(0, false, bottom_right);
        assert_eq!(cropped.dimensions(), (20, 10));
        assert!(cropped.pixels().all(|pixel| pixel.0 == [0, 0, 255]));
    }

    #[test]
    fn hidden_areas_follow_the_rotation_and_come_before_the_crop() {
        // Exactly what the editor sends.
        let edits: Edits = serde_json::from_str(
            r#"{
                "rotation": 90,
                "mirrored": false,
                "hidden": [{ "x": 0, "y": 0, "width": 1, "height": 0.5, "style": "solid" }],
                "crop": { "x": 0, "y": 0.25, "width": 1, "height": 0.5 },
                "watermark": null
            }"#,
        )
        .unwrap();
        let image = apply(quarters(), &edits).unwrap().into_rgb8();
        assert_eq!(image.dimensions(), (20, 20));
        for (x, y, pixel) in image.enumerate_pixels() {
            let expected = match (x < 10, y < 10) {
                (_, true) => [0, 0, 0],
                (true, false) => [0, 0, 255],
                (false, false) => [0, 255, 0],
            };
            assert_eq!(pixel.0, expected, "{x} {y}");
        }
    }

    #[test]
    fn crop_never_leaves_the_image() {
        let crop = |x, y, width, height| Crop {
            x,
            y,
            width,
            height,
        };
        assert_eq!(
            crop_pixels((100, 50), crop(0.9, 0.9, 5.0, 5.0)),
            (90, 45, 10, 5)
        );
        assert_eq!(
            crop_pixels((100, 50), crop(-1.0, 2.0, 0.0, 0.0)),
            (0, 49, 1, 1)
        );
        assert_eq!(crop_pixels((1, 1), FULL), (0, 0, 1, 1));
    }

    #[test]
    fn logo_is_placed_in_the_chosen_corner() {
        let path = std::env::temp_dir().join(format!("toolsy-logo-{}.png", std::process::id()));
        RgbaImage::from_pixel(10, 10, Rgba([255, 0, 0, 255]))
            .save(&path)
            .unwrap();
        let edits = Edits {
            rotation: 0,
            mirrored: false,
            hidden: Vec::new(),
            crop: FULL,
            watermark: Some(Watermark {
                source: MarkSource::Logo { path: path.clone() },
                size: 0.2,
                opacity: 0.5,
                x: 1.0,
                y: 1.0,
            }),
        };
        let white = DynamicImage::ImageRgb8(RgbImage::from_pixel(200, 100, Rgb([255; 3])));
        let image = apply(white, &edits).unwrap();
        assert!(!image.color().has_alpha());
        let image = image.into_rgb8();
        // 40 pixels wide, 3 pixels from the borders.
        assert_eq!(image.get_pixel(196, 96).0, [255, 127, 127]);
        assert_eq!(image.get_pixel(157, 57).0, [255, 127, 127]);
        assert_eq!(image.get_pixel(198, 98).0, [255; 3]);
        assert_eq!(image.get_pixel(150, 50).0, [255; 3]);
        fs::remove_file(path).unwrap();
    }

    #[test]
    fn text_is_drawn_and_always_fits() {
        for text in ["© Toolsy <&\"> è", "|"] {
            let edits = Edits {
                rotation: 0,
                mirrored: false,
                hidden: Vec::new(),
                crop: FULL,
                watermark: Some(Watermark {
                    source: MarkSource::Text {
                        text: text.into(),
                        dark: false,
                    },
                    size: 1.0,
                    opacity: 1.0,
                    x: 0.5,
                    y: 0.5,
                }),
            };
            let black = DynamicImage::ImageRgb8(RgbImage::new(300, 100));
            let image = apply(black, &edits).unwrap().into_rgb8();
            assert!(image.pixels().any(|pixel| pixel.0 == [255; 3]), "{text}");
            let is_border = |x, y| x < 2 || y < 2 || x > 297 || y > 97;
            assert!(
                image
                    .enumerate_pixels()
                    .all(|(x, y, pixel)| !is_border(x, y) || pixel.0 == [0; 3]),
                "{text}"
            );
        }
        assert!(text_outlines("   ", false).is_err());
    }
}
