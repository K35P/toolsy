//! Finds the metadata stored in image files, and rewrites or removes it without decoding the
//! image: the pixels stay exactly as they are.

use super::tiff;
use std::ops::Range;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Block {
    Exif,
    Xmp,
    Iptc,
    Comment,
    /// Editing history, previews, videos attached to photos and so on.
    Other,
}

pub enum Action {
    Keep,
    Remove,
    /// New EXIF data.
    Replace(Vec<u8>),
}

type Visit<'a> = &'a mut dyn FnMut(Block, &[u8]) -> Result<Action, String>;

const DAMAGED: &str = "File danneggiato o incompleto";

fn slice(data: &[u8], range: Range<usize>) -> Result<&[u8], String> {
    data.get(range).ok_or_else(|| DAMAGED.into())
}

fn be32(data: &[u8], at: usize) -> Result<usize, String> {
    let bytes = slice(data, at..at + 4)?;
    Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]) as usize)
}

/// Calls `visit` on every block of metadata, and returns the file with the requested changes.
pub fn rewrite(data: Vec<u8>, visit: Visit) -> Result<Vec<u8>, String> {
    if data.starts_with(&[0xFF, 0xD8]) {
        jpeg(&data, visit)
    } else if data.starts_with(b"\x89PNG\r\n\x1a\n") {
        png(&data, visit)
    } else if data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP") {
        webp(&data, visit)
    } else if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        // Tags sit among the pixels, so they are handled in place.
        Ok(match visit(Block::Exif, &data)? {
            Action::Replace(new) => new,
            _ => data,
        })
    } else if data.get(4..8) == Some(b"ftyp") {
        heif(data, visit)
    } else {
        Err("Formato non supportato".into())
    }
}

fn jpeg(data: &[u8], visit: Visit) -> Result<Vec<u8>, String> {
    const EXIF: &[u8] = b"Exif\0";
    let mut output = data[..2].to_vec();
    let mut at = 2;
    loop {
        if *data.get(at).ok_or(DAMAGED)? != 0xFF {
            return Err(DAMAGED.into());
        }
        let marker = *data.get(at + 1).ok_or(DAMAGED)?;
        match marker {
            0xFF => {
                at += 1;
                continue;
            }
            0xD9 => {
                output.extend([0xFF, 0xD9]);
                // Previews, videos and depth maps can follow, with their own metadata.
                let rest = &data[at + 2..];
                if rest.iter().any(|byte| *byte != 0)
                    && matches!(visit(Block::Other, rest)?, Action::Keep)
                {
                    output.extend(rest);
                }
                return Ok(output);
            }
            0x01 | 0xD0..=0xD7 => {
                output.extend([0xFF, marker]);
                at += 2;
                continue;
            }
            _ => {}
        }
        let header = slice(data, at + 2..at + 4)?;
        let end = at + 2 + usize::from(u16::from_be_bytes([header[0], header[1]]));
        let segment = slice(data, at..end)?;
        let content = segment.get(4..).ok_or(DAMAGED)?;
        let block = match marker {
            0xE1 if content.starts_with(EXIF) => Some(Block::Exif),
            0xE1 if content.starts_with(b"http://ns.adobe.com/") => Some(Block::Xmp),
            0xED => Some(Block::Iptc),
            0xFE => Some(Block::Comment),
            // JFIF header, color profile and the color mode written by Adobe programs.
            0xE0 if content.starts_with(b"JFIF\0") => None,
            0xE2 if content.starts_with(b"ICC_PROFILE\0") => None,
            0xEE if content.starts_with(b"Adobe") => None,
            0xE0..=0xEF => Some(Block::Other),
            _ => None,
        };
        let action = match block {
            Some(Block::Exif) => visit(Block::Exif, content.get(6..).unwrap_or_default())?,
            Some(block) => visit(block, content)?,
            None => Action::Keep,
        };
        match action {
            Action::Keep => output.extend(segment),
            Action::Remove => {}
            Action::Replace(exif) => {
                let length = u16::try_from(exif.len() + 8).map_err(|_| DAMAGED)?;
                output.extend([0xFF, 0xE1]);
                output.extend(length.to_be_bytes());
                output.extend(b"Exif\0\0");
                output.extend(exif);
            }
        }
        at = end;
        if marker == 0xDA {
            // Pixels, up to the next marker that is not part of them.
            let length = data[at..]
                .windows(2)
                .position(|pair| pair[0] == 0xFF && !matches!(pair[1], 0x00 | 0xD0..=0xD7))
                .ok_or(DAMAGED)?;
            output.extend(&data[at..at + length]);
            at += length;
        }
    }
}

fn png(data: &[u8], visit: Visit) -> Result<Vec<u8>, String> {
    let mut output = data[..8].to_vec();
    let mut at = 8;
    loop {
        let length = be32(data, at)?;
        let end = at + 12 + length;
        let chunk = slice(data, at..end)?;
        let kind = &chunk[4..8];
        let content = &chunk[8..8 + length];
        let block = match kind {
            b"eXIf" => Some(Block::Exif),
            b"iTXt" if content.starts_with(b"XML:com.adobe.xmp\0") => Some(Block::Xmp),
            b"tEXt" | b"zTXt" | b"iTXt" => Some(Block::Comment),
            b"tIME" | b"caBX" => Some(Block::Other),
            _ => None,
        };
        match block.map_or(Ok(Action::Keep), |block| visit(block, content))? {
            Action::Keep => output.extend(chunk),
            Action::Remove => {}
            Action::Replace(exif) => {
                output.extend((exif.len() as u32).to_be_bytes());
                let start = output.len();
                output.extend(b"eXIf");
                output.extend(exif);
                let checksum = crc32(&output[start..]);
                output.extend(checksum.to_be_bytes());
            }
        }
        at = end;
        if kind == b"IEND" {
            return Ok(output);
        }
    }
}

pub(super) fn crc32(data: &[u8]) -> u32 {
    !data.iter().fold(!0u32, |crc, byte| {
        (0..8).fold(crc ^ u32::from(*byte), |crc, _| {
            (crc >> 1) ^ (0xEDB8_8320 & (crc & 1).wrapping_neg())
        })
    })
}

fn webp(data: &[u8], visit: Visit) -> Result<Vec<u8>, String> {
    let mut output = data[..12].to_vec();
    let mut features = None;
    let (mut has_exif, mut has_xmp) = (false, false);
    let mut at = 12;
    while at + 8 <= data.len() {
        let bytes = [data[at + 4], data[at + 5], data[at + 6], data[at + 7]];
        let length = u32::from_le_bytes(bytes) as usize;
        let content = slice(data, at + 8..at + 8 + length)?;
        let kind = &data[at..at + 4];
        let start = output.len();
        let mut write = |content: &[u8]| {
            output.extend(kind);
            output.extend((content.len() as u32).to_le_bytes());
            output.extend(content);
            output.extend(vec![0; content.len() % 2]);
        };
        match kind {
            b"EXIF" => {
                // Some programs also write the header used in JPEG files.
                let exif = content.strip_prefix(b"Exif\0\0").unwrap_or(content);
                match visit(Block::Exif, exif)? {
                    Action::Keep => write(content),
                    Action::Remove => {}
                    Action::Replace(exif) => write(&exif),
                }
            }
            b"XMP " => {
                if matches!(visit(Block::Xmp, content)?, Action::Keep) {
                    write(content);
                }
            }
            b"VP8X" | b"VP8 " | b"VP8L" | b"ALPH" | b"ANIM" | b"ANMF" | b"ICCP" => write(content),
            _ => {
                if matches!(visit(Block::Other, content)?, Action::Keep) {
                    write(content);
                }
            }
        }
        let is_written = output.len() > start;
        match kind {
            b"VP8X" => features = Some(start + 8),
            b"EXIF" => has_exif |= is_written,
            b"XMP " => has_xmp |= is_written,
            _ => {}
        }
        at += 8 + length + length % 2;
    }
    if let Some(flags) = features.and_then(|at| output.get_mut(at)) {
        *flags = (*flags & !0x0C) | (u8::from(has_exif) << 3) | (u8::from(has_xmp) << 2);
    }
    let length = (output.len() - 8) as u32;
    output[4..8].copy_from_slice(&length.to_le_bytes());
    Ok(output)
}

/// AVIF and HEIC. The position of the pixels is written in many places, so metadata is blanked
/// instead of being cut out.
fn heif(mut data: Vec<u8>, visit: Visit) -> Result<Vec<u8>, String> {
    let mut items = Vec::new();
    for (kind, content) in boxes(&data, 0..data.len())? {
        match &kind {
            b"meta" => items = heif_items(&data, content)?,
            // Editing history and proof of origin.
            b"uuid" => {
                if matches!(visit(Block::Other, &data[content.clone()])?, Action::Remove) {
                    data[content.start - 4..content.start].copy_from_slice(b"free");
                    data[content].fill(0);
                }
            }
            _ => {}
        }
    }
    for (block, extents) in items {
        let mut content = Vec::new();
        for extent in &extents {
            content.extend(slice(&data, extent.clone())?);
        }
        // Already removed.
        if block == Block::Xmp && content.iter().all(|byte| *byte == b' ') {
            continue;
        }
        let new = if block == Block::Exif {
            // A 32 bit number tells how many bytes come before the actual data.
            let start = (be32(&content, 0)?.saturating_add(4)).min(content.len());
            match visit(block, &content[start..])? {
                Action::Keep => continue,
                Action::Replace(exif) if exif.len() == content.len() - start => {
                    [&content[..start], &exif].concat()
                }
                // The rotation of these formats is stored elsewhere.
                _ => {
                    let mut empty = [&[0; 4], tiff::minimal(1).as_slice()].concat();
                    empty.resize(content.len(), 0);
                    empty
                }
            }
        } else {
            match visit(block, &content)? {
                Action::Keep => continue,
                // Spaces, because the content is text.
                _ => vec![b' '; content.len()],
            }
        };
        let mut new = new.into_iter();
        for extent in extents {
            data[extent]
                .iter_mut()
                .zip(new.by_ref())
                .for_each(|(old, new)| *old = new);
        }
    }
    Ok(data)
}

/// Type and position of the content.
type HeifBox = ([u8; 4], Range<usize>);

fn boxes(data: &[u8], range: Range<usize>) -> Result<Vec<HeifBox>, String> {
    let mut found = Vec::new();
    let mut at = range.start;
    while at + 8 <= range.end {
        let kind = [data[at + 4], data[at + 5], data[at + 6], data[at + 7]];
        let (header, length) = match be32(data, at)? {
            0 => (8, range.end - at),
            1 => (16, (be32(data, at + 8)? << 32) | be32(data, at + 12)?),
            length => (8, length),
        };
        let end = at.checked_add(length).ok_or(DAMAGED)?;
        if length < header || end > range.end {
            return Err(DAMAGED.into());
        }
        found.push((kind, at + header..end));
        at = end;
    }
    Ok(found)
}

struct Reader<'a> {
    data: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    /// Big-endian number of 0 to 8 bytes.
    fn number(&mut self, size: usize) -> Result<usize, String> {
        let bytes = slice(self.data, self.at..self.at + size)?;
        self.at += size;
        Ok(bytes
            .iter()
            .fold(0u64, |value, byte| (value << 8) | u64::from(*byte)) as usize)
    }
}

type Item = (Block, Vec<Range<usize>>);

/// Metadata listed in a `meta` box, with its position in the file.
fn heif_items(data: &[u8], meta: Range<usize>) -> Result<Vec<Item>, String> {
    let children = boxes(data, meta.start + 4..meta.end)?;
    let child = |name: &[u8; 4]| {
        children
            .iter()
            .find(|(kind, _)| kind == name)
            .map(|(_, content)| content.clone())
    };
    let (Some(info), Some(location)) = (child(b"iinf"), child(b"iloc")) else {
        return Ok(Vec::new());
    };

    let first = info.start + if data[info.start] == 0 { 6 } else { 8 };
    let mut kinds = Vec::new();
    for (_, entry) in boxes(data, first..info.end)? {
        let version = *data.get(entry.start).ok_or(DAMAGED)?;
        let mut reader = Reader {
            data: &data[..entry.end],
            at: entry.start + 4,
        };
        let id = reader.number(if version >= 3 { 4 } else { 2 })?;
        reader.number(2)?;
        match slice(reader.data, reader.at..reader.at + 4)? {
            b"Exif" => kinds.push((id, Block::Exif)),
            // XMP is the only document that cameras and editors attach.
            b"mime" => kinds.push((id, Block::Xmp)),
            _ => {}
        }
    }

    let version = data[location.start];
    let mut reader = Reader {
        data: &data[..location.end],
        at: location.start + 4,
    };
    let sizes = reader.number(2)?;
    let [offset_size, length_size, base_size, index_size] =
        [12, 8, 4, 0].map(|shift| (sizes >> shift) & 15);
    if [offset_size, length_size, base_size, index_size]
        .iter()
        .any(|size| *size > 8)
    {
        return Err(DAMAGED.into());
    }
    let id_size = if version < 2 { 2 } else { 4 };
    let mut items = Vec::new();
    for _ in 0..reader.number(id_size)? {
        let id = reader.number(id_size)?;
        let method = if version == 0 {
            0
        } else {
            reader.number(2)? & 15
        };
        reader.number(2)?;
        let base = reader.number(base_size)?;
        let mut extents = Vec::new();
        for _ in 0..reader.number(2)? {
            if version > 0 {
                reader.number(index_size)?;
            }
            let start = base
                .checked_add(reader.number(offset_size)?)
                .ok_or(DAMAGED)?;
            let end = start
                .checked_add(reader.number(length_size)?)
                .ok_or(DAMAGED)?;
            extents.push(start..end);
        }
        if let Some((_, block)) = kinds.iter().find(|(kind_id, _)| *kind_id == id) {
            let offset = match method {
                0 => 0,
                1 => child(b"idat").ok_or(DAMAGED)?.start,
                _ => return Err("Metadati salvati in un modo non supportato".into()),
            };
            for extent in &mut extents {
                *extent = extent.start + offset..extent.end + offset;
                slice(data, extent.clone())?;
            }
            items.push((*block, extents));
        }
    }
    Ok(items)
}
