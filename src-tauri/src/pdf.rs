use crate::{
    commands::{
        decode_input, effective_output_dir, encode_image, has_transparency, write_new_file,
    },
    settings::SettingsStore,
};
use hayro::{
    hayro_interpret::InterpreterSettings, hayro_syntax::Pdf, vello_cpu::color::palette::css::WHITE,
    PixmapSettings, RenderCache, RenderSettings,
};
use image::{DynamicImage, GenericImageView};
use lopdf::{
    dictionary,
    encryption::{
        crypt_filters::{Aes256CryptFilter, CryptFilter},
        DecryptionError,
    },
    Dictionary, Document, EncryptionState, EncryptionVersion, LoadOptions, Object, ObjectId,
    Permissions, Stream,
};
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, HashMap, HashSet},
    fs,
    io::ErrorKind,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::SystemTime,
};
use tauri::{ipc::Channel, AppHandle, State};

const PREVIEW_SIDE: f32 = 400.0;
const MAX_RENDER_PIXELS: f32 = 60_000_000.0;
/// The renderer stores sizes in 16 bits.
const MAX_RENDER_SIDE: f32 = 32_000.0;
/// A4 in PDF points: pictures become pages that fit in it.
const A4: (f32, f32) = (595.0, 842.0);
const IMAGE_QUALITY: u8 = 92;
const PROTECTED: &str = "pdfProtected";

/// One page of the new document: a page of a PDF, or a whole picture.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PageSource {
    path: PathBuf,
    /// Zero-based page number, missing for pictures.
    page: Option<usize>,
    /// Clockwise, in degrees, added to the rotation the page already has.
    rotation: u32,
}

#[derive(Clone, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase")]
pub enum Output {
    Single,
    Pages,
    Images { format: String, dpi: u32 },
}

#[derive(Deserialize)]
pub struct SaveRequest {
    pages: Vec<PageSource>,
    name: String,
    output: Output,
    /// Needed to open the new PDF files. Pictures cannot be protected.
    password: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PdfOutput {
    path: String,
    count: usize,
}

struct OpenPdf {
    path: PathBuf,
    modified: Option<SystemTime>,
    pdf: Arc<Pdf>,
}

#[derive(Default)]
pub struct PdfCache {
    /// Previews are requested page by page: keep the last document open between them.
    last: Mutex<Option<OpenPdf>>,
    /// Passwords of the protected files opened so far. Only in memory, until the app is closed.
    passwords: Mutex<HashMap<PathBuf, String>>,
}

impl PdfCache {
    pub(crate) fn password(&self, path: &Path) -> Result<Option<String>, String> {
        let passwords = self.passwords.lock().map_err(|_| "interrupted")?;
        Ok(passwords.get(path).cloned())
    }

    fn open(&self, path: &Path) -> Result<Arc<Pdf>, String> {
        let modified = fs::metadata(path).and_then(|meta| meta.modified()).ok();
        let mut last = self.last.lock().map_err(|_| "interrupted")?;
        if let Some(open) = &*last {
            if open.path == path && open.modified == modified {
                return Ok(open.pdf.clone());
            }
        }
        let pdf = Arc::new(open_for_rendering(path, self.password(path)?.as_deref())?);
        *last = Some(OpenPdf {
            path: path.into(),
            modified,
            pdf: pdf.clone(),
        });
        Ok(pdf)
    }
}

fn read_file(path: &Path) -> Result<Vec<u8>, String> {
    fs::read(path).map_err(|e| format!("fileUnreadable: {e}"))
}

pub(crate) fn open_for_rendering(path: &Path, password: Option<&str>) -> Result<Pdf, String> {
    let bytes = match password {
        None => read_file(path)?,
        // Decrypted by the other library, so that both accept the same passwords.
        Some(_) => {
            let mut bytes = Vec::new();
            open_for_editing(path, password)?
                .save_to(&mut bytes)
                .map_err(|e| format!("pdfUnreadable: {e}"))?;
            bytes
        }
    };
    parse_for_rendering(bytes)
}

pub(crate) fn parse_for_rendering(bytes: Vec<u8>) -> Result<Pdf, String> {
    use hayro::hayro_syntax::LoadPdfError;

    Pdf::new(bytes).map_err(|error| match error {
        LoadPdfError::Decryption(_) => PROTECTED.into(),
        LoadPdfError::Invalid => "pdfUnreadable".into(),
    })
}

/// Files that need a password are decrypted with the given one.
pub(crate) fn open_for_editing(path: &Path, password: Option<&str>) -> Result<Document, String> {
    let bytes = read_file(path)?;
    let unreadable = |error| format!("pdfUnreadable: {error}");
    let document = Document::load_mem(&bytes).map_err(unreadable)?;
    if document.is_encrypted() {
        let password = password.ok_or(PROTECTED)?;
        return match Document::load_mem_with_options(&bytes, LoadOptions::with_password(password)) {
            Ok(document) if !document.is_encrypted() => Ok(document),
            Ok(_) | Err(lopdf::Error::InvalidPassword) => Err("pdfPasswordWrong".into()),
            Err(error) => Err(unreadable(error)),
        };
    }
    // It opens without a password, but its author restricted what can be done with it.
    if document.was_encrypted() {
        return Err("pdfRestricted".into());
    }
    Ok(document)
}

/// With AES-256. The same password opens the document and gives full control over it.
pub(crate) fn protect(document: &mut Document, password: &str) -> Result<(), String> {
    let mut random = [0; 48];
    getrandom::fill(&mut random).map_err(|e| format!("pdfNotCreated: {e}"))?;
    let (key, id) = random.split_at(32);
    let id = Object::string_literal(id);
    document.trailer.set("ID", vec![id.clone(), id]);
    // The first version that includes this kind of protection.
    document.version = "2.0".into();

    let filter: Arc<dyn CryptFilter> = Arc::new(Aes256CryptFilter);
    let state = EncryptionState::try_from(EncryptionVersion::V5 {
        encrypt_metadata: true,
        crypt_filters: BTreeMap::from([(b"StdCF".to_vec(), filter)]),
        file_encryption_key: key,
        stream_filter: b"StdCF".to_vec(),
        string_filter: b"StdCF".to_vec(),
        owner_password: password,
        user_password: password,
        permissions: Permissions::all(),
    });
    state
        .and_then(|state| document.encrypt(&state))
        .map_err(|error| match error {
            // The standard leaves out emoji and invisible characters.
            lopdf::Error::Decryption(DecryptionError::StringPrep(_)) => {
                "passwordUnsupported".into()
            }
            error => format!("pdfNotCreated: {error}"),
        })
}

/// A correct password is remembered for the previews and for saving.
#[tauri::command]
pub async fn pdf_page_count(
    cache: State<'_, Arc<PdfCache>>,
    file_path: PathBuf,
    password: Option<String>,
) -> Result<usize, String> {
    let cache = Arc::clone(&cache);
    tauri::async_runtime::spawn_blocking(move || count_pages(&cache, &file_path, password))
        .await
        .map_err(|e| format!("interrupted: {e}"))?
}

fn count_pages(cache: &PdfCache, path: &Path, password: Option<String>) -> Result<usize, String> {
    let password = match password {
        Some(password) => Some(password),
        None => cache.password(path)?,
    };
    let count = open_for_editing(path, password.as_deref())?
        .get_pages()
        .len();
    // Both libraries must agree, or previews would not match the saved pages.
    if count == 0 || count != open_for_rendering(path, password.as_deref())?.pages().len() {
        return Err("pdfEmpty".into());
    }
    if let Some(password) = password {
        let mut passwords = cache.passwords.lock().map_err(|_| "interrupted")?;
        passwords.insert(path.into(), password);
    }
    Ok(count)
}

#[tauri::command]
pub async fn pdf_page_preview(
    cache: State<'_, Arc<PdfCache>>,
    file_path: PathBuf,
    page: usize,
) -> Result<tauri::ipc::Response, String> {
    let cache = Arc::clone(&cache);
    tauri::async_runtime::spawn_blocking(move || {
        let pdf = cache.open(&file_path)?;
        let image = render_page(&pdf, page, |width, height| PREVIEW_SIDE / width.max(height))?;
        encode_image(&image, "png", 100)
    })
    .await
    .map_err(|e| format!("interrupted: {e}"))?
    .map(tauri::ipc::Response::new)
}

pub(crate) fn render_page(
    pdf: &Pdf,
    page: usize,
    scale: impl Fn(f32, f32) -> f32,
) -> Result<DynamicImage, String> {
    let page = pdf.pages().get(page).ok_or("pageNotFound")?;
    let (width, height) = page.render_dimensions();
    if !(width > 0.0 && height > 0.0) {
        return Err("pageUnreadable".into());
    }
    let scale = scale(width, height)
        .min((MAX_RENDER_PIXELS / (width * height)).sqrt())
        .min(MAX_RENDER_SIDE / width.max(height))
        // Never less than one pixel, even for very narrow pages.
        .max(1.0 / width.min(height));
    let pixmap = hayro::render(
        page,
        &RenderCache::new(),
        &InterpreterSettings::default(),
        &RenderSettings::default(),
        &PixmapSettings {
            x_scale: scale,
            y_scale: scale,
            bg_color: WHITE,
        },
    );
    // The background is opaque, so there is no premultiplied alpha to undo.
    image::RgbaImage::from_raw(
        u32::from(pixmap.width()),
        u32::from(pixmap.height()),
        pixmap.data_as_u8_slice().to_vec(),
    )
    .map(|image| DynamicImage::ImageRgb8(DynamicImage::ImageRgba8(image).into_rgb8()))
    .ok_or_else(|| "pageUnreadable".into())
}

#[tauri::command]
pub async fn save_pdf(
    app: AppHandle,
    settings: State<'_, Mutex<SettingsStore>>,
    cache: State<'_, Arc<PdfCache>>,
    request: SaveRequest,
    on_progress: Channel<usize>,
) -> Result<PdfOutput, String> {
    let output_dir = effective_output_dir(&app, &settings)?;
    fs::create_dir_all(&output_dir).map_err(|e| e.to_string())?;
    let cache = Arc::clone(&cache);
    tauri::async_runtime::spawn_blocking(move || {
        save(&cache, &request, &output_dir, |done| {
            // The window may have been reloaded meanwhile.
            let _ = on_progress.send(done);
        })
    })
    .await
    .map_err(|e| format!("interrupted: {e}"))?
}

/// The name typed by the user, without what a file name cannot contain.
fn clean_name(name: &str) -> String {
    let name = name
        .chars()
        .filter(|c| !c.is_control() && !r#"/\:*?"<>|"#.contains(*c))
        .take(120)
        .collect::<String>();
    let name = name.trim().trim_matches('.').trim();
    let name = match name.get(name.len().saturating_sub(4)..) {
        Some(end) if end.eq_ignore_ascii_case(".pdf") => name[..name.len() - 4].trim(),
        _ => name,
    };
    if name.is_empty() {
        "Document".into()
    } else {
        name.into()
    }
}

fn save(
    cache: &PdfCache,
    request: &SaveRequest,
    output_dir: &Path,
    on_progress: impl Fn(usize),
) -> Result<PdfOutput, String> {
    let SaveRequest {
        pages,
        name,
        output,
        password,
    } = request;
    let name = clean_name(name);
    let name = name.as_str();
    let new_assembler = || Assembler {
        cache,
        password: password.as_deref(),
        files: HashMap::new(),
    };
    if pages.is_empty() {
        return Err("nothingToSave".into());
    }
    let saved = |path: PathBuf| PdfOutput {
        path: path.to_string_lossy().into_owned(),
        count: pages.len(),
    };
    if let Output::Single = output {
        let bytes = new_assembler().build(pages, &on_progress)?;
        return write_new_file(output_dir, name, "pdf", &bytes).map(saved);
    }

    let dir = create_new_dir(output_dir, name)?;
    let result = (|| {
        let mut assembler = new_assembler();
        let mut opened: Option<(&Path, Pdf)> = None;
        let digits = pages.len().to_string().len();
        for (index, source) in pages.iter().enumerate() {
            let (bytes, extension) = match output {
                Output::Images { format, dpi } => {
                    let image = match source.page {
                        None => decode_input(&source.path)?,
                        Some(page) => {
                            if opened.as_ref().is_none_or(|(path, _)| *path != source.path) {
                                let password = cache.password(&source.path)?;
                                let pdf = open_for_rendering(&source.path, password.as_deref())?;
                                opened = Some((&source.path, pdf));
                            }
                            let (_, pdf) = opened.as_ref().ok_or("pdfUnreadable")?;
                            render_page(pdf, page, |_, _| *dpi as f32 / 72.0)?
                        }
                    };
                    let image = rotate(image, source.rotation);
                    (
                        encode_image(&image, format, IMAGE_QUALITY)?,
                        format.as_str(),
                    )
                }
                _ => (
                    assembler.build(std::slice::from_ref(source), &|_| ())?,
                    "pdf",
                ),
            };
            let stem = format!("{name} {:0digits$}", index + 1);
            write_new_file(&dir, &stem, extension, &bytes)?;
            on_progress(index + 1);
        }
        Ok(())
    })();
    match result {
        Ok(()) => Ok(saved(dir)),
        Err(error) => {
            // This run created the folder, so it only holds an incomplete result.
            let _ = fs::remove_dir_all(&dir);
            Err(error)
        }
    }
}

fn create_new_dir(parent: &Path, name: &str) -> Result<PathBuf, String> {
    let mut dir = parent.join(name);
    let mut suffix = 1;
    loop {
        match fs::create_dir(&dir) {
            Ok(()) => return Ok(dir),
            Err(error) if error.kind() == ErrorKind::AlreadyExists => {
                dir = parent.join(format!("{name} ({suffix})"));
                suffix += 1;
            }
            Err(error) => return Err(format!("folderNotCreated: {error}")),
        }
    }
}

fn rotate(image: DynamicImage, degrees: u32) -> DynamicImage {
    match degrees % 360 {
        90 => image.rotate90(),
        180 => image.rotate180(),
        270 => image.rotate270(),
        _ => image,
    }
}

struct EditableFile {
    document: Document,
    /// In reading order.
    pages: Vec<ObjectId>,
}

/// Builds new documents out of pages taken from other files, which stay open between builds.
struct Assembler<'a> {
    cache: &'a PdfCache,
    /// For the new documents.
    password: Option<&'a str>,
    files: HashMap<PathBuf, EditableFile>,
}

impl Assembler<'_> {
    fn build(
        &mut self,
        sources: &[PageSource],
        on_progress: &impl Fn(usize),
    ) -> Result<Vec<u8>, String> {
        for source in sources.iter().filter(|source| source.page.is_some()) {
            if !self.files.contains_key(&source.path) {
                let password = self.cache.password(&source.path)?;
                let document = open_for_editing(&source.path, password.as_deref())?;
                let pages = document.get_pages().into_values().collect();
                self.files
                    .insert(source.path.clone(), EditableFile { document, pages });
            }
        }

        let mut target = Document::with_version("1.7");
        let root = target.new_object_id();
        let mut copies = HashMap::new();
        // Reserve the new pages first, so that links between them can be kept.
        let mut kids = Vec::with_capacity(sources.len());
        for source in sources {
            let id = target.new_object_id();
            if let Some(page) = source.page {
                let old = *self.files[&source.path]
                    .pages
                    .get(page)
                    .ok_or("pageNotFound")?;
                copies
                    .entry(source.path.as_path())
                    .or_insert_with(HashMap::new)
                    .entry(old)
                    .or_insert(id);
            }
            kids.push(id);
        }

        for (index, (source, id)) in sources.iter().zip(&kids).enumerate() {
            let mut page = match source.page {
                Some(page) => {
                    let file = &self.files[&source.path];
                    let copied = copies.entry(source.path.as_path()).or_default();
                    copy_page(file, file.pages[page], &mut target, copied)?
                }
                None => image_page(&decode_input(&source.path)?, &mut target)?,
            };
            let rotation = page
                .get(b"Rotate")
                .and_then(Object::as_i64)
                .unwrap_or_default();
            page.set(
                "Rotate",
                (rotation + i64::from(source.rotation)).rem_euclid(360),
            );
            page.set("Parent", root);
            target.objects.insert(*id, page.into());
            on_progress(index + 1);
        }

        target.objects.insert(
            root,
            dictionary! {
                "Type" => "Pages",
                "Count" => kids.len() as i64,
                "Kids" => kids.into_iter().map(Object::from).collect::<Vec<_>>(),
            }
            .into(),
        );
        let catalog = target.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
        target.trailer.set("Root", catalog);
        target.compress();
        if let Some(password) = self.password {
            protect(&mut target, password)?;
        }
        let mut bytes = Vec::new();
        target
            .save_to(&mut bytes)
            .map_err(|e| format!("pdfNotCreated: {e}"))?;
        Ok(bytes)
    }
}

/// Follows references, without looping forever on damaged files.
pub(crate) fn resolve<'a>(document: &'a Document, mut object: &'a Object) -> Option<&'a Object> {
    for _ in 0..32 {
        match object {
            Object::Reference(id) => object = document.objects.get(id)?,
            _ => return Some(object),
        }
    }
    None
}

/// Copies a page and everything it uses. `copied` maps old objects to new ones, so that fonts
/// and images shared by many pages are stored once.
fn copy_page(
    file: &EditableFile,
    page_id: ObjectId,
    target: &mut Document,
    copied: &mut HashMap<ObjectId, ObjectId>,
) -> Result<Dictionary, String> {
    let source = &file.document;
    let mut page = source
        .get_dictionary(page_id)
        .map_err(|e| format!("pageUnreadable: {e}"))?
        .clone();

    // These can be set once for many pages, on the nodes above them.
    let mut visited = HashSet::new();
    let mut parent = page.get(b"Parent").and_then(Object::as_reference).ok();
    while let Some(id) = parent.filter(|id| visited.insert(*id)) {
        let Ok(node) = source.get_dictionary(id) else {
            break;
        };
        for key in ["Resources", "MediaBox", "CropBox", "Rotate"] {
            if let (false, Ok(value)) = (page.has(key.as_bytes()), node.get(key.as_bytes())) {
                page.set(key, value.clone());
            }
        }
        parent = node.get(b"Parent").and_then(Object::as_reference).ok();
    }
    if let Some(rotation) = page.get(b"Rotate").ok().and_then(|r| resolve(source, r)) {
        let rotation = rotation.clone();
        page.set("Rotate", rotation);
    }
    // They point into document-wide structures that are not copied.
    for key in ["Parent", "StructParents", "B"] {
        page.remove(key.as_bytes());
    }

    // A list instead of recursion: damaged files can chain objects very deeply.
    let mut missing = Vec::new();
    let mut page = Object::Dictionary(page);
    remap(&mut page, source, target, copied, &mut missing);
    while let Some((old, new)) = missing.pop() {
        let mut object = source.objects.get(&old).cloned().unwrap_or(Object::Null);
        remap(&mut object, source, target, copied, &mut missing);
        target.objects.insert(new, object);
    }
    match page {
        Object::Dictionary(page) => Ok(page),
        _ => Err("pageUnreadable".into()),
    }
}

/// Points the references inside an object to their copies, and lists what is still to be copied.
fn remap(
    object: &mut Object,
    source: &Document,
    target: &mut Document,
    copied: &mut HashMap<ObjectId, ObjectId>,
    missing: &mut Vec<(ObjectId, ObjectId)>,
) {
    match object {
        Object::Reference(old) => {
            if let Some(new) = copied.get(old) {
                *old = *new;
                return;
            }
            // Links to pages left out would otherwise bring in the whole document.
            let is_structure = source.get_dictionary(*old).is_ok_and(|dictionary| {
                dictionary
                    .get(b"Type")
                    .and_then(Object::as_name)
                    .is_ok_and(|name| matches!(name, b"Page" | b"Pages" | b"Catalog"))
            });
            if is_structure {
                *object = Object::Null;
            } else {
                let new = target.new_object_id();
                copied.insert(*old, new);
                missing.push((*old, new));
                *old = new;
            }
        }
        Object::Array(items) => {
            for item in items {
                remap(item, source, target, copied, missing);
            }
        }
        Object::Dictionary(dictionary) => {
            for (_, value) in dictionary.iter_mut() {
                remap(value, source, target, copied, missing);
            }
        }
        Object::Stream(stream) => {
            for (_, value) in stream.dict.iter_mut() {
                remap(value, source, target, copied, missing);
            }
        }
        _ => {}
    }
}

/// A page with the proportions of the picture, as large as it can be within A4.
fn image_page(image: &DynamicImage, target: &mut Document) -> Result<Dictionary, String> {
    let (width, height) = image.dimensions();
    let mut picture = dictionary! {
        "Type" => "XObject",
        "Subtype" => "Image",
        "Width" => i64::from(width),
        "Height" => i64::from(height),
        "ColorSpace" => "DeviceRGB",
        "BitsPerComponent" => 8,
    };
    let picture = if has_transparency(image) {
        let rgba = image.to_rgba8();
        let alpha = rgba.pixels().map(|pixel| pixel[3]).collect();
        let mask = target.add_object(Stream::new(
            dictionary! {
                "Type" => "XObject",
                "Subtype" => "Image",
                "Width" => i64::from(width),
                "Height" => i64::from(height),
                "ColorSpace" => "DeviceGray",
                "BitsPerComponent" => 8,
            },
            alpha,
        ));
        picture.set("SMask", mask);
        let colors = rgba.pixels().flat_map(|p| [p[0], p[1], p[2]]).collect();
        Stream::new(picture, colors)
    } else {
        picture.set("Filter", "DCTDecode");
        let jpeg = encode_image(image, "jpeg", IMAGE_QUALITY)?;
        Stream::new(picture, jpeg).with_compression(false)
    };
    let picture = target.add_object(picture);

    let (width, height) = (width as f32, height as f32);
    let (max_width, max_height) = if width > height { (A4.1, A4.0) } else { A4 };
    let scale = (max_width / width).min(max_height / height);
    let (width, height) = (width * scale, height * scale);
    let content = target.add_object(Stream::new(
        Dictionary::new(),
        format!("q {width} 0 0 {height} 0 0 cm /Picture Do Q").into_bytes(),
    ));
    Ok(dictionary! {
        "Type" => "Page",
        "MediaBox" => vec![0.into(), 0.into(), width.into(), height.into()],
        "Resources" => dictionary! { "XObject" => dictionary! { "Picture" => picture } },
        "Contents" => content,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{Rgb, RgbImage};

    const RED: [u8; 3] = [255, 0, 0];
    const GREEN: [u8; 3] = [0, 255, 0];
    const BLUE: [u8; 3] = [0, 0, 255];

    fn test_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("toolsy-{name}-{}", std::process::id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// One 200x100 page per color, with size and rotation inherited from the parent node.
    /// Every page links to the last one.
    fn write_pdf(path: &Path, colors: &[[u8; 3]], rotation: i64) {
        let mut pdf = Document::with_version("1.5");
        let root = pdf.new_object_id();
        let ids = colors
            .iter()
            .map(|_| pdf.new_object_id())
            .collect::<Vec<_>>();
        for (id, color) in ids.iter().zip(colors) {
            let [r, g, b] = color.map(|channel| f32::from(channel) / 255.0);
            let content = pdf.add_object(Stream::new(
                Dictionary::new(),
                format!("{r} {g} {b} rg 0 0 200 100 re f").into_bytes(),
            ));
            let link = pdf.add_object(dictionary! {
                "Type" => "Annot",
                "Subtype" => "Link",
                "Rect" => vec![0.into(), 0.into(), 1.into(), 1.into()],
                "Dest" => vec![(*ids.last().unwrap()).into(), "Fit".into()],
            });
            let page = dictionary! {
                "Type" => "Page",
                "Parent" => root,
                "Contents" => content,
                "Annots" => vec![link.into()],
            };
            pdf.objects.insert(*id, page.into());
        }
        pdf.objects.insert(
            root,
            dictionary! {
                "Type" => "Pages",
                "Count" => ids.len() as i64,
                "Kids" => ids.into_iter().map(Object::from).collect::<Vec<_>>(),
                "MediaBox" => vec![0.into(), 0.into(), 200.into(), 100.into()],
                "Resources" => Dictionary::new(),
                "Rotate" => rotation,
            }
            .into(),
        );
        let catalog = pdf.add_object(dictionary! { "Type" => "Catalog", "Pages" => root });
        pdf.trailer.set("Root", catalog);
        pdf.save(path).unwrap();
    }

    fn page(path: &Path, page: usize, rotation: u32) -> PageSource {
        PageSource {
            path: path.into(),
            page: Some(page),
            rotation,
        }
    }

    fn save_to(
        dir: &Path,
        pages: &[PageSource],
        name: &str,
        output: &Output,
    ) -> Result<PdfOutput, String> {
        save(
            &PdfCache::default(),
            &request(pages, name, output),
            dir,
            |_| (),
        )
    }

    fn request(pages: &[PageSource], name: &str, output: &Output) -> SaveRequest {
        SaveRequest {
            pages: pages.to_vec(),
            name: name.into(),
            output: output.clone(),
            password: None,
        }
    }

    /// Size and central color of every page.
    fn describe(path: &Path) -> Vec<((u32, u32), [u8; 3])> {
        let pdf = open_for_rendering(path, None).unwrap();
        (0..pdf.pages().len())
            .map(|index| {
                let image = render_page(&pdf, index, |_, _| 1.0).unwrap();
                let (width, height) = image.dimensions();
                let color = image.to_rgb8().get_pixel(width / 2, height / 2).0;
                ((width, height), color)
            })
            .collect()
    }

    #[test]
    fn pages_of_different_files_are_merged_reordered_and_rotated() {
        let dir = test_dir("pdf-merge");
        let (a, b) = (dir.join("a.pdf"), dir.join("b.pdf"));
        write_pdf(&a, &[RED, GREEN], 0);
        write_pdf(&b, &[BLUE], 90);
        let pages = [
            page(&b, 0, 0),
            page(&a, 1, 90),
            page(&a, 0, 0),
            page(&b, 0, 270),
        ];
        let saved = save_to(&dir, &pages, "merged", &Output::Single).unwrap();
        assert_eq!(saved.count, 4);
        assert_eq!(
            describe(Path::new(&saved.path)),
            [
                ((100, 200), BLUE),
                ((100, 200), GREEN),
                ((200, 100), RED),
                ((200, 100), BLUE),
            ]
        );
        assert_eq!(
            open_for_editing(Path::new(&saved.path), None)
                .unwrap()
                .get_pages()
                .len(),
            4
        );
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn extracted_pages_do_not_carry_the_rest_of_the_document() {
        let dir = test_dir("pdf-extract");
        let path = dir.join("a.pdf");
        write_pdf(&path, &[RED, GREEN, BLUE], 0);
        let saved = save_to(&dir, &[page(&path, 0, 0)], "one", &Output::Single).unwrap();
        let document = open_for_editing(Path::new(&saved.path), None).unwrap();
        // Catalog, page tree, page, content, link and cross-reference table.
        assert_eq!(document.objects.len(), 6);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn every_page_becomes_a_file_in_a_new_folder() {
        let dir = test_dir("pdf-split");
        let path = dir.join("a.pdf");
        write_pdf(&path, &[RED, GREEN], 0);
        let pages = [page(&path, 0, 0), page(&path, 1, 90)];

        let saved = save_to(&dir, &pages, "split", &Output::Pages).unwrap();
        let folder = PathBuf::from(&saved.path);
        assert_eq!(describe(&folder.join("split 1.pdf")), [((200, 100), RED)]);
        assert_eq!(describe(&folder.join("split 2.pdf")), [((100, 200), GREEN)]);

        let images = Output::Images {
            format: "png".into(),
            dpi: 144,
        };
        let saved = save_to(&dir, &pages, "split", &images).unwrap();
        assert_eq!(PathBuf::from(&saved.path), dir.join("split (1)"));
        let image = image::open(dir.join("split (1)/split 2.png")).unwrap();
        assert_eq!(image.dimensions(), (200, 400));
        assert_eq!(image.to_rgb8().get_pixel(100, 200).0, GREEN);
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn failed_exports_leave_nothing_behind() {
        let dir = test_dir("pdf-failure");
        let path = dir.join("a.pdf");
        write_pdf(&path, &[RED], 0);
        let pages = [page(&path, 0, 0), page(&path, 7, 0)];
        assert!(save_to(&dir, &pages, "broken", &Output::Pages).is_err());
        assert!(!dir.join("broken").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn pictures_become_pages_that_fit_in_a4() {
        let dir = test_dir("pdf-images");
        let (opaque, transparent) = (dir.join("opaque.png"), dir.join("transparent.png"));
        RgbImage::from_pixel(400, 200, Rgb(BLUE))
            .save(&opaque)
            .unwrap();
        image::RgbaImage::from_pixel(100, 200, image::Rgba([255, 0, 0, 0]))
            .save(&transparent)
            .unwrap();
        let picture = |path: &Path| PageSource {
            path: path.into(),
            page: None,
            rotation: 0,
        };
        let pages = [picture(&opaque), picture(&transparent)];
        let saved = save_to(&dir, &pages, "pictures", &Output::Single).unwrap();
        let pages = describe(Path::new(&saved.path));
        assert_eq!(pages[0].0, (842, 421));
        assert!(pages[0].1[2] > 250 && pages[0].1[0] < 5, "{:?}", pages[0].1);
        // Invisible pixels show the paper.
        assert_eq!(pages[1], ((421, 842), [255, 255, 255]));
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn protected_and_damaged_files_are_refused() {
        let dir = test_dir("pdf-protected");
        for (user, error) in [("secret", PROTECTED), ("", "pdfRestricted")] {
            let path = dir.join(format!("{error}.pdf"));
            write_pdf(&path, &[RED], 0);
            let mut document = Document::load(&path).unwrap();
            document.trailer.set(
                "ID",
                vec![
                    Object::string_literal("0123456789abcdef"),
                    Object::string_literal("0123456789abcdef"),
                ],
            );
            let state = EncryptionState::try_from(EncryptionVersion::V2 {
                document: &document,
                owner_password: "owner",
                user_password: user,
                key_length: 128,
                permissions: Permissions::empty(),
            })
            .unwrap();
            document.encrypt(&state).unwrap();
            document.save(&path).unwrap();
            assert_eq!(open_for_editing(&path, None).unwrap_err(), error);
            let wrong = open_for_editing(&path, Some("wrong")).unwrap_err();
            assert_eq!(wrong == "pdfPasswordWrong", error == PROTECTED);
            if error == PROTECTED {
                for password in ["secret", "owner"] {
                    let cache = PdfCache::default();
                    assert_eq!(count_pages(&cache, &path, Some(password.into())), Ok(1));
                    let image = render_page(&cache.open(&path).unwrap(), 0, |_, _| 1.0).unwrap();
                    assert_eq!(image.to_rgb8().get_pixel(100, 50).0, RED);
                }
            }
        }
        let damaged = dir.join("damaged.pdf");
        fs::write(&damaged, b"%PDF-1.7 nothing here").unwrap();
        assert!(open_for_editing(&damaged, None).is_err());
        assert!(open_for_rendering(&damaged, None).is_err());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn a_password_can_be_set_and_removed() {
        let dir = test_dir("pdf-password");
        let plain = dir.join("plain.pdf");
        write_pdf(&plain, &[RED, GREEN], 0);
        for password in ["secret", "però 密码", &"x".repeat(127)] {
            let cache = PdfCache::default();
            let protected = SaveRequest {
                password: Some(password.into()),
                ..request(&[page(&plain, 1, 90)], "protected", &Output::Single)
            };
            let protected = save(&cache, &protected, &dir, |_| ()).unwrap();
            let protected = Path::new(&protected.path);
            assert_eq!(count_pages(&cache, protected, None).unwrap_err(), PROTECTED);
            let wrong = count_pages(&cache, protected, Some("Secret".into()));
            assert_eq!(wrong.unwrap_err(), "pdfPasswordWrong");
            // Once unlocked, it can be previewed and used like any other file.
            assert_eq!(count_pages(&cache, protected, Some(password.into())), Ok(1));
            let preview = cache.open(protected).unwrap();
            let preview = render_page(&preview, 0, |_, _| 1.0).unwrap().to_rgb8();
            assert_eq!(preview.get_pixel(50, 100).0, GREEN);

            let pages = [page(protected, 0, 0), page(&plain, 0, 0)];
            let unlocked = request(&pages, "unlocked", &Output::Single);
            let unlocked = save(&cache, &unlocked, &dir, |_| ()).unwrap();
            assert_eq!(
                describe(Path::new(&unlocked.path)),
                [((100, 200), GREEN), ((200, 100), RED)]
            );
        }

        let emoji = SaveRequest {
            password: Some("🔑".into()),
            ..request(&[page(&plain, 0, 0)], "emoji", &Output::Pages)
        };
        let error = save(&PdfCache::default(), &emoji, &dir, |_| ()).err();
        assert_eq!(error.as_deref(), Some("passwordUnsupported"));
        assert!(!dir.join("emoji").exists());
        fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_are_safe_for_the_file_system() {
        assert_eq!(clean_name("Contratto 2026"), "Contratto 2026");
        assert_eq!(clean_name("../a/b:c.PDF"), "abc");
        assert_eq!(clean_name("perché.pdf"), "perché");
        assert_eq!(clean_name("é"), "é");
        assert_eq!(clean_name(" .. "), "Document");
    }
}
