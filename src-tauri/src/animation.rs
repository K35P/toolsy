//! Animated pictures, converted one frame at a time so that long ones do not fill the memory.

use crate::commands::convert_to_srgb;
use gif::DisposalMethod;
use image::{
    codecs::{gif::GifDecoder, png::PngDecoder, webp::WebPDecoder},
    metadata::LoopCount,
    AnimationDecoder, DynamicImage, Frame, Frames, ImageDecoder, ImageFormat, RgbaImage,
};
use libwebp_sys as webp;
use moxcms::ColorProfile;
use std::{
    ffi::{c_int, CStr},
    fs::File,
    io::BufReader,
    path::{Path, PathBuf},
};

/// Browsers show at this speed the frames that ask for no delay at all.
const DEFAULT_DELAY: u32 = 100;
const MIN_DELAY: u32 = 20;
/// Below it a pixel is transparent in GIF files, which have no intermediate values.
const OPAQUE: u8 = 128;

pub struct Animation {
    path: PathBuf,
    format: ImageFormat,
    count: usize,
    has_transparency: bool,
    /// None when it never ends.
    loops: Option<u32>,
    profile: Option<ColorProfile>,
    width: u32,
    height: u32,
}

struct Picture {
    image: RgbaImage,
    /// From the beginning, in milliseconds.
    start: u32,
    end: u32,
}

fn unreadable(error: impl ToString) -> String {
    format!("imageUnreadable: {}", error.to_string())
}

type Source = BufReader<File>;
/// Frames, repetitions, color profile, width and height.
type Parts = (Frames<'static>, LoopCount, Option<Vec<u8>>, (u32, u32));

fn decoder_parts(path: &Path, format: ImageFormat) -> Result<Option<Parts>, String> {
    fn parts<D: ImageDecoder + AnimationDecoder<'static>>(mut decoder: D) -> Parts {
        let profile = decoder.icc_profile().ok().flatten();
        let size = decoder.dimensions();
        let loops = decoder.loop_count();
        (decoder.into_frames(), loops, profile, size)
    }

    let source: Source =
        BufReader::new(File::open(path).map_err(|e| format!("fileUnreadable: {e}"))?);
    Ok(match format {
        ImageFormat::Gif => Some(parts(GifDecoder::new(source).map_err(unreadable)?)),
        ImageFormat::WebP => {
            let mut decoder = WebPDecoder::new(source).map_err(unreadable)?;
            if !decoder.has_animation() {
                return Ok(None);
            }
            // Without it, the frames that should be cleared stay under the next ones.
            decoder
                .set_background_color(image::Rgba([0; 4]))
                .map_err(unreadable)?;
            Some(parts(decoder))
        }
        ImageFormat::Png => {
            let mut decoder = PngDecoder::new(source).map_err(unreadable)?;
            if !decoder.is_apng().map_err(unreadable)? {
                return Ok(None);
            }
            let profile = decoder.icc_profile().ok().flatten();
            let size = decoder.dimensions();
            let decoder = decoder.apng().map_err(unreadable)?;
            let loops = decoder.loop_count();
            Some((decoder.into_frames(), loops, profile, size))
        }
        _ => None,
    })
}

impl Animation {
    /// None when the picture is still.
    pub fn open(path: &Path) -> Result<Option<Self>, String> {
        let format = image::ImageReader::open(path)
            .and_then(image::ImageReader::with_guessed_format)
            .map_err(|e| format!("fileUnreadable: {e}"))?
            .format();
        let Some(format) = format else {
            return Ok(None);
        };
        let Some((frames, loops, profile, (width, height))) = decoder_parts(path, format)? else {
            return Ok(None);
        };
        let mut count = 0;
        let mut has_transparency = false;
        for frame in frames {
            // A file cut short is still shown by its first picture, like any other image.
            let Ok(frame) = frame else { break };
            count += 1;
            has_transparency = has_transparency || frame.buffer().pixels().any(|p| p.0[3] < OPAQUE);
        }
        Ok((count > 1).then(|| Self {
            path: path.into(),
            format,
            count,
            has_transparency,
            loops: match loops {
                LoopCount::Infinite => None,
                LoopCount::Finite(count) => Some(count.get()),
            },
            profile: profile.and_then(|profile| ColorProfile::new_from_slice(&profile).ok()),
            width,
            height,
        }))
    }

    fn pictures(&self) -> Result<impl Iterator<Item = Result<Picture, String>> + '_, String> {
        let (frames, ..) = decoder_parts(&self.path, self.format)?.ok_or("imageUnreadable")?;
        let mut start = 0u32;
        Ok(frames.take(self.count).map(move |frame| {
            let frame = frame.map_err(unreadable)?;
            let end = start.saturating_add(delay(&frame));
            let mut image = frame.into_buffer();
            if let Some(profile) = &self.profile {
                image = convert_to_srgb(DynamicImage::ImageRgba8(image), profile).into_rgba8();
            }
            let picture = Picture { image, start, end };
            start = end;
            Ok(picture)
        }))
    }

    pub fn to_gif(&self) -> Result<Vec<u8>, String> {
        let mut encoder = new_gif(self.width, self.height)?;
        encoder
            .set_repeat(match self.loops {
                None => gif::Repeat::Infinite,
                Some(loops) => gif::Repeat::Finite(loops.min(u16::MAX.into()) as u16),
            })
            .map_err(encoding_failed)?;
        let mut previous: Option<RgbaImage> = None;
        for picture in self.pictures()? {
            let Picture { image, start, end } = picture?;
            // Without transparency only what changes is saved, over the picture before.
            let mut frame = match previous.as_ref().filter(|_| !self.has_transparency) {
                Some(previous) => changed_part(previous, &image)?,
                None => gif_frame(&image)?,
            };
            frame.dispose = if self.has_transparency {
                DisposalMethod::Background
            } else {
                DisposalMethod::Keep
            };
            // In hundredths of a second: rounding the times and not the delays keeps the total.
            let hundredths = |time: u32| time.saturating_add(5) / 10;
            let delay = hundredths(end) - hundredths(start);
            frame.delay = delay.min(u16::MAX.into()) as u16;
            encoder.write_frame(&frame).map_err(encoding_failed)?;
            previous = Some(image);
        }
        encoder.into_inner().map_err(encoding_failed)
    }

    pub fn to_webp(&self, quality: u8) -> Result<Vec<u8>, String> {
        let mut encoder = WebpEncoder::new(self, quality)?;
        let mut end = 0;
        for picture in self.pictures()? {
            let picture = picture?;
            encoder.add(&picture)?;
            end = picture.end;
        }
        encoder.finish(end)
    }
}

fn delay(frame: &Frame) -> u32 {
    let (numerator, denominator) = frame.delay().numer_denom_ms();
    match numerator.checked_div(denominator).unwrap_or(0) {
        0..=10 => DEFAULT_DELAY,
        delay => delay.max(MIN_DELAY),
    }
}

fn encoding_failed(error: impl ToString) -> String {
    format!("encodingFailed: {}", error.to_string())
}

fn new_gif(width: u32, height: u32) -> Result<gif::Encoder<Vec<u8>>, String> {
    let side = |length| u16::try_from(length).map_err(|_| "sizeUnsupported".to_string());
    gif::Encoder::new(Vec::new(), side(width)?, side(height)?, &[]).map_err(encoding_failed)
}

/// GIF with a single picture.
pub fn encode_gif(image: &DynamicImage) -> Result<Vec<u8>, String> {
    let image = image.to_rgba8();
    let mut encoder = new_gif(image.width(), image.height())?;
    encoder
        .write_frame(&gif_frame(&image)?)
        .map_err(encoding_failed)?;
    encoder.into_inner().map_err(encoding_failed)
}

/// The smallest rectangle that holds the pixels that differ. Inside it, the others are transparent.
fn changed_part(previous: &RgbaImage, image: &RgbaImage) -> Result<gif::Frame<'static>, String> {
    let (mut left, mut top, mut right, mut bottom) = (u32::MAX, u32::MAX, 0, 0);
    for ((x, y, pixel), before) in image.enumerate_pixels().zip(previous.pixels()) {
        if pixel != before {
            left = left.min(x);
            top = top.min(y);
            right = right.max(x);
            bottom = bottom.max(y);
        }
    }
    if left > right {
        // Nothing moved, but the time passes: one invisible pixel.
        return gif_frame(&RgbaImage::new(1, 1));
    }
    let part = RgbaImage::from_fn(right - left + 1, bottom - top + 1, |x, y| {
        let (x, y) = (x + left, y + top);
        let pixel = image.get_pixel(x, y);
        if pixel == previous.get_pixel(x, y) {
            image::Rgba([0; 4])
        } else {
            *pixel
        }
    });
    let mut frame = gif_frame(&part)?;
    frame.left = left as u16;
    frame.top = top as u16;
    Ok(frame)
}

/// Up to 256 colors, chosen for this picture. When there are more, dithering hides the loss.
fn gif_frame(image: &RgbaImage) -> Result<gif::Frame<'static>, String> {
    use quantette::{
        deps::palette::Srgb, dither::FloydSteinberg, ImageRef, PaletteSize, Pipeline,
        QuantizeMethod,
    };
    use std::collections::HashMap;

    let (width, height) = image.dimensions();
    let is_transparent = |pixel: &image::Rgba<u8>| pixel.0[3] < OPAQUE;
    let has_transparency = image.pixels().any(is_transparent);
    let max_colors = if has_transparency { 255 } else { 256 };

    let mut found = HashMap::new();
    let mut palette = Vec::new();
    let mut indices = Vec::with_capacity(image.pixels().len());
    let mut fits = true;
    for pixel in image.pixels() {
        if is_transparent(pixel) {
            indices.push(0);
            continue;
        }
        let color = [pixel.0[0], pixel.0[1], pixel.0[2]];
        let index = *found.entry(color).or_insert(palette.len() / 3);
        if index == max_colors {
            fits = false;
            break;
        }
        if index * 3 == palette.len() {
            palette.extend(color);
        }
        indices.push(index as u8);
    }

    if !fits {
        // Transparent pixels repeat a color that is there, not to use up the palette.
        let mut last = Srgb::new(palette[0], palette[1], palette[2]);
        let colors = image
            .pixels()
            .map(|pixel| {
                if !is_transparent(pixel) {
                    last = Srgb::new(pixel.0[0], pixel.0[1], pixel.0[2]);
                }
                last
            })
            .collect::<Vec<Srgb<u8>>>();
        let (chosen, mapped) = Pipeline::new()
            .palette_size(PaletteSize::try_from(max_colors as u16).map_err(encoding_failed)?)
            .quantize_method(QuantizeMethod::kmeans())
            .ditherer(FloydSteinberg::new())
            .parallel(true)
            .input_image(ImageRef::new(width, height, &colors).map_err(encoding_failed)?)
            .output_srgb8_indexed_image()
            .into_parts();
        palette = chosen
            .iter()
            .flat_map(|color| [color.red, color.green, color.blue])
            .collect();
        indices = mapped;
    }
    let transparent = has_transparency.then_some((palette.len() / 3) as u8);
    if let Some(transparent) = transparent {
        palette.extend([0; 3]);
        for (index, pixel) in indices.iter_mut().zip(image.pixels()) {
            if is_transparent(pixel) {
                *index = transparent;
            }
        }
    }
    Ok(gif::Frame::from_palette_pixels(
        u16::try_from(width).map_err(|_| "sizeUnsupported")?,
        u16::try_from(height).map_err(|_| "sizeUnsupported")?,
        indices,
        palette,
        transparent,
    ))
}

/// The encoder of libwebp, which the `webp` crate only offers for frames that are all in memory.
struct WebpEncoder {
    encoder: *mut webp::WebPAnimEncoder,
    config: webp::WebPConfig,
}

impl WebpEncoder {
    fn new(animation: &Animation, quality: u8) -> Result<Self, String> {
        let side = |length: u32| {
            if length > webp::WEBP_MAX_DIMENSION {
                return Err("sizeUnsupported".to_string());
            }
            Ok(length as c_int)
        };
        let (width, height) = (side(animation.width)?, side(animation.height)?);
        let mut config = webp::WebPConfig::new_with_preset(
            webp::WebPPreset::WEBP_PRESET_DEFAULT,
            f32::from(quality),
        )
        .map_err(|()| "encodingFailed")?;
        config.thread_level = 1;
        let version = webp::WebPGetMuxABIVersion();
        let mut options = std::mem::MaybeUninit::uninit();
        // SAFETY: the options are read only after libwebp has filled them in.
        let encoder = unsafe {
            if webp::WebPAnimEncoderOptionsInitInternal(options.as_mut_ptr(), version) == 0 {
                return Err("encodingFailed".into());
            }
            let mut options: webp::WebPAnimEncoderOptions = options.assume_init();
            options.anim_params.loop_count =
                animation.loops.unwrap_or(0).min(u16::MAX.into()) as c_int;
            // Flat drawings, common in GIF files, are smaller and sharper without loss.
            options.allow_mixed = 1;
            webp::WebPAnimEncoderNewInternal(width, height, &options, version)
        };
        if encoder.is_null() {
            return Err("encodingFailed".into());
        }
        Ok(Self { encoder, config })
    }

    fn add(&mut self, Picture { image, start, .. }: &Picture) -> Result<(), String> {
        let mut picture = webp::WebPPicture::new().map_err(|()| "encodingFailed")?;
        picture.use_argb = 1;
        picture.width = image.width() as c_int;
        picture.height = image.height() as c_int;
        // SAFETY: the buffer holds `height` rows of `width * 4` bytes and is copied by the
        // import; the picture is freed once, whatever the outcome.
        let is_added = unsafe {
            let is_added = webp::WebPPictureImportRGBA(
                &mut picture,
                image.as_ptr(),
                image.width() as c_int * 4,
            ) != 0
                && webp::WebPAnimEncoderAdd(
                    self.encoder,
                    &mut picture,
                    *start as c_int,
                    &self.config,
                ) != 0;
            webp::WebPPictureFree(&mut picture);
            is_added
        };
        if is_added {
            Ok(())
        } else {
            Err(self.error())
        }
    }

    /// `end` gives its duration to the last frame.
    fn finish(self, end: u32) -> Result<Vec<u8>, String> {
        let mut data = webp::WebPData::default();
        // SAFETY: on success `data` points to `size` bytes, copied before they are freed.
        unsafe {
            if webp::WebPAnimEncoderAdd(
                self.encoder,
                std::ptr::null_mut(),
                end as c_int,
                std::ptr::null(),
            ) == 0
                || webp::WebPAnimEncoderAssemble(self.encoder, &mut data) == 0
                || data.bytes.is_null()
            {
                webp::WebPDataClear(&mut data);
                return Err(self.error());
            }
            let bytes = std::slice::from_raw_parts(data.bytes, data.size).to_vec();
            webp::WebPDataClear(&mut data);
            Ok(bytes)
        }
    }

    fn error(&self) -> String {
        // SAFETY: the message belongs to the encoder, still alive, and ends with a zero.
        unsafe {
            let message = webp::WebPAnimEncoderGetError(self.encoder);
            if message.is_null() {
                return "encodingFailed".into();
            }
            encoding_failed(CStr::from_ptr(message).to_string_lossy())
        }
    }
}

impl Drop for WebpEncoder {
    fn drop(&mut self) {
        // SAFETY: created by libwebp and never freed elsewhere.
        unsafe { webp::WebPAnimEncoderDelete(self.encoder) }
    }
}
