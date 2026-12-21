use super::*;
use exif::{experimental::Writer, Rational};
use image::{DynamicImage, GenericImageView, Rgb, RgbImage};
use std::io::Cursor;

const XMP: &[u8] = b"<x:xmpmeta>Roma</x:xmpmeta>";

fn field(tag: Tag, value: Value) -> exif::Field {
    exif::Field {
        tag,
        ifd_num: In::PRIMARY,
        value,
    }
}

/// Data of a photo taken in Rome with the phone held sideways.
fn exif_data(is_little_endian: bool) -> Vec<u8> {
    let ascii = |text: &str| Value::Ascii(vec![text.into()]);
    let degrees =
        |parts: [u32; 3]| Value::Rational(parts.map(|num| Rational { num, denom: 1 }).to_vec());
    let fields = [
        field(Tag::Make, ascii("Toolsy")),
        field(Tag::Model, ascii("Camera One")),
        field(Tag::Orientation, Value::Short(vec![6])),
        field(Tag::DateTimeOriginal, ascii("2026:12:21 10:30:00")),
        field(Tag::BodySerialNumber, ascii("SERIAL-0042")),
        field(Tag::MakerNote, Value::Undefined(b"private notes".into(), 0)),
        field(Tag::GPSLatitudeRef, ascii("N")),
        field(Tag::GPSLatitude, degrees([41, 54, 0])),
        field(Tag::GPSLongitudeRef, ascii("W")),
        field(Tag::GPSLongitude, degrees([12, 30, 0])),
        field(
            Tag::GPSAreaInformation,
            Value::Undefined(b"ASCII\0\0\0Trastevere".into(), 0),
        ),
    ];
    let mut writer = Writer::new();
    fields.iter().for_each(|field| writer.push_field(field));
    let mut data = Cursor::new(Vec::new());
    writer.write(&mut data, is_little_endian).unwrap();
    data.into_inner()
}

fn picture() -> DynamicImage {
    DynamicImage::ImageRgb8(RgbImage::from_fn(48, 32, |x, y| {
        Rgb([(x * 5) as u8, (y * 7) as u8, 90])
    }))
}

fn encoded(format: image::ImageFormat) -> Vec<u8> {
    let mut data = Cursor::new(Vec::new());
    picture().write_to(&mut data, format).unwrap();
    data.into_inner()
}

fn jpeg_photo() -> Vec<u8> {
    let segment = |marker: u8, content: &[u8]| {
        let length = (content.len() as u16 + 2).to_be_bytes();
        [&[0xFF, marker], &length[..], content].concat()
    };
    let plain = encoded(image::ImageFormat::Jpeg);
    [
        &plain[..2],
        &segment(0xE1, &[b"Exif\0\0", exif_data(false).as_slice()].concat()),
        &segment(0xE1, &[b"http://ns.adobe.com/xap/1.0/\0", XMP].concat()),
        &segment(0xE2, b"ICC_PROFILE\0\x01\x01not a real profile"),
        &segment(0xED, b"Photoshop 3.0\08BIM Roma"),
        &segment(0xFE, b"hello from Roma"),
        &plain[2..],
        b"....ftypmp42 video of Roma",
    ]
    .concat()
}

fn png_photo() -> Vec<u8> {
    let chunk = |kind: &[u8], content: &[u8]| {
        let mut chunk = (content.len() as u32).to_be_bytes().to_vec();
        chunk.extend(kind);
        chunk.extend(content);
        chunk.extend(container::crc32(&chunk[4..]).to_be_bytes());
        chunk
    };
    let plain = encoded(image::ImageFormat::Png);
    // After the header chunk, which always has the same size.
    let (start, rest) = plain.split_at(8 + 25);
    [
        start,
        &chunk(b"eXIf", &exif_data(true)),
        &chunk(b"iTXt", &[b"XML:com.adobe.xmp\0\0\0\0\0", XMP].concat()),
        &chunk(b"tEXt", b"Comment\0hello from Roma"),
        rest,
    ]
    .concat()
}

fn webp_photo() -> Vec<u8> {
    let chunk = |kind: &[u8], content: &[u8]| {
        let mut chunk = kind.to_vec();
        chunk.extend((content.len() as u32).to_le_bytes());
        chunk.extend(content);
        chunk.extend(vec![0; content.len() % 2]);
        chunk
    };
    let plain = encoded(image::ImageFormat::WebP);
    let body = [
        b"WEBP",
        chunk(b"VP8X", &[0x0C, 0, 0, 0, 47, 0, 0, 31, 0, 0]).as_slice(),
        &plain[12..],
        &chunk(b"EXIF", &exif_data(true)),
        &chunk(b"XMP ", XMP),
    ]
    .concat();
    [b"RIFF", &(body.len() as u32).to_le_bytes()[..], &body].concat()
}

/// Only the parts that describe metadata: there is no image inside.
fn heic_photo() -> Vec<u8> {
    let boxed = |kind: &[u8], content: &[u8]| {
        [&(content.len() as u32 + 8).to_be_bytes()[..], kind, content].concat()
    };
    let exif = [&[0; 4], exif_data(false).as_slice()].concat();
    let entry = |id: u16, kind: &[u8], rest: &[u8]| {
        let content = [&[2, 0, 0, 0], &id.to_be_bytes()[..], &[0, 0], kind, rest].concat();
        boxed(b"infe", &content)
    };
    let info = [
        &[0, 0, 0, 0, 0, 3][..],
        &entry(1, b"hvc1", b"\0"),
        &entry(2, b"Exif", b"\0"),
        &entry(3, b"mime", b"\0application/rdf+xml\0"),
    ]
    .concat();
    let meta = |start: u32| {
        let mut location = vec![0, 0, 0, 0, 0x44, 0, 0, 3];
        let mut at = start;
        for (id, length) in [(1u16, 6), (2, exif.len() as u32), (3, XMP.len() as u32)] {
            location.extend(id.to_be_bytes());
            location.extend([0, 0, 0, 1]);
            location.extend(at.to_be_bytes());
            location.extend(length.to_be_bytes());
            at += length;
        }
        let content = [
            &[0; 4],
            boxed(b"iinf", &info).as_slice(),
            &boxed(b"iloc", &location),
        ]
        .concat();
        boxed(b"meta", &content)
    };
    let kind = boxed(b"ftyp", b"heic\0\0\0\0heic");
    let start = (kind.len() + meta(0).len() + 8) as u32;
    let pixels = boxed(b"mdat", &[b"PIXELS", exif.as_slice(), XMP].concat());
    [kind, meta(start), pixels].concat()
}

fn contains(data: &[u8], text: &str) -> bool {
    data.windows(text.len()).any(|part| part == text.as_bytes())
}

fn photos() -> [(&'static str, Vec<u8>); 4] {
    [
        ("jpeg", jpeg_photo()),
        ("png", png_photo()),
        ("webp", webp_photo()),
        ("heic", heic_photo()),
    ]
}

const PRIVATE: [&str; 6] = [
    "Roma",
    "Trastevere",
    "SERIAL-0042",
    "Camera One",
    "private notes",
    "2026:12:21",
];

#[test]
fn metadata_is_found_in_every_format() {
    for (name, photo) in photos() {
        let summary = summarize(photo).unwrap();
        assert_eq!(summary.location, Some((41.9, -12.5)), "{name}");
        assert!(summary.blocks.contains("XMP"), "{name}");
        // Maker note and area, besides the two references of the coordinates.
        assert_eq!(summary.other_tags, 4, "{name}");
        let fields = summary
            .fields
            .iter()
            .map(|field| (field.label, field.value.as_str()))
            .collect::<Vec<_>>();
        assert_eq!(
            fields,
            [
                ("Fotocamera", "Toolsy Camera One"),
                ("Data", "2026-12-21 10:30:00"),
                ("Numero di serie", "SERIAL-0042"),
            ],
            "{name}"
        );
    }
}

#[test]
fn nothing_private_is_left_and_the_image_does_not_change() {
    for (name, photo) in photos() {
        let clean = remove(photo.clone(), Removal::All).unwrap();
        assert_eq!(
            summarize(clean.clone()).unwrap(),
            Summary::default(),
            "{name}"
        );
        for text in PRIVATE {
            assert!(contains(&photo, text) || text == "Roma", "{name}: {text}");
            assert!(!contains(&clean, text), "{name}: {text}");
        }
        if name == "heic" {
            assert_eq!(clean.len(), photo.len());
            assert!(contains(&clean, "PIXELS"));
        } else {
            assert_eq!(
                image::load_from_memory(&clean).unwrap(),
                image::load_from_memory(&photo).unwrap(),
                "{name}"
            );
        }
        // Cleaning twice changes nothing.
        assert_eq!(
            remove(clean.clone(), Removal::All).unwrap(),
            clean,
            "{name}"
        );
    }
}

#[test]
fn photos_keep_their_rotation_and_colors() {
    let dir = std::env::temp_dir().join(format!("toolsy-metadata-{}", std::process::id()));
    fs::create_dir_all(&dir).unwrap();
    for (name, photo) in &photos()[..3] {
        let path = dir.join(format!("photo.{name}"));
        fs::write(&path, remove(photo.clone(), Removal::All).unwrap()).unwrap();
        let image = crate::commands::decode_input(&path).unwrap();
        assert_eq!(image.dimensions(), (32, 48), "{name}");
    }
    assert!(contains(
        &fs::read(dir.join("photo.jpeg")).unwrap(),
        "ICC_PROFILE"
    ));
    fs::remove_dir_all(dir).unwrap();
}

#[test]
fn removing_the_location_keeps_the_rest() {
    for (name, photo) in photos() {
        let clean = remove(photo, Removal::Location).unwrap();
        let summary = summarize(clean.clone()).unwrap();
        assert_eq!(summary.location, None, "{name}");
        assert_eq!(summary.fields.len(), 3, "{name}");
        assert_eq!(summary.other_tags, 1, "{name}");
        assert!(contains(&clean, "private notes"), "{name}");
        for text in ["Trastevere", "<x:xmpmeta>", "video"] {
            assert!(!contains(&clean, text), "{name}: {text}");
        }
    }
}

#[test]
fn tiff_files_lose_their_tags_but_not_their_pixels() {
    let mut photo = encoded(image::ImageFormat::Tiff);
    let start = u32::from_le_bytes(photo[4..8].try_into().unwrap()) as usize;
    let count = usize::from(u16::from_le_bytes([photo[start], photo[start + 1]]));
    // A copy of the directory with two more tags: author and XMP.
    let new_start = photo.len() + photo.len() % 2;
    let mut entries = photo[start + 2..start + 2 + count * 12]
        .chunks(12)
        .map(<[u8]>::to_vec)
        .collect::<Vec<_>>();
    let text_at = new_start + 2 + (count + 2) * 12 + 4;
    for (tag, kind, text, at) in [
        (315u16, 2u16, "Mario Rossi", text_at),
        (700, 1, "xmp of Roma", text_at + 11),
    ] {
        let mut entry = tag.to_le_bytes().to_vec();
        entry.extend(kind.to_le_bytes());
        entry.extend((text.len() as u32).to_le_bytes());
        entry.extend((at as u32).to_le_bytes());
        entries.push(entry);
    }
    entries.sort_by_key(|entry| u16::from_le_bytes([entry[0], entry[1]]));
    photo.resize(new_start, 0);
    photo.extend((entries.len() as u16).to_le_bytes());
    photo.extend(entries.concat());
    photo.extend([0; 4]);
    photo.extend(b"Mario Rossixmp of Roma");
    photo[4..8].copy_from_slice(&(new_start as u32).to_le_bytes());

    assert_eq!(summarize(photo.clone()).unwrap().fields.len(), 1);
    let clean = remove(photo, Removal::All).unwrap();
    assert!(!contains(&clean, "Mario Rossi") && !contains(&clean, "Roma"));
    assert_eq!(summarize(clean.clone()).unwrap(), Summary::default());
    assert_eq!(image::load_from_memory(&clean).unwrap(), picture());
}

#[test]
fn damaged_files_are_refused_without_panicking() {
    for (name, photo) in photos() {
        for length in 0..photo.len() {
            let _ = summarize(photo[..length].to_vec());
            let _ = remove(photo[..length].to_vec(), Removal::Location);
        }
        for at in 0..photo.len() {
            let mut photo = photo.clone();
            photo[at] ^= 0xFF;
            let _ = summarize(photo.clone());
            let _ = remove(photo.clone(), Removal::All);
            let _ = remove(photo, Removal::Location);
        }
        assert!(
            remove(b"not an image".to_vec(), Removal::All).is_err(),
            "{name}"
        );
    }
}
