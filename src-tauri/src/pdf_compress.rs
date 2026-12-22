//! Makes PDF files smaller by encoding their pictures again. Pages keep their text, links,
//! bookmarks and forms, because the document is changed in place and not rebuilt.

use crate::{
    commands::encode_jpeg_pixels,
    pdf::{open_for_editing, parse_for_rendering, protect, resolve},
    resize::scale,
};
use image::{codecs::jpeg::JpegDecoder, DynamicImage, GenericImageView, ImageDecoder};
use lopdf::{content::Content, Dictionary, Document, Object, ObjectId, Stream};
use std::{
    collections::{HashMap, HashSet},
    fs,
    io::Cursor,
    path::Path,
    sync::atomic::{AtomicU64, AtomicUsize, Ordering},
    thread,
};

/// Smaller pictures, usually icons and logos, have little to give.
const MIN_PICTURE_BYTES: usize = 4096;
const MAX_PIXELS: u64 = 100_000_000;
/// Each one can need a few hundred megabytes for large scans.
const MAX_THREADS: usize = 4;
/// Vector drawings can be huge: beyond this, pictures keep their resolution.
const MAX_CONTENT_BYTES: usize = 50_000_000;
const MAX_FORMS: usize = 10_000;
/// Below this quality scanned text cannot be read, so it is better to exceed the requested size.
const MIN_QUALITY: u8 = 10;
const QUALITY_STEP: u8 = 5;
/// What the changes to its dictionary can add to a picture.
const PICTURE_OVERHEAD: u64 = 128;

/// With `max_bytes` it uses the best quality that fits, or the smallest file. A `quality` of 100
/// leaves the pictures untouched. Protected files keep their password.
pub fn compress(
    path: &Path,
    password: Option<&str>,
    quality: u8,
    max_bytes: Option<u64>,
) -> Result<Vec<u8>, String> {
    let original = fs::read(path).map_err(|e| format!("fileUnreadable: {e}"))?;
    let original_size = original.len() as u64;
    if max_bytes.is_some_and(|max| original_size <= max) {
        return Ok(original);
    }
    let mut document = open_for_editing(path, password)?;
    if is_signed(&document) {
        return Err("pdfSigned".into());
    }
    document.prune_objects();
    document.compress();

    let file = Output {
        password,
        pages: document.get_pages().len(),
        is_archival: is_archival(&document),
    };
    let pictures = pictures(&document);
    let changed = match max_bytes {
        None if quality >= 100 => HashMap::new(),
        None => encode_all(&document, &pictures, quality, u64::MAX).unwrap_or_default(),
        Some(max) => {
            let current: u64 = pictures.iter().map(|picture| picture.bytes).sum();
            let others = (file.write(document.clone())?.len() as u64).saturating_sub(current);
            if others + current <= max {
                HashMap::new()
            } else {
                fit_in(&document, &pictures, max.saturating_sub(others))
            }
        }
    };
    for (id, stream) in changed {
        document.objects.insert(id, stream.into());
    }
    let bytes = file.write(document)?;
    // Already optimized files can only grow: keep them as they are.
    Ok(if bytes.len() as u64 >= original_size {
        original
    } else {
        bytes
    })
}

/// Any change would make the signature invalid.
fn is_signed(document: &Document) -> bool {
    fn has_signature(object: &Object) -> bool {
        match object {
            Object::Dictionary(dictionary) => {
                dictionary.has(b"ByteRange")
                    || dictionary.iter().any(|(_, value)| has_signature(value))
            }
            Object::Array(items) => items.iter().any(has_signature),
            _ => false,
        }
    }
    document.objects.values().any(has_signature)
}

/// PDF/A files: the first version of that standard does not allow compressed objects.
fn is_archival(document: &Document) -> bool {
    let metadata = document
        .catalog()
        .ok()
        .and_then(|catalog| resolve(document, catalog.get(b"Metadata").ok()?))
        .and_then(|metadata| metadata.as_stream().ok())
        .and_then(|stream| stream.get_plain_content().ok());
    metadata.is_some_and(|xmp| xmp.windows(11).any(|text| text == b"pdfaid:part"))
}

struct Output<'a> {
    password: Option<&'a str>,
    pages: usize,
    is_archival: bool,
}

impl Output<'_> {
    fn write(&self, mut document: Document) -> Result<Vec<u8>, String> {
        let not_created = |error: std::io::Error| format!("pdfNotCreated: {error}");
        let mut bytes = Vec::new();
        if self.is_archival {
            document.save_to(&mut bytes).map_err(not_created)?;
        } else {
            document.save_modern(&mut bytes).map_err(not_created)?;
        }
        // A smaller file is worth nothing if it cannot be opened.
        if parse_for_rendering(bytes.clone())?.pages().len() != self.pages {
            return Err("pdfNotCreated".into());
        }
        if let Some(password) = self.password {
            protect(&mut document, password)?;
            bytes.clear();
            document.save_to(&mut bytes).map_err(not_created)?;
        }
        Ok(bytes)
    }
}

struct Picture {
    id: ObjectId,
    bytes: u64,
    channels: usize,
    /// Largest size on the pages, in inches. Missing when it is not known.
    inches: Option<(f64, f64)>,
}

/// The pictures that can become smaller JPEG images.
fn pictures(document: &Document) -> Vec<Picture> {
    let sizes = drawn_sizes(document);
    // Transparency would get visible artifacts.
    let masks: HashSet<ObjectId> = document
        .objects
        .values()
        .filter_map(|object| object.as_stream().ok())
        .flat_map(|stream| [stream.dict.get(b"SMask"), stream.dict.get(b"Mask")])
        .filter_map(|mask| mask.ok()?.as_reference().ok())
        .collect();
    document
        .objects
        .iter()
        .filter(|(id, _)| !masks.contains(id))
        .filter_map(|(id, object)| {
            let stream = object.as_stream().ok()?;
            Some(Picture {
                id: *id,
                bytes: stream.content.len() as u64,
                channels: supported_channels(document, stream)?,
                inches: sizes.as_ref().and_then(|sizes| sizes.get(id).copied()),
            })
        })
        .collect()
}

/// Number of color channels, or `None` for what is better left as it is: stencils, black and
/// white scans, palettes, unusual colors, and anything that depends on the exact values.
fn supported_channels(document: &Document, stream: &Stream) -> Option<usize> {
    let entry = |key: &[u8]| resolve(document, stream.dict.get(key).ok()?);
    let is_picture = entry(b"Subtype")?.as_name().ok()? == b"Image"
        && stream.content.len() >= MIN_PICTURE_BYTES
        && entry(b"BitsPerComponent")?.as_i64().ok()? == 8
        && !entry(b"ImageMask").is_some_and(|mask| mask.as_bool().unwrap_or(true))
        // A list of colors to hide, unlike a picture used as a mask.
        && !entry(b"Mask").is_some_and(|mask| mask.as_array().is_ok());
    let depends_on_mask = entry(b"SMask")
        .and_then(|mask| mask.as_stream().ok())
        .is_some_and(|mask| mask.dict.has(b"Matte"));
    // Not resolved by the library: they would be ignored, giving wrong pixels.
    let has_indirect_options = match stream.dict.get(b"DecodeParms") {
        Ok(Object::Reference(_)) => true,
        Ok(Object::Array(items)) => items.iter().any(|item| item.as_reference().is_ok()),
        _ => false,
    };
    if !is_picture || depends_on_mask || has_indirect_options {
        return None;
    }

    let channels = match entry(b"ColorSpace")? {
        Object::Name(name) => match name.as_slice() {
            b"DeviceRGB" => 3,
            b"DeviceGray" => 1,
            _ => return None,
        },
        Object::Array(space) => match space.first()?.as_name().ok()? {
            b"CalRGB" => 3,
            b"CalGray" => 1,
            b"ICCBased" => {
                let profile = resolve(document, space.get(1)?)?.as_stream().ok()?;
                match resolve(document, profile.dict.get(b"N").ok()?)?
                    .as_i64()
                    .ok()?
                {
                    3 => 3,
                    1 => 1,
                    _ => return None,
                }
            }
            _ => return None,
        },
        _ => return None,
    };
    let has_plain_values = entry(b"Decode").is_none_or(|decode| {
        decode.as_array().is_ok_and(|limits| {
            let expected = [0.0, 1.0].into_iter().cycle();
            limits.len() == channels * 2
                && limits
                    .iter()
                    .zip(expected)
                    .all(|(limit, expected)| limit.as_float().is_ok_and(|limit| limit == expected))
        })
    });
    has_plain_values.then_some(channels)
}

/// Best quality that fits in `max_bytes`, or the lowest one.
fn fit_in(document: &Document, pictures: &[Picture], max_bytes: u64) -> HashMap<ObjectId, Stream> {
    let (mut low, mut high) = (MIN_QUALITY / QUALITY_STEP, 95 / QUALITY_STEP);
    let mut best = None;
    while low <= high {
        let step = low + (high - low) / 2;
        match encode_all(document, pictures, step * QUALITY_STEP, max_bytes) {
            Some(changed) => {
                best = Some(changed);
                low = step + 1;
            }
            None => high = step - 1,
        }
    }
    best.or_else(|| encode_all(document, pictures, MIN_QUALITY, u64::MAX))
        .unwrap_or_default()
}

/// The pictures that got smaller, or `None` as soon as all of them take more than `max_bytes`.
fn encode_all(
    document: &Document,
    pictures: &[Picture],
    quality: u8,
    max_bytes: u64,
) -> Option<HashMap<ObjectId, Stream>> {
    let total = AtomicU64::new(0);
    let next = AtomicUsize::new(0);
    let work = || {
        let mut changed = Vec::new();
        while total.load(Ordering::Relaxed) <= max_bytes {
            let Some(picture) = pictures.get(next.fetch_add(1, Ordering::Relaxed)) else {
                break;
            };
            let stream = encode(document, picture, quality);
            let bytes = stream.as_ref().map_or(picture.bytes, |stream| {
                stream.content.len() as u64 + PICTURE_OVERHEAD
            });
            total.fetch_add(bytes, Ordering::Relaxed);
            changed.extend(stream.map(|stream| (picture.id, stream)));
        }
        changed
    };
    let threads = thread::available_parallelism()
        .map_or(1, usize::from)
        .min(MAX_THREADS)
        .min(pictures.len());
    let changed = thread::scope(|scope| {
        let workers: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
        workers
            .into_iter()
            .flat_map(|worker| {
                worker
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            })
            .collect()
    });
    (total.into_inner() <= max_bytes).then_some(changed)
}

/// `None` when the picture cannot be read, or would not get much smaller.
fn encode(document: &Document, picture: &Picture, quality: u8) -> Option<Stream> {
    let stream = document.objects.get(&picture.id)?.as_stream().ok()?;
    let mut image = decode(document, stream, picture.channels)?;
    let (width, height) = image.dimensions();
    if let Some((drawn_width, drawn_height)) = picture.inches {
        let dpi = f64::from(resolution(quality));
        let factor =
            (drawn_width * dpi / f64::from(width)).max(drawn_height * dpi / f64::from(height));
        // A slight reduction would only blur it.
        if factor < 0.9 {
            let side = |length: u32| (f64::from(length) * factor).round().max(1.0) as u32;
            image = scale(&image, (side(width), side(height))).ok()?;
        }
    }

    let (width, height) = image.dimensions();
    let jpeg = if picture.channels == 1 {
        encode_jpeg_pixels(image.into_luma8().as_raw(), 1, (width, height), quality)
    } else {
        encode_jpeg_pixels(image.into_rgb8().as_raw(), 3, (width, height), quality)
    }
    .ok()?;
    // Every encoding loses some detail: it must be worth it.
    if jpeg.len() as u64 + PICTURE_OVERHEAD > picture.bytes * 9 / 10 {
        return None;
    }
    let mut stream = stream.clone();
    stream.set_plain_content(jpeg);
    stream.dict.remove(b"Decode");
    stream.dict.set("Filter", "DCTDecode");
    stream.dict.set("Width", i64::from(width));
    stream.dict.set("Height", i64::from(height));
    Some(stream)
}

/// Pixels per inch to keep. Printed text needs about 150, and 250 are plenty for photos.
fn resolution(quality: u8) -> u32 {
    72 + u32::from(quality) * 9 / 5
}

/// The values as they are stored: the color space of the picture still describes them.
fn decode(document: &Document, stream: &Stream, channels: usize) -> Option<DynamicImage> {
    let side = |key: &[u8]| -> Option<u32> {
        let side = resolve(document, stream.dict.get(key).ok()?)?
            .as_i64()
            .ok()?;
        u32::try_from(side).ok().filter(|side| *side > 0)
    };
    let (width, height) = (side(b"Width")?, side(b"Height")?);
    let pixels = u64::from(width) * u64::from(height);
    if pixels > MAX_PIXELS {
        return None;
    }
    let filters = stream.filters().unwrap_or_default();
    let is_jpeg = |filter: &&[u8]| matches!(*filter, b"DCTDecode" | b"DCT");
    if filters.last().is_some_and(is_jpeg) {
        // Options here can change the meaning of the colors. In a chain, JPEG data can also be
        // wrapped in text or compressed once more.
        if stream.dict.has(b"DecodeParms") {
            return None;
        }
        let mut wrapper = stream.clone();
        let outer = filters[..filters.len() - 1]
            .iter()
            .map(|filter| Object::Name(filter.to_vec()))
            .collect::<Vec<_>>();
        let jpeg = if outer.is_empty() {
            wrapper.content
        } else {
            wrapper.dict.set("Filter", outer);
            wrapper
                .decompressed_content_with_limit(MAX_PIXELS as usize)
                .ok()?
        };
        let decoder = JpegDecoder::new(Cursor::new(jpeg)).ok()?;
        if u64::from(decoder.dimensions().0) * u64::from(decoder.dimensions().1) > MAX_PIXELS {
            return None;
        }
        let image = DynamicImage::from_decoder(decoder).ok()?;
        return (usize::from(image.color().channel_count()) == channels).then_some(image);
    }

    let length = usize::try_from(pixels).ok()? * channels;
    // Some files have a few more bytes at the end.
    let mut values = if filters.is_empty() {
        stream.content.clone()
    } else {
        stream.decompressed_content_with_limit(length + 1024).ok()?
    };
    if values.len() < length || values.len() > length + 16 {
        return None;
    }
    values.truncate(length);
    if channels == 1 {
        image::GrayImage::from_raw(width, height, values).map(DynamicImage::ImageLuma8)
    } else {
        image::RgbImage::from_raw(width, height, values).map(DynamicImage::ImageRgb8)
    }
}

type Matrix = [f64; 6];

const IDENTITY: Matrix = [1.0, 0.0, 0.0, 1.0, 0.0, 0.0];

/// First `a`, then `b`.
fn multiply(a: Matrix, b: Matrix) -> Matrix {
    [
        a[0] * b[0] + a[1] * b[2],
        a[0] * b[1] + a[1] * b[3],
        a[2] * b[0] + a[3] * b[2],
        a[2] * b[1] + a[3] * b[3],
        a[4] * b[0] + a[5] * b[2] + b[4],
        a[4] * b[1] + a[5] * b[3] + b[5],
    ]
}

fn matrix(document: &Document, values: &[Object]) -> Option<Matrix> {
    let mut matrix = IDENTITY;
    if values.len() != matrix.len() {
        return None;
    }
    for (target, value) in matrix.iter_mut().zip(values) {
        *target = f64::from(resolve(document, value)?.as_float().ok()?);
    }
    Some(matrix)
}

/// Follows the drawing instructions of every page to find how large each picture is drawn, in
/// inches. `None` when there is too much to follow.
fn drawn_sizes(document: &Document) -> Option<HashMap<ObjectId, (f64, f64)>> {
    let mut walker = Walker {
        document,
        sizes: HashMap::new(),
        forms: HashSet::new(),
        content_left: MAX_CONTENT_BYTES,
        forms_left: MAX_FORMS,
    };
    for page_id in document.get_pages().into_values() {
        let page = document.get_dictionary(page_id).ok()?;
        let unit = page
            .get(b"UserUnit")
            .ok()
            .and_then(|unit| resolve(document, unit)?.as_float().ok())
            .map_or(1.0, f64::from);
        let content = document
            .get_page_content_with_limit(page_id, walker.content_left)
            .ok()?;
        let scale = unit / 72.0;
        walker.follow(
            &content,
            inherited_resources(document, page),
            [scale, 0.0, 0.0, scale, 0.0, 0.0],
            0,
        )?;
    }
    let Walker {
        mut sizes, forms, ..
    } = walker;
    for id in pictures_drawn_elsewhere(document, &forms) {
        sizes.remove(&id);
    }
    Some(sizes)
}

/// Annotations, patterns and fonts can draw pictures too, at a size that is not known.
fn pictures_drawn_elsewhere(document: &Document, followed: &HashSet<ObjectId>) -> Vec<ObjectId> {
    let used_by = |(id, object): (&ObjectId, &Object)| {
        let dictionary = match object {
            Object::Stream(stream) => &stream.dict,
            object => object.as_dict().ok()?,
        };
        let is_page = matches!(dictionary.get_type(), Ok(b"Page" | b"Pages"));
        if is_page || followed.contains(id) {
            return None;
        }
        let resources = resolve(document, dictionary.get(b"Resources").ok()?)?
            .as_dict()
            .ok()?;
        let objects = resolve(document, resources.get(b"XObject").ok()?)?
            .as_dict()
            .ok()?;
        let ids = objects
            .iter()
            .filter_map(|(_, value)| value.as_reference().ok());
        Some(ids.collect::<Vec<_>>())
    };
    document
        .objects
        .iter()
        .filter_map(used_by)
        .flatten()
        .collect()
}

fn inherited_resources<'a>(document: &'a Document, page: &'a Dictionary) -> Option<&'a Dictionary> {
    let mut node = page;
    // The limit is for damaged files, whose nodes can form a loop.
    for _ in 0..64 {
        if let Ok(resources) = node.get(b"Resources") {
            return resolve(document, resources)?.as_dict().ok();
        }
        node = resolve(document, node.get(b"Parent").ok()?)?
            .as_dict()
            .ok()?;
    }
    None
}

struct Walker<'a> {
    document: &'a Document,
    sizes: HashMap<ObjectId, (f64, f64)>,
    /// Those that were followed.
    forms: HashSet<ObjectId>,
    content_left: usize,
    forms_left: usize,
}

impl<'a> Walker<'a> {
    fn follow(
        &mut self,
        content: &[u8],
        resources: Option<&'a Dictionary>,
        start: Matrix,
        depth: usize,
    ) -> Option<()> {
        self.content_left = self.content_left.checked_sub(content.len())?;
        let objects = resources
            .and_then(|resources| resolve(self.document, resources.get(b"XObject").ok()?))
            .and_then(|objects| objects.as_dict().ok());
        let mut current = start;
        let mut saved = Vec::new();
        for operation in Content::decode(content).ok()?.operations {
            match operation.operator.as_str() {
                "q" => saved.push(current),
                "Q" => current = saved.pop().unwrap_or(current),
                "cm" => current = multiply(matrix(self.document, &operation.operands)?, current),
                "Do" => {
                    let id = operation
                        .operands
                        .first()
                        .and_then(|name| objects?.get(name.as_name().ok()?).ok())
                        .and_then(|object| object.as_reference().ok());
                    if let Some(id) = id {
                        self.draw(id, resources, current, depth)?;
                    }
                }
                _ => {}
            }
        }
        Some(())
    }

    fn draw(
        &mut self,
        id: ObjectId,
        resources: Option<&'a Dictionary>,
        current: Matrix,
        depth: usize,
    ) -> Option<()> {
        let document = self.document;
        let Some(stream) = document
            .objects
            .get(&id)
            .and_then(|object| object.as_stream().ok())
        else {
            return Some(());
        };
        match stream.dict.get(b"Subtype").and_then(Object::as_name) {
            // Pictures fill a square with a side of 1.
            Ok(b"Image") => {
                let width = current[0].hypot(current[1]);
                let height = current[2].hypot(current[3]);
                let size = self.sizes.entry(id).or_default();
                *size = (size.0.max(width), size.1.max(height));
            }
            Ok(b"Form") => {
                self.forms.insert(id);
                self.forms_left = self.forms_left.checked_sub(1)?;
                if depth >= 16 {
                    return None;
                }
                let own = |key: &[u8]| resolve(document, stream.dict.get(key).ok()?);
                let transform = own(b"Matrix")
                    .and_then(|values| matrix(document, values.as_array().ok()?))
                    .unwrap_or(IDENTITY);
                let resources = own(b"Resources")
                    .and_then(|resources| resources.as_dict().ok())
                    .or(resources);
                let content = if stream.dict.has(b"Filter") {
                    stream
                        .decompressed_content_with_limit(self.content_left)
                        .ok()?
                } else {
                    stream.content.clone()
                };
                self.follow(&content, resources, multiply(transform, current), depth + 1)?;
            }
            _ => {}
        }
        Some(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pdf::{open_for_rendering, render_page};
    use image::{Rgb, RgbImage};
    use lopdf::dictionary;
    use std::path::PathBuf;

    /// Smooth, with some detail: it behaves like a photo.
    fn photo(width: u32, height: u32) -> RgbImage {
        RgbImage::from_fn(width, height, |x, y| {
            let noise = (x.wrapping_mul(7919) ^ y.wrapping_mul(104_729)) % 23;
            Rgb([
                (x * 200 / width + noise) as u8,
                (y * 200 / height + noise) as u8,
                (120 + noise) as u8,
            ])
        })
    }

    fn picture_stream(size: (u32, u32), color_space: &str, pixels: Vec<u8>) -> Stream {
        Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(size.0),
                "Height" => i64::from(size.1),
                "ColorSpace" => color_space,
                "BitsPerComponent" => 8,
            },
            pixels,
        )
    }

    fn photo_stream(width: u32, height: u32) -> Stream {
        let pixels = photo(width, height).into_raw();
        picture_stream((width, height), "DeviceRGB", pixels)
    }

    /// One page of 2 x 2 inches with a link, that draws `Im0` with the given instructions.
    fn document(picture: Stream, content: &str) -> (Document, ObjectId) {
        let mut pdf = Document::with_version("1.4");
        let picture = pdf.add_object(picture);
        let pages = pdf.new_object_id();
        let content = pdf.add_object(Stream::new(Dictionary::new(), content.into()));
        let link = pdf.add_object(dictionary! {
            "Type" => "Annot",
            "Subtype" => "Link",
            "Rect" => vec![0.into(), 0.into(), 9.into(), 9.into()],
            "A" => dictionary! { "S" => "URI", "URI" => Object::string_literal("https://example.com") },
        });
        let page = pdf.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages,
            "Contents" => content,
            "Annots" => vec![link.into()],
        });
        pdf.objects.insert(
            pages,
            dictionary! {
                "Type" => "Pages",
                "Count" => 1,
                "Kids" => vec![page.into()],
                "MediaBox" => vec![0.into(), 0.into(), 144.into(), 144.into()],
                "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => picture } },
            }
            .into(),
        );
        let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => pages });
        pdf.trailer.set("Root", catalog);
        (pdf, picture)
    }

    const FULL_PAGE: &str = "q 144 0 0 144 0 0 cm /Im0 Do Q";

    struct TestFile(PathBuf);

    impl TestFile {
        fn new(name: &str, mut document: Document) -> Self {
            let name = format!("toolsy-compress-{name}-{}.pdf", std::process::id());
            let path = std::env::temp_dir().join(name);
            document.save(&path).unwrap();
            Self(path)
        }

        fn with_bytes(name: &str, bytes: &[u8]) -> Self {
            let file = Self::new(name, Document::new());
            fs::write(&file.0, bytes).unwrap();
            file
        }

        fn size(&self) -> u64 {
            fs::metadata(&self.0).unwrap().len()
        }
    }

    impl Drop for TestFile {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    fn images(document: &Document) -> Vec<&Stream> {
        document
            .objects
            .values()
            .filter_map(|object| object.as_stream().ok())
            .filter(|stream| {
                matches!(
                    stream.dict.get(b"Subtype").and_then(Object::as_name),
                    Ok(b"Image")
                )
            })
            .collect()
    }

    fn width(stream: &Stream) -> i64 {
        stream.dict.get(b"Width").unwrap().as_i64().unwrap()
    }

    /// Largest average difference between two renderings, in blocks of 16 x 16 pixels.
    fn difference(a: &TestFile, b: &TestFile, password: Option<&str>) -> f64 {
        let render = |file: &TestFile| {
            let pdf = open_for_rendering(&file.0, password).unwrap();
            render_page(&pdf, 0, |_, _| 1.0).unwrap().to_rgb8()
        };
        let (a, b) = (render(a), render(b));
        assert_eq!(a.dimensions(), b.dimensions());
        let mut largest = 0.0_f64;
        for (left, top) in (0..9).flat_map(|x| (0..9).map(move |y| (x * 16, y * 16))) {
            for channel in 0..3 {
                let sum = |image: &RgbImage| -> f64 {
                    (0..256)
                        .map(|i| image.get_pixel(left + i % 16, top + i / 16)[channel])
                        .map(f64::from)
                        .sum()
                };
                largest = largest.max((sum(&a) - sum(&b)).abs() / 256.0);
            }
        }
        largest
    }

    #[test]
    fn photos_shrink_and_the_page_looks_the_same() {
        let original = TestFile::new("photo", document(photo_stream(1200, 1200), FULL_PAGE).0);
        let bytes = compress(&original.0, None, 70, None).unwrap();
        assert!((bytes.len() as u64) < original.size() / 10);
        let smaller = TestFile::with_bytes("photo-out", &bytes);
        assert!(difference(&original, &smaller, None) < 4.0);

        let result = Document::load_mem(&bytes).unwrap();
        // Two inches at the resolution of this quality.
        assert_eq!(width(images(&result)[0]), 2 * i64::from(resolution(70)));
        assert!(result
            .objects
            .values()
            .any(|object| object.as_dict().is_ok_and(|link| link.has(b"A"))));
    }

    #[test]
    fn lossless_quality_leaves_the_pixels_untouched() {
        let original = TestFile::new("lossless", document(photo_stream(600, 600), FULL_PAGE).0);
        let bytes = compress(&original.0, None, 100, None).unwrap();
        assert!((bytes.len() as u64) < original.size());
        let result = Document::load_mem(&bytes).unwrap();
        assert_eq!(
            images(&result)[0].get_plain_content().unwrap(),
            photo(600, 600).into_raw()
        );
    }

    #[test]
    fn shades_of_gray_stay_gray() {
        let pixels = image::imageops::grayscale(&photo(600, 600));
        let stream = picture_stream((600, 600), "DeviceGray", pixels.into_raw());
        let original = TestFile::new("gray", document(stream, FULL_PAGE).0);
        let bytes = compress(&original.0, None, 60, None).unwrap();
        let smaller = TestFile::with_bytes("gray-out", &bytes);
        assert!(difference(&original, &smaller, None) < 4.0);
        let result = Document::load_mem(&bytes).unwrap();
        let picture = images(&result)[0];
        assert_eq!(picture.filters().unwrap(), [b"DCTDecode"]);
        assert_eq!(
            picture.dict.get(b"ColorSpace").unwrap().as_name().unwrap(),
            b"DeviceGray"
        );
        let jpeg = JpegDecoder::new(Cursor::new(&picture.content)).unwrap();
        assert_eq!(jpeg.color_type().channel_count(), 1);
    }

    #[test]
    fn jpeg_pictures_are_encoded_again() {
        let pixels = photo(1000, 1000);
        let jpeg = encode_jpeg_pixels(pixels.as_raw(), 3, (1000, 1000), 98).unwrap();
        let mut stream = picture_stream((1000, 1000), "DeviceRGB", jpeg);
        stream.dict.set("Filter", vec!["DCTDecode".into()]);
        let original = TestFile::new("jpeg", document(stream, FULL_PAGE).0);
        let bytes = compress(&original.0, None, 60, None).unwrap();
        assert!((bytes.len() as u64) < original.size() / 2);
        let smaller = TestFile::with_bytes("jpeg-out", &bytes);
        assert!(difference(&original, &smaller, None) < 4.0);
    }

    #[test]
    fn requested_size_is_respected_with_the_best_quality() {
        let original = TestFile::new("size", document(photo_stream(1200, 1200), FULL_PAGE).0);
        let mut previous = 0;
        for max in [2_000, 10_000, 40_000] {
            let bytes = compress(&original.0, None, 1, Some(max)).unwrap().len() as u64;
            assert!(bytes <= max, "{bytes} > {max}");
            assert!(bytes > previous, "{max} did not use the available space");
            previous = bytes;
        }
        // Impossible: the smallest file.
        let smallest = compress(&original.0, None, 1, Some(100)).unwrap().len();
        assert!(smallest < 2_000);
        // Already small enough: nothing changes.
        let same = compress(&original.0, None, 1, Some(original.size())).unwrap();
        assert_eq!(same, fs::read(&original.0).unwrap());
    }

    #[test]
    fn small_files_are_returned_as_they_are() {
        let original = TestFile::new("small", document(photo_stream(1200, 1200), FULL_PAGE).0);
        let once = TestFile::with_bytes(
            "small-once",
            &compress(&original.0, None, 50, None).unwrap(),
        );
        let twice = compress(&once.0, None, 50, None).unwrap();
        assert_eq!(twice, fs::read(&once.0).unwrap());
    }

    #[test]
    fn protected_files_keep_their_password() {
        let (mut pdf, _) = document(photo_stream(800, 800), FULL_PAGE);
        protect(&mut pdf, "secret").unwrap();
        let original = TestFile::new("protected", pdf);
        let compress = |password| compress(&original.0, password, 50, None);
        assert_eq!(compress(None).unwrap_err(), "pdfProtected");
        assert_eq!(compress(Some("wrong")).unwrap_err(), "pdfPasswordWrong");
        let bytes = compress(Some("secret")).unwrap();
        assert!((bytes.len() as u64) < original.size() / 5);
        let smaller = TestFile::with_bytes("protected-out", &bytes);
        assert_eq!(
            open_for_editing(&smaller.0, None).unwrap_err(),
            "pdfProtected"
        );
        assert!(difference(&original, &smaller, Some("secret")) < 5.0);
    }

    #[test]
    fn signed_files_are_refused() {
        let (mut pdf, _) = document(photo_stream(300, 300), FULL_PAGE);
        // Signatures can also be written inside their field.
        let field = dictionary! {
            "FT" => "Sig",
            "V" => dictionary! { "ByteRange" => vec![0.into(), 1.into(), 2.into(), 3.into()] },
        };
        pdf.add_object(vec![field.into()]);
        assert!(is_signed(&pdf));
        let file = TestFile::new("signed", pdf);
        assert_eq!(compress(&file.0, None, 50, None).unwrap_err(), "pdfSigned");
    }

    #[test]
    fn delicate_pictures_are_left_alone() {
        let channels = |change: fn(&mut Document, &mut Dictionary)| {
            let (mut pdf, id) = document(photo_stream(100, 100), FULL_PAGE);
            let mut stream = pdf.objects[&id].as_stream().unwrap().clone();
            change(&mut pdf, &mut stream.dict);
            pdf.objects.insert(id, stream.into());
            pictures(&pdf)
                .into_iter()
                .find(|picture| picture.id == id)
                .map(|picture| picture.channels)
        };
        assert_eq!(channels(|_, _| ()), Some(3));
        assert_eq!(
            channels(|pdf, picture| {
                let profile = pdf.add_object(Stream::new(dictionary! { "N" => 3 }, vec![]));
                picture.set("ColorSpace", vec!["ICCBased".into(), profile.into()]);
            }),
            Some(3)
        );
        assert_eq!(
            channels(|_, picture| {
                let limits = [0, 1, 0, 1, 0, 1].map(Object::from).to_vec();
                picture.set("Decode", limits);
            }),
            Some(3)
        );

        let refused: [fn(&mut Document, &mut Dictionary); 9] = [
            |_, picture| picture.set("ColorSpace", "DeviceCMYK"),
            |_, picture| picture.set("BitsPerComponent", 1),
            |_, picture| picture.set("ImageMask", true),
            |_, picture| picture.set("Mask", vec![0.into(), 9.into()]),
            |_, picture| {
                let limits = [1, 0, 1, 0, 1, 0].map(Object::from).to_vec();
                picture.set("Decode", limits);
            },
            |_, picture| {
                let palette = vec!["Indexed".into(), "DeviceRGB".into(), 255.into()];
                picture.set("ColorSpace", palette);
            },
            |pdf, picture| {
                let mask = dictionary! { "Matte" => vec![0.into()] };
                let mask = pdf.add_object(Stream::new(mask, vec![]));
                picture.set("SMask", mask);
            },
            |pdf, picture| {
                let options = pdf.add_object(dictionary! { "Predictor" => 15 });
                picture.set("DecodeParms", options);
            },
            // It is the transparency of another picture.
            |pdf, _| {
                let id = *pdf.objects.keys().next().unwrap();
                pdf.add_object(Stream::new(dictionary! { "SMask" => id }, vec![]));
            },
        ];
        for (index, change) in refused.into_iter().enumerate() {
            assert_eq!(channels(change), None, "case {index}");
        }
    }

    #[test]
    fn sizes_follow_nested_drawings_and_rotations() {
        let near = |size: Option<&(f64, f64)>, expected: (f64, f64)| {
            let (width, height) = *size.unwrap();
            assert!((width - expected.0).abs() < 1e-3 && (height - expected.1).abs() < 1e-3);
        };
        // Drawn twice: the largest one counts, here turned by 90 degrees.
        let content = "q 36 0 0 36 0 0 cm /Im0 Do Q 0 72 -144 0 144 0 cm /Im0 Do";
        let (pdf, id) = document(photo_stream(100, 100), content);
        near(drawn_sizes(&pdf).unwrap().get(&id), (1.0, 2.0));

        let (mut pdf, id) = document(photo_stream(100, 100), "2 0 0 2 0 0 cm /Fm0 Do");
        let form = pdf.add_object(Stream::new(
            dictionary! {
                "Subtype" => "Form",
                "Matrix" => vec![Object::Real(0.5), 0.into(), 0.into(), 1.into(), 0.into(), 0.into()],
                "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => id } },
            },
            b"72 0 0 72 0 0 cm /Im0 Do".to_vec(),
        ));
        let resources = dictionary! { "XObject" => dictionary! { "Fm0" => form } };
        let page = *pdf.get_pages().values().next().unwrap();
        pdf.get_dictionary_mut(page)
            .unwrap()
            .set("Resources", resources);
        near(drawn_sizes(&pdf).unwrap().get(&id), (1.0, 2.0));

        // The same picture in the appearance of an annotation, that is not followed.
        pdf.add_object(Stream::new(
            dictionary! {
                "Subtype" => "Form",
                "Resources" => dictionary! { "XObject" => dictionary! { "Im0" => id } },
            },
            b"/Im0 Do".to_vec(),
        ));
        assert_eq!(drawn_sizes(&pdf).unwrap().get(&id), None);
    }

    #[test]
    fn forms_that_draw_themselves_do_not_hang() {
        let (mut pdf, _) = document(photo_stream(100, 100), "/Fm0 Do");
        let form = pdf.new_object_id();
        let resources = dictionary! { "XObject" => dictionary! { "Fm0" => form } };
        let stream = Stream::new(
            dictionary! { "Subtype" => "Form", "Resources" => resources.clone() },
            b"/Fm0 Do /Fm0 Do".to_vec(),
        );
        pdf.objects.insert(form, stream.into());
        let page = *pdf.get_pages().values().next().unwrap();
        pdf.get_dictionary_mut(page)
            .unwrap()
            .set("Resources", resources);
        assert!(drawn_sizes(&pdf).is_none());
    }

    #[test]
    fn damaged_pictures_are_kept() {
        let mut stream = picture_stream((500, 500), "DeviceRGB", vec![7; 9000]);
        stream.dict.set("Filter", "DCTDecode");
        let (pdf, id) = document(stream, FULL_PAGE);
        let picture = &pictures(&pdf)[0];
        assert_eq!(picture.id, id);
        assert!(encode(&pdf, picture, 50).is_none());
    }
}
