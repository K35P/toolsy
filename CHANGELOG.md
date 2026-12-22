# Changelog

All notable changes to Toolsy are documented in this file.

The format is based on [Keep a Changelog](https://keepachangelog.com/).

There is no stable release yet. The [continuous build](https://github.com/K35P/toolsy/releases/tag/continuous) already includes everything listed under "Unreleased".

## [Unreleased]

### Added

- **Convert** several images at once to JPEG, PNG, WebP, AVIF, GIF, TIFF, JPEG XL, ICO, BMP, TGA, QOI or PPM, from the file dialog or by dropping them anywhere in the window. Each result shows how much its size changed, and can be converted again with other options.
- **More formats to convert from**: GIF, BMP, ICO, JPEG XL, JPEG 2000, Photoshop (PSD and PSB), TGA, QOI, DDS, HDR, OpenEXR and PPM. They can be put in a PDF too.
- **Animations** are kept when a GIF, WebP or animated PNG file is converted to GIF or WebP.
- JPEG files saved by browsers as `.jfif` can be opened in every tool.
- **Compress**: makes images lighter in the same format, by quality or down to a maximum size. PNG files can also be compressed without any loss.
- **Compress PDF files**, by quality or down to a maximum size, in the same tool as the images. Only the pictures inside are compressed: text, links, bookmarks and forms stay, and protected files keep their password. Digitally signed files are refused, because any change would invalidate the signature.
- **Resize**: by pixels, percentage or ready-made sizes for social media, keeping the proportions or cutting the excess.
- **Edit**: crops, rotates and mirrors images, and signs them with a text or logo watermark. The preview shows the final result.
- **Redact** in the editor: covers faces, plates, names or codes with a black box, large pixels or a blur. The original pixels are replaced, so they cannot be recovered by removing a layer.
- **Metadata**: shows what photos reveal (location, date, camera, author) and removes all of it, or the location only, without compressing the image again. Works on HEIC photos too.
- **PDF**: merges PDF files and images, and reorders, rotates, extracts or splits their pages, also into JPEG or PNG images.
- **PDF passwords**: PDF files protected by a password can be opened by typing it, and saved without it. New PDF files can get a password, with AES-256 encryption.
- **My Files**: a gallery with thumbnails of the files you created.
- **HEIC photos**, the format of the iPhone, can be opened in every tool. They are saved as JPEG (PNG when transparent) by the tools that keep the format.
- AVIF and SVG images can be opened too. SVG images are limited to 100 megapixels.
- **Five languages**: English, Italian, Spanish, French and German. The app follows the language of the system, or the one chosen in Settings.
- **Dark theme**, which follows the system too, or the choice made in Settings.
- **Automatic updates**: Toolsy looks for a new version when it starts and once a day, and installs it only after asking. The check can be turned off in Settings.
- Keyboard shortcuts: Cmd/Ctrl+O to add files, Cmd/Ctrl+Enter to convert.
- Installers for macOS (Apple Silicon), Windows and Linux, built from every change to `main` with their own version number.

### Changed

- The app now runs on Tauri 2 and Rust instead of Electron. Settings of the old version are imported on first launch.
- New interface with a collapsible sidebar, new logo and new app icon.
- Transparent images converted to JPEG get a white background instead of a black one. The color can be chosen.
- The last format and quality are remembered.
- JPEG files are smaller at the same quality, thanks to the mozjpeg encoder.
- Compress and Resize remove the metadata, location included, even when a file is already small enough or of the right size.
- The app no longer loads fonts from the internet.

### Fixed

- Black and white photos and 16 bit images can be converted to WebP.
- Photos rotated through EXIF data (most phone photos) are no longer saved sideways.
- Images with an embedded RGB color profile (e.g. Display P3) are converted to sRGB.
- Semi-transparent SVG areas keep their color; transparent TIFF output keeps its alpha channel.
- Deleting a file in My Files now waits for the confirmation dialog.
- Errors while saving the output folder or managing files are now shown.
- A damaged `settings.json` falls back to defaults instead of blocking the app.
- Launching Toolsy again restores a minimized or hidden window.
- Windows installers include `dav1d.dll`, which the app needs to start.
