<div align="center">

<img src=".github/assets/icon.png" width="112" alt="Toolsy icon" />

# Toolsy

**Convert, compress and edit your images and PDFs. Everything stays on your computer.**

[![Download](https://img.shields.io/github/v/release/K35P/toolsy?include_prereleases&label=download&color=12b886)](https://github.com/K35P/toolsy/releases/tag/continuous)
[![License: MIT](https://img.shields.io/badge/License-MIT-0c0d10.svg)](LICENSE)
[![Tauri](https://img.shields.io/badge/Tauri-2.x-24C8DB?logo=tauri&logoColor=white)](https://tauri.app/)

[Download](#download) · [Features](#features) · [Build from source](#getting-started) · [Changelog](CHANGELOG.md)

<img src=".github/assets/convert.webp" width="100%" alt="Toolsy after converting five images to WebP, half in the light theme and half in the dark one" />

</div>

Convert, compress, resize and edit images, clean their metadata, and put PDF pages in order. Toolsy is a free, open source desktop app for macOS, Windows and Linux: no uploads, no account, and it works offline.

| Compress down to the size you need | Merge, reorder and split PDF pages |
|:---:|:---:|
| <img src=".github/assets/compress.webp" alt="Toolsy after compressing five images and a PDF under 500 KB each" /> | <img src=".github/assets/pdf.webp" alt="PDF tool with the pages of a document and two pictures" /> |
| **Crop, rotate and sign your images** | **See what a photo reveals, and remove it** |
| <img src=".github/assets/edit.webp" alt="Image editor with a 16:9 crop and a text watermark" /> | <img src=".github/assets/metadata.webp" alt="Metadata of an iPhone photo, with its location, camera, date and author" /> |
| **Drop images anywhere in the window** | **Browse what you created** |
| <img src=".github/assets/start.webp" alt="Toolsy start screen with the drop area, format options and recent files" /> | <img src=".github/assets/my-files.webp" alt="My Files gallery with image thumbnails" /> |

<sub>Light or dark, in English, Italian, Spanish, French and German.</sub>

## Download

| | Installer |
|---|-----------|
| **macOS** (Apple Silicon) | [`.dmg`](https://github.com/K35P/toolsy/releases/download/continuous/Toolsy-macOS-arm64.dmg) |
| **Windows** | [Setup `.exe`](https://github.com/K35P/toolsy/releases/download/continuous/Toolsy-Windows-x64-setup.exe) · [`.msi`](https://github.com/K35P/toolsy/releases/download/continuous/Toolsy-Windows-x64.msi) |
| **Linux** | [`.AppImage`](https://github.com/K35P/toolsy/releases/download/continuous/Toolsy-Linux-x64.AppImage) · [`.deb`](https://github.com/K35P/toolsy/releases/download/continuous/Toolsy-Linux-x64.deb) · [`.rpm`](https://github.com/K35P/toolsy/releases/download/continuous/Toolsy-Linux-x64.rpm) |

Toolsy tells you when a new version is out, and installs it only if you agree. Version 1.0.0 cannot do it yet: download the new one by hand once.

More assets: **[continuous release](https://github.com/K35P/toolsy/releases/tag/continuous)**

### macOS install

Builds use **ad-hoc signing** (not Apple Developer ID / notarized). After downloading the `.dmg`:

1. Open the disk image and drag **Toolsy** onto **Applications**.
2. First launch: right-click **Toolsy** → **Open** → confirm. Or allow it under **System Settings → Privacy & Security**.

If macOS still blocks it:

```bash
xattr -cr /Applications/Toolsy.app
```

---

## Features

- **Five languages** (English, Italian, Spanish, French, German), and a **light and a dark theme**. Both follow your system, or your choice in Settings
- **Batch conversion** from over 20 image formats to 12, by drag and drop or from the file dialog
- **Animations** stay animated between GIF, WebP and animated PNG files (saved as GIF or WebP)
- **Icons**: `.ico` files with every usual size, sharp even from a small SVG
- **Background of your choice**, white or black, when a transparent image becomes a JPEG, BMP or PPM
- **iPhone photos** (HEIC) in every tool, on macOS, Windows and Linux. HEIC can only be read: tools that keep the format save a JPEG
- **Compression** in the same format, by quality or down to a maximum size (lossless PNG included). In PDFs only the pictures are compressed: text, links, bookmarks and forms stay as they are
- **Resizing** by pixels, percentage or ready-made social media sizes
- **Editing**: crop, rotate, mirror, and add a text or logo watermark to one or many images
- **Redaction**: cover faces, plates, names or codes with a black box, pixels or a blur, before you share an image
- **Metadata**: see what a photo reveals (location, date, camera) and remove it with no quality loss, HEIC included
- **PDF pages**: merge PDFs and images, reorder, rotate, extract, split, or export pages as images. Open protected files with their password, and set or remove one
- **Size change at a glance** for every image, and one click to try another format or quality
- **Quality control** for JPEG, WebP, AVIF and TIFF (TIFF with transparency and the other formats are lossless, GIF has up to 256 colors)
- **SVG input**, rasterized locally (up to 100 megapixels)
- **My Files**, a gallery to search, open and delete what you created
- **Your own output folder** (default: `Desktop/Toolsy Conversions`)
- **Remembers your choices**: last format and quality, output folder, sidebar state
- **Keyboard shortcuts**: <kbd>⌘</kbd>/<kbd>Ctrl</kbd> + <kbd>O</kbd> to add images, <kbd>⌘</kbd>/<kbd>Ctrl</kbd> + <kbd>Enter</kbd> to convert

### Supported formats

| Direction | Formats |
|-----------|---------|
| **Input, every tool** | JPEG, PNG, WebP, AVIF, TIFF, HEIC |
| **Input, Convert and PDF** | GIF, BMP, ICO, SVG (static), JPEG XL, JPEG 2000, PSD and PSB (the merged image), TGA, QOI, DDS (DXT1, DXT3, DXT5), HDR, OpenEXR, PPM, PGM, PBM, PAM |
| **Input, Compress and PDF** | PDF |
| **Output** | JPEG, PNG, WebP, AVIF, GIF, TIFF, JPEG XL (lossless), ICO, BMP, TGA, QOI, PPM, PDF |

---

## Tech stack

| Layer | Choice |
|-------|--------|
| Desktop shell | [Tauri 2](https://tauri.app/) |
| Native backend | Rust (image encode/decode, FS, settings) |
| UI | React 18, TypeScript, Vite, Tailwind CSS |
| Package manager | pnpm |

App identifier: `com.k35p.toolsy`

---

## Project status

Toolsy is in active development, and every change to `main` is published as a new version. Known limits:

- Installers are not signed with an Apple or Microsoft certificate yet, so macOS and Windows may warn you on first launch.
- There is no installer for Intel Macs.
- Windows and Linux get less manual testing than macOS: [reports are welcome](https://github.com/K35P/toolsy/issues).

See [CHANGELOG.md](CHANGELOG.md) for recent changes.

---

## Prerequisites

- **Node.js** ≥ 20.19  
- **pnpm** 11.25.0 (see `packageManager` in `package.json`)  
- **Rust** stable (1.90+ recommended for current Tauri desktop plugins)  
- Platform toolchains:
  - **macOS:** Xcode Command Line Tools  
  - **Windows:** [WebView2](https://developer.microsoft.com/microsoft-edge/webview2/) + MSVC build tools  
  - **Linux:** WebKitGTK and other [Tauri Linux dependencies](https://v2.tauri.app/start/prerequisites/)

### AVIF / dav1d

AVIF decoding uses **dav1d**:

- **macOS / Linux:** `pkg-config`, Python, Meson, and Ninja (dav1d is built statically). NASM is needed for x86_64 Linux and Intel Mac builds.  
- **Windows:** dav1d and pkgconf via vcpkg: `vcpkg install dav1d:x64-windows pkgconf:x64-windows`. Under vcpkg's `installed\x64-windows` folder, set `PKG_CONFIG` to `tools\pkgconf\pkgconf.exe` and `PKG_CONFIG_PATH` to `lib\pkgconfig`, and add `bin` to `PATH`. To build installers, copy `dav1d.dll` to `src-tauri/vendor/` and run `pnpm tauri build --config src-tauri/tauri.windows-bundle.conf.json`, so the DLL ships with the app.

---

## Getting started

```sh
git clone https://github.com/K35P/toolsy.git
cd toolsy
pnpm install --frozen-lockfile
pnpm tauri:dev
```

Useful scripts:

| Command | Description |
|---------|-------------|
| `pnpm tauri:dev` | Dev app with hot reload (Tauri + Vite) |
| `pnpm tauri:build` | Production native bundle for the current OS |
| `pnpm build` | Frontend build + Tauri production bundle |
| `pnpm build:web` | Frontend-only production build |
| `pnpm test` | Rust unit tests (`cargo test` in `src-tauri`) |

Build artifacts land under `src-tauri/target/release/bundle`.

---

## Settings location

| OS | Path |
|----|------|
| macOS | `~/Library/Application Support/com.k35p.toolsy/settings.json` |
| Windows | `%APPDATA%\com.k35p.toolsy\settings.json` |
| Linux | `~/.local/share/com.k35p.toolsy/settings.json` |

---

## Contributing

Contributions are welcome. Please read **[CONTRIBUTING.md](CONTRIBUTING.md)** for bug reports, PR workflow, and coding conventions.

---

## Security & privacy

- Conversions and file listing run **locally** through Tauri commands with path checks scoped to the conversions folder.  
- The only connection is to **GitHub**, to look for a new version when the app starts and once a day. No files or personal data are sent, and the check can be turned off in Settings.  
- Updates are installed only if they are signed with the key of the project.  
- The app can open only one web page: this repository.  
- Found a vulnerability? Report it privately, as explained in [SECURITY.md](SECURITY.md).

---

## License

Released under the [MIT License](LICENSE).

---

## Links

- Repository: [github.com/K35P/toolsy](https://github.com/K35P/toolsy)  
- Changelog: [CHANGELOG.md](CHANGELOG.md)  
- Contributing: [CONTRIBUTING.md](CONTRIBUTING.md)  
- Code of conduct: [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md)  
- Security: [SECURITY.md](SECURITY.md)
