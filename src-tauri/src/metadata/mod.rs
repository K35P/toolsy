mod container;
mod tiff;

use crate::{
    commands::{run_tool, ConversionResult, ToolOutput},
    compress::lowercase_extension,
    settings::SettingsStore,
};
use container::{rewrite, Action, Block};
use exif::{Exif, In, Tag, Value};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    sync::Mutex,
};
use tauri::{AppHandle, State};

const MAX_VALUE_LENGTH: usize = 200;

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub enum Removal {
    All,
    Location,
}

#[derive(Debug, Default, Serialize, PartialEq)]
#[serde(rename_all = "camelCase")]
pub struct Summary {
    /// Decimal degrees, north and east are positive.
    location: Option<(f64, f64)>,
    /// Most useful data, ready to be shown.
    fields: Vec<Field>,
    /// Number of EXIF tags that are not listed.
    other_tags: usize,
    /// Blocks of metadata other than EXIF.
    blocks: BTreeSet<&'static str>,
}

#[derive(Debug, Serialize, PartialEq)]
pub struct Field {
    label: &'static str,
    value: String,
}

#[tauri::command]
pub async fn read_metadata(file_path: PathBuf) -> Result<Summary, String> {
    tauri::async_runtime::spawn_blocking(move || summarize(read_file(&file_path)?))
        .await
        .map_err(|e| format!("Lettura interrotta: {e}"))?
}

/// Copies the image without its metadata. The image itself is not compressed again.
#[tauri::command]
pub async fn remove_metadata(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    input_path: String,
    removal: Removal,
) -> Result<ConversionResult, String> {
    run_tool(&app, &settings, input_path, move |input| {
        Ok(ToolOutput {
            bytes: remove(read_file(input)?, removal)?,
            extension: lowercase_extension(input),
        })
    })
    .await
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("File non leggibile: {e}"))
}

fn is_tiff(data: &[u8]) -> bool {
    data.starts_with(b"II*\0") || data.starts_with(b"MM\0*")
}

fn remove(data: Vec<u8>, removal: Removal) -> Result<Vec<u8>, String> {
    let is_tiff_file = is_tiff(&data);
    rewrite(data, &mut |block, content| {
        Ok(match (block, removal) {
            (Block::Exif, Removal::All) if is_tiff_file => {
                let mut data = content.to_vec();
                tiff::remove_tags(&mut data, &|tag| !tiff::is_structural(tag))?;
                Action::Replace(data)
            }
            (Block::Exif, Removal::All) => match orientation(content) {
                // Without it, photos taken in portrait would be shown sideways.
                Some(orientation @ 2..=8) => Action::Replace(tiff::minimal(orientation)),
                _ => Action::Remove,
            },
            (Block::Exif, Removal::Location) => {
                let mut data = content.to_vec();
                // XMP and IPTC tags of TIFF files can name places too.
                tiff::remove_tags(&mut data, &|tag| {
                    tag == tiff::GPS_IFD || is_tiff_file && matches!(tag, 700 | 33723 | 34377)
                })
                .map_err(|_| "Metadati danneggiati: puoi solo rimuoverli tutti")?;
                Action::Replace(data)
            }
            (Block::Xmp | Block::Iptc | Block::Other, Removal::Location) | (_, Removal::All) => {
                Action::Remove
            }
            (Block::Comment, Removal::Location) => Action::Keep,
        })
    })
}

fn parse(data: &[u8]) -> Option<Exif> {
    exif::Reader::new()
        .continue_on_error(true)
        .read_raw(data.to_vec())
        .or_else(|error| error.distill_partial_result(|_| ()))
        .ok()
}

fn orientation(data: &[u8]) -> Option<u16> {
    let exif = parse(data)?;
    let value = exif.get_field(Tag::Orientation, In::PRIMARY)?;
    value.value.get_uint(0)?.try_into().ok()
}

fn summarize(data: Vec<u8>) -> Result<Summary, String> {
    let mut summary = Summary::default();
    rewrite(data, &mut |block, content| {
        match block {
            Block::Exif => read_exif(content, &mut summary),
            Block::Xmp => _ = summary.blocks.insert("XMP"),
            Block::Iptc => _ = summary.blocks.insert("IPTC"),
            Block::Comment => _ = summary.blocks.insert("Commenti"),
            Block::Other => _ = summary.blocks.insert("Dati aggiuntivi"),
        }
        Ok(Action::Keep)
    })?;
    Ok(summary)
}

fn read_exif(data: &[u8], summary: &mut Summary) {
    let Some(exif) = parse(data) else {
        // Not readable, but still there.
        summary.other_tags += 1;
        return;
    };
    let text = |tag: Tag| {
        let field = exif.get_field(tag, In::PRIMARY)?;
        let text = match &field.value {
            Value::Ascii(parts) => parts
                .iter()
                .map(|part| String::from_utf8_lossy(part).into_owned())
                .collect::<Vec<_>>()
                .join(" "),
            _ => field.display_value().to_string(),
        };
        let text = text.replace('\0', " ");
        let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
        (!text.is_empty()).then(|| text.chars().take(MAX_VALUE_LENGTH).collect::<String>())
    };
    let first = |tags: &[Tag]| tags.iter().find_map(|tag| text(*tag));

    let camera = match (text(Tag::Make), text(Tag::Model)) {
        (Some(make), Some(model)) if !model.to_lowercase().starts_with(&make.to_lowercase()) => {
            Some(format!("{make} {model}"))
        }
        (make, model) => model.or(make),
    };
    let shot = [
        text(Tag::ExposureTime).map(|time| format!("{time} s")),
        text(Tag::FNumber).map(|number| format!("f/{number}")),
        text(Tag::PhotographicSensitivity).map(|iso| format!("ISO {iso}")),
        text(Tag::FocalLength).map(|length| format!("{length} mm")),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" · ");
    let date = first(&[Tag::DateTimeOriginal, Tag::DateTimeDigitized, Tag::DateTime]);

    for (label, value) in [
        ("Fotocamera", camera),
        ("Obiettivo", text(Tag::LensModel)),
        ("Data", date.map(|date| date.replacen(':', "-", 2))),
        ("Scatto", Some(shot).filter(|shot| !shot.is_empty())),
        (
            "Numero di serie",
            first(&[Tag::BodySerialNumber, Tag::LensSerialNumber]),
        ),
        ("Programma", text(Tag::Software)),
        ("Autore", first(&[Tag::Artist, Tag::CameraOwnerName])),
        ("Copyright", text(Tag::Copyright)),
        ("Descrizione", text(Tag::ImageDescription)),
    ] {
        if let Some(value) = value {
            summary.fields.push(Field { label, value });
        }
    }
    summary.location = coordinates(&exif).or(summary.location);

    const LISTED: [Tag; 19] = [
        Tag::Make,
        Tag::Model,
        Tag::LensModel,
        Tag::DateTimeOriginal,
        Tag::DateTimeDigitized,
        Tag::DateTime,
        Tag::ExposureTime,
        Tag::FNumber,
        Tag::PhotographicSensitivity,
        Tag::FocalLength,
        Tag::BodySerialNumber,
        Tag::LensSerialNumber,
        Tag::Software,
        Tag::Artist,
        Tag::CameraOwnerName,
        Tag::Copyright,
        Tag::ImageDescription,
        Tag::GPSLatitude,
        Tag::GPSLongitude,
    ];
    summary.other_tags += exif
        .fields()
        .filter(|field| !LISTED.contains(&field.tag))
        .filter(|field| {
            field.tag.context() != exif::Context::Tiff || !tiff::is_structural(field.tag.number())
        })
        .count();
}

fn coordinates(exif: &Exif) -> Option<(f64, f64)> {
    let degrees = |tag, reference, negative: u8| {
        let Value::Rational(parts) = &exif.get_field(tag, In::PRIMARY)?.value else {
            return None;
        };
        let part = |index: usize| parts.get(index).map_or(0.0, |part| part.to_f64());
        let value = part(0) + part(1) / 60.0 + part(2) / 3600.0;
        let is_negative = match &exif.get_field(reference, In::PRIMARY)?.value {
            Value::Ascii(text) => text.first()?.first()? == &negative,
            _ => false,
        };
        value
            .is_finite()
            .then_some(if is_negative { -value } else { value })
    };
    Some((
        degrees(Tag::GPSLatitude, Tag::GPSLatitudeRef, b'S')?,
        degrees(Tag::GPSLongitude, Tag::GPSLongitudeRef, b'W')?,
    ))
}

#[cfg(test)]
mod tests;
