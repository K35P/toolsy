//! EXIF data is a small TIFF file. Tags are removed in place: every offset stays valid, so what
//! is kept (including the pixels of actual TIFF files) is not touched.

use std::{collections::HashSet, ops::Range};

const EXIF_IFD: u16 = 0x8769;
pub const GPS_IFD: u16 = 0x8825;
const INTEROP_IFD: u16 = 0xA005;
const SUB_IFDS: u16 = 0x014A;
pub const ORIENTATION: u16 = 0x0112;

/// Tags needed to show the image: everything else describes who, where, when or how.
pub fn is_structural(tag: u16) -> bool {
    matches!(tag,
        // Size, compression, layout and orientation of the pixels.
        254..=259 | 262 | 266 | 273 | 274 | 277..=284 | 292 | 293 | 296 | 297 | 301 | 317..=325
        | 330 | 332 | 334 | 336..=347 | 512..=532
        // JPEG tables of old scans, color profile, transparency for GDAL and layers for LERC/WebP.
        | 34675 | 42113 | 50674
    )
}

struct Tiff<'a> {
    data: &'a mut [u8],
    is_big_endian: bool,
    visited: HashSet<usize>,
}

impl Tiff<'_> {
    fn bytes<const N: usize>(&self, at: usize) -> Option<[u8; N]> {
        self.data.get(at..at.checked_add(N)?)?.try_into().ok()
    }

    fn u16(&self, at: usize) -> Option<u16> {
        let bytes = self.bytes(at)?;
        Some(if self.is_big_endian {
            u16::from_be_bytes(bytes)
        } else {
            u16::from_le_bytes(bytes)
        })
    }

    fn u32(&self, at: usize) -> Option<usize> {
        let bytes = self.bytes(at)?;
        Some(if self.is_big_endian {
            u32::from_be_bytes(bytes)
        } else {
            u32::from_le_bytes(bytes)
        } as usize)
    }

    fn erase(&mut self, range: Range<usize>) {
        if let Some(bytes) = self.data.get_mut(range) {
            bytes.fill(0);
        }
    }

    /// Where the value of a directory entry is.
    fn value(&self, entry: usize) -> Option<Range<usize>> {
        let size = match self.u16(entry + 2)? {
            1 | 2 | 6 | 7 => 1,
            3 | 8 => 2,
            4 | 9 | 11 | 13 => 4,
            5 | 10 | 12 => 8,
            _ => return None,
        };
        let length = self.u32(entry + 4)?.checked_mul(size)?;
        let start = if length <= 4 {
            entry + 8
        } else {
            self.u32(entry + 8)?
        };
        // Damaged files can declare huge values.
        let end = start
            .checked_add(length)
            .filter(|end| *end <= self.data.len())?;
        Some(start..end)
    }

    /// Directories an entry points to.
    fn children(&self, entry: usize) -> Vec<usize> {
        match (self.u16(entry), self.value(entry)) {
            (Some(EXIF_IFD | GPS_IFD | INTEROP_IFD | SUB_IFDS), Some(value)) => value
                .step_by(4)
                .filter_map(|at| self.u32(at))
                .filter(|at| *at != 0)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// Removes the matching entries of a directory and of those it points to. Returns where the
    /// position of the next directory is written.
    fn filter(&mut self, ifd: usize, remove: &dyn Fn(u16) -> bool) -> Option<usize> {
        // Damaged files can loop.
        if !self.visited.insert(ifd) {
            return None;
        }
        let count = usize::from(self.u16(ifd)?);
        let first = ifd + 2;
        let end = first + count * 12;
        let next: [u8; 4] = self.bytes(end)?;
        let mut kept = Vec::new();
        for entry in (first..end).step_by(12) {
            let tag = self.u16(entry)?;
            if remove(tag) {
                for child in self.children(entry) {
                    self.filter(child, &|_| true);
                }
                if let Some(value) = self.value(entry) {
                    self.erase(value);
                }
            } else {
                for child in self.children(entry) {
                    self.filter(child, remove);
                }
                kept.extend(self.bytes::<12>(entry)?);
            }
        }
        let kept_count = (kept.len() / 12) as u16;
        let kept_count = if self.is_big_endian {
            kept_count.to_be_bytes()
        } else {
            kept_count.to_le_bytes()
        };
        let kept_end = first + kept.len();
        self.erase(ifd..end + 4);
        self.data[ifd..first].copy_from_slice(&kept_count);
        self.data[first..kept_end].copy_from_slice(&kept);
        self.data[kept_end..kept_end + 4].copy_from_slice(&next);
        Some(kept_end)
    }
}

/// Removes the tags for which `remove` is true, from every page.
pub fn remove_tags(data: &mut [u8], remove: &dyn Fn(u16) -> bool) -> Result<(), String> {
    const DAMAGED: &str = "Metadati non leggibili";
    let is_big_endian = match data.get(..4) {
        Some(b"II*\0") => false,
        Some(b"MM\0*") => true,
        _ => return Err(DAMAGED.into()),
    };
    let mut tiff = Tiff {
        data,
        is_big_endian,
        visited: HashSet::new(),
    };
    let mut ifd = tiff.u32(4).ok_or(DAMAGED)?;
    while ifd != 0 {
        let next = tiff.filter(ifd, remove).ok_or(DAMAGED)?;
        ifd = tiff.u32(next).ok_or(DAMAGED)?;
    }
    Ok(())
}

/// EXIF data with the orientation only, or nothing at all when it is not needed.
pub fn minimal(orientation: u16) -> Vec<u8> {
    let entries: u16 = if orientation > 1 { 1 } else { 0 };
    let mut data = b"II*\0\x08\0\0\0".to_vec();
    data.extend(entries.to_le_bytes());
    if entries == 1 {
        data.extend(ORIENTATION.to_le_bytes());
        data.extend(3u16.to_le_bytes());
        data.extend(1u32.to_le_bytes());
        data.extend(u32::from(orientation).to_le_bytes());
    }
    data.extend([0; 4]);
    data
}
