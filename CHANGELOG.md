# Changelog

All notable changes to Toolsy are documented in this file.

The format is inspired by [Keep a Changelog](https://keepachangelog.com/), and this project aims to follow [Semantic Versioning](https://semver.org/) once public releases stabilize.

## [Unreleased]

### Added

- Continuous GitHub Release (`continuous` pre-release) published automatically on every successful push to `main`.
- Tauri 2 desktop runtime with Rust commands for local conversions, file management, and settings.
- Native image pipeline for JPEG, PNG, WebP, AVIF, and TIFF output; SVG input rasterization with a 100 megapixel safety limit.
- AVIF input decoding via dav1d; dedicated handling for JPEG-compressed TIFF produced by the app.
- Native file and folder dialogs, converted-file listing, window controls, and settings persistence under `com.k35p.toolsy`.
- Optional one-shot import of legacy Electron-era settings on first launch (legacy file is kept).
- CI workflow matrix for macOS, Windows, and Ubuntu (packaging / tests).

### Changed

- Desktop API adapter is Tauri-only (`src/api/desktop.ts`).

### Added (updates)

- **Automatic updates**: Toolsy looks for a new version when it starts and once a day, and installs it only after asking. The check can be turned off in Settings.
- Every build published from `main` has its own version number, and download links no longer change.

### Added (tools)

- **PDF passwords**: PDF files protected by a password can be opened by typing it, and saved without it. New PDF files can get a password, with AES-256 encryption.
- **Compress**: makes images lighter in the same format, by quality or down to a maximum size. PNG files can also be compressed without any loss.
- **Resize**: by pixels, percentage or ready-made sizes for social media, keeping the proportions or cutting the excess.
- **Edit**: crops, rotates and mirrors images, and signs them with a text or logo watermark. The preview shows the final result.
- **Metadata**: shows what photos reveal (location, date, camera, author) and removes all of it, or the location only, without compressing the image again. Works on HEIC photos too.
- **PDF**: merges PDF files and images, and reorders, rotates, extracts or splits their pages, also into JPEG or PNG images.
- **HEIC photos**, the format of the iPhone, can be opened in every tool. They are saved as JPEG (PNG when transparent) by the tools that keep the format.
- Compress and Resize now also remove the metadata, location included, of files that are already small enough or of the right size.

### Changed (interface)

- The interface is now available in English, Italian, Spanish, French and German. It follows the language of the system, or the one chosen in Settings.
- New dark theme. It follows the system too, or the choice made in Settings.
- New logo and app icon.
- New interface with a collapsible sidebar.
- Convert several images at once, from the file dialog or by dropping them anywhere in the window.
- Each converted image shows how much its size changed, and can be converted again with other options.
- The last format and quality are remembered. Shortcuts: Cmd/Ctrl+O to add files, Cmd/Ctrl+Enter to convert.
- My Files is now a gallery with thumbnails.
- Errors while saving the output folder or managing files are now shown.
- The app no longer loads fonts from the internet.

### Fixed

- Photos rotated through EXIF data (most phone photos) are no longer saved sideways.
- JPEG output uses the mozjpeg encoder, which gives smaller files at the same quality.
- Deleting a file in My Files now waits for the confirmation dialog.
- Windows installers include `dav1d.dll`, which the app needs to start.
- Semi-transparent SVG areas keep their color; transparent TIFF output keeps its alpha channel; JPEG output flattens transparency onto black.
- Images with an embedded RGB color profile (e.g. Display P3) are converted to sRGB.
- A damaged `settings.json` falls back to defaults instead of blocking the app.
- Launching Toolsy again restores a minimized or hidden window.

### Removed

- Electron main/preload process, `electron-builder`, `sharp`-based conversion path, and related Vite plugins.
- Dead updater UI (`electron-updater`), demo scripts, and Electron Playwright e2e template.

### Known gaps

- Windows / Linux / Intel Mac smoke QA, distributable installers, and code signing / notarization are still outstanding.
