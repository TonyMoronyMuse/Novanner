use std::mem::size_of;

use thiserror::Error;
use windows::{
    Win32::{
        Foundation::{S_OK, SIZE},
        Graphics::Gdi::{
            BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC,
            GetDIBits, GetObjectW, HBITMAP, ReleaseDC,
        },
        UI::{
            Shell::{
                IShellItem, IShellItemImageFactory, SHCreateItemFromParsingName, SHDefExtractIconW,
                SIIGBF_ICONONLY, SIIGBF_THUMBNAILONLY,
            },
            WindowsAndMessaging::{DestroyIcon, GetIconInfo, HICON, ICONINFO},
        },
    },
    core::{HSTRING, Interface},
};

#[derive(Debug, Error)]
pub enum IconError {
    #[error("el shell no pudo generar el icono de `{name}`")]
    Shell {
        name: String,
        #[source]
        source: windows::core::Error,
    },
    #[error("no se pudieron leer los píxeles del icono de `{0}`")]
    Pixels(String),
}

/// Square BGRA icon with premultiplied alpha and top-to-bottom rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IconImage {
    pub width: u32,
    pub height: u32,
    pub bgra: Vec<u8>,
}

struct OwnedBitmap(HBITMAP);

impl Drop for OwnedBitmap {
    fn drop(&mut self) {
        // SAFETY: This HBITMAP is owned by us (returned by GetImage or
        // GetIconInfo) and is not used afterward.
        unsafe {
            let _ = DeleteObject(self.0.into());
        }
    }
}

struct OwnedIcon(HICON);

impl Drop for OwnedIcon {
    fn drop(&mut self) {
        // SAFETY: This HICON is owned by us (extracted from a file) and is not used afterward.
        unsafe {
            let _ = DestroyIcon(self.0);
        }
    }
}

pub fn load_icon(parsing_name: &str, size: u32) -> Result<IconImage, IconError> {
    // The Recycle Bin's generic item icon is always the full artwork
    // (see `recycle_bin_icon`); whoever asks for the bin gets the icon
    // of the state it is in right now.
    if parsing_name == crate::desktop_items::RECYCLE_BIN {
        let query = crate::desktop_items::recycle_bin_query();
        let variant = norbanner_core::recycle::Variant::from_items(query.items);
        return recycle_bin_icon(variant, size)
            .map(|(icon, _source)| icon)
            .ok_or_else(|| IconError::Pixels(parsing_name.to_owned()));
    }
    // A program's icon comes from its own resources, as on the taskbar. The
    // shell's image factory gives a blank page instead for some valid icons:
    // one whose small sizes are PNG images, as some Electron tools write.
    if crate::tracker::is_program(parsing_name)
        && let Some(icon) = program_icon(parsing_name, size)
    {
        return Ok(icon);
    }

    let shell_error = |source| IconError::Shell {
        name: parsing_name.to_owned(),
        source,
    };
    let side = size as i32;

    // SAFETY: The strings and structures passed to each call remain alive for its duration.
    let bitmap = unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(parsing_name), None).map_err(shell_error)?;
        OwnedBitmap(
            factory
                .GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)
                .map_err(shell_error)?,
        )
    };

    read_pixels(&bitmap).ok_or_else(|| IconError::Pixels(parsing_name.to_owned()))
}

/// The icon of a shell item (a file, a folder, a known folder) at `size`
/// pixels, as Explorer shows it.
#[must_use]
pub fn item_icon(item: &IShellItem, size: u32) -> Option<IconImage> {
    let side = size as i32;
    // SAFETY: The factory is the item's own; the bitmap is owned from here.
    let bitmap = unsafe {
        let factory: IShellItemImageFactory = item.cast().ok()?;
        OwnedBitmap(
            factory
                .GetImage(SIZE { cx: side, cy: side }, SIIGBF_ICONONLY)
                .ok()?,
        )
    };
    read_pixels(&bitmap)
}

/// The picture Explorer shows for a file (a video's frame), fitting
/// `side`×`side`; `None` when it has only an icon. Requires COM.
#[must_use]
pub fn file_thumbnail(path: &std::path::Path, side: u32) -> Option<IconImage> {
    let side = side as i32;
    // SAFETY: The path lives for the call; the bitmap is owned from here.
    let bitmap = unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(&HSTRING::from(path.as_os_str()), None).ok()?;
        OwnedBitmap(
            factory
                .GetImage(SIZE { cx: side, cy: side }, SIIGBF_THUMBNAILONLY)
                .ok()?,
        )
    };
    read_pixels(&bitmap)
}

/// The first icon in a program's resources at `size` pixels; `None` when the
/// program has none, and the shell gives Windows' generic program icon.
fn program_icon(path: &str, size: u32) -> Option<IconImage> {
    icon_at(path, 0, size)
}

/// The icon at an icon location (`file,index`, as the registry writes them)
/// at `size` pixels. A negative `index` is a resource id, as in `DefaultIcon`.
pub fn load_icon_at(path: &str, index: i32, size: u32) -> Result<IconImage, IconError> {
    icon_at(path, index, size).ok_or_else(|| IconError::Pixels(format!("{path},{index}")))
}

/// The Recycle Bin icon for one explicit state, and where it came from
/// (for the diagnostic log). Never the bin item's generic shell icon:
/// `IShellItemImageFactory` on `::{645FF040-…}` resolves through the
/// `DefaultIcon` default value, which is the FULL bin, so it returns
/// the full artwork whatever the state — the 0.3.0 icon stayed full
/// after emptying even with every cache layer invalidated, because the
/// freshly loaded pixels were already the wrong variant. Instead, in
/// order: the user's own `Empty`/`Full` `DefaultIcon` values (a theme's
/// custom artwork), the system ones, then the stock icons
/// `SIID_RECYCLER` (empty) / `SIID_RECYCLERFULL` (full).
#[must_use]
pub fn recycle_bin_icon(
    variant: norbanner_core::recycle::Variant,
    size: u32,
) -> Option<(IconImage, &'static str)> {
    let value = if variant.is_empty() { "Empty" } else { "Full" };
    // A theme writes the user's pair under Explorer\CLSID; the system
    // pair lives under CLSID itself. A value whose file is gone falls
    // through to the next source instead of painting nothing.
    for (root, key, source) in [
        (
            windows::Win32::System::Registry::HKEY_CURRENT_USER,
            r"Software\Microsoft\Windows\CurrentVersion\Explorer\CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon",
            "hkcu-defaulticon",
        ),
        (
            windows::Win32::System::Registry::HKEY_CLASSES_ROOT,
            r"CLSID\{645FF040-5081-101B-9F08-00AA002F954E}\DefaultIcon",
            "hkcr-defaulticon",
        ),
    ] {
        if let Some(location) = registry_string(root, key, value)
            && let Some((path, index)) = norbanner_core::recycle::parse_icon_location(&location)
            && let Ok(icon) = load_icon_at(&expand_env(&path), index, size)
        {
            return Some((icon, source));
        }
    }
    stock_recycle_icon(variant, size)
}

/// The stock empty/full bin icon: its location first (extracted at the
/// exact size asked for), then the `HICON` itself.
fn stock_recycle_icon(
    variant: norbanner_core::recycle::Variant,
    size: u32,
) -> Option<(IconImage, &'static str)> {
    use windows::Win32::UI::Shell::{
        SHGSI_ICON, SHGSI_ICONLOCATION, SHGSI_LARGEICON, SHGetStockIconInfo, SHSTOCKICONINFO,
        SIID_RECYCLER, SIID_RECYCLERFULL,
    };
    let id = if variant.is_empty() {
        SIID_RECYCLER
    } else {
        SIID_RECYCLERFULL
    };
    let mut info = SHSTOCKICONINFO {
        cbSize: size_of::<SHSTOCKICONINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: info is ours and sized as documented; the location form
    // writes only szPath/iIcon, no handle to free.
    if unsafe { SHGetStockIconInfo(id, SHGSI_ICONLOCATION, &raw mut info) }.is_ok() {
        let len = info.szPath.iter().position(|&c| c == 0).unwrap_or(0);
        let path = String::from_utf16_lossy(&info.szPath[..len]);
        if !path.is_empty()
            && let Ok(icon) = load_icon_at(&expand_env(&path), info.iIcon, size)
        {
            return Some((icon, "stock-location"));
        }
    }
    let mut info = SHSTOCKICONINFO {
        cbSize: size_of::<SHSTOCKICONINFO>() as u32,
        ..Default::default()
    };
    // SAFETY: as above; with SHGSI_ICON the returned hIcon is ours.
    unsafe { SHGetStockIconInfo(id, SHGSI_ICON | SHGSI_LARGEICON, &raw mut info) }.ok()?;
    if info.hIcon.is_invalid() {
        return None;
    }
    let icon = OwnedIcon(info.hIcon);
    icon_image(icon.0).map(|image| (image, "stock-icon"))
}

/// One registry string value, or `None`. Long paths included: the
/// buffer is sized by a first measuring call.
fn registry_string(
    root: windows::Win32::System::Registry::HKEY,
    key: &str,
    value: &str,
) -> Option<String> {
    use windows::{
        Win32::System::Registry::{RRF_RT_REG_EXPAND_SZ, RRF_RT_REG_SZ, RegGetValueW},
        core::HSTRING,
    };
    let key = HSTRING::from(key);
    let value = HSTRING::from(value);
    let mut size = 0u32;
    // SAFETY: First call only measures; second fills a buffer of that
    // size. Expandable strings are accepted too; expansion is ours.
    unsafe {
        RegGetValueW(
            root,
            &key,
            &value,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            None,
            Some(&mut size),
        )
        .ok()
        .ok()?;
        let mut buffer = vec![0u16; (size as usize).div_ceil(2)];
        RegGetValueW(
            root,
            &key,
            &value,
            RRF_RT_REG_SZ | RRF_RT_REG_EXPAND_SZ,
            None,
            Some(buffer.as_mut_ptr().cast()),
            Some(&mut size),
        )
        .ok()
        .ok()?;
        let len = buffer.iter().position(|&c| c == 0).unwrap_or(buffer.len());
        let text = String::from_utf16_lossy(&buffer[..len]);
        (!text.trim().is_empty()).then_some(text)
    }
}

/// `%SystemRoot%`-style variables in an icon path, expanded from this
/// process's environment; an unknown variable is left as written.
fn expand_env(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    let mut rest = path;
    while let Some(start) = rest.find('%') {
        out.push_str(&rest[..start]);
        let tail = &rest[start + 1..];
        match tail.find('%') {
            Some(end) if end > 0 => {
                let name = &tail[..end];
                match std::env::var(name) {
                    Ok(value) => out.push_str(&value),
                    Err(_) => {
                        out.push('%');
                        out.push_str(name);
                        out.push('%');
                    }
                }
                rest = &tail[end + 1..];
            }
            _ => {
                out.push('%');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    out
}

fn icon_at(path: &str, index: i32, size: u32) -> Option<IconImage> {
    let mut icon = HICON::default();
    // SAFETY: The path lives for the call, which writes one icon handle we own.
    let result =
        unsafe { SHDefExtractIconW(&HSTRING::from(path), index, 0, Some(&mut icon), None, size) };
    // S_FALSE: the file has no icon.
    if result != S_OK || icon.is_invalid() {
        return None;
    }
    let icon = OwnedIcon(icon);
    icon_image(icon.0)
}

/// The pixels of `icon`, premultiplied; `None` for a monochrome icon. The
/// caller keeps the icon and destroys it.
#[must_use]
pub fn icon_image(icon: HICON) -> Option<IconImage> {
    let mut info = ICONINFO::default();
    // SAFETY: The caller passes a valid icon; GetIconInfo creates two
    // bitmaps, owned below.
    unsafe { GetIconInfo(icon, &mut info) }.ok()?;
    let (color, mask) = (OwnedBitmap(info.hbmColor), OwnedBitmap(info.hbmMask));
    // A monochrome icon has no color bitmap: left to the shell.
    if color.0.is_invalid() {
        return None;
    }
    let (width, height, mut bgra) = read_bits(&color)?;
    if bgra.as_chunks::<4>().0.iter().any(|px| px[3] != 0) {
        premultiply(&mut bgra);
    } else {
        // An icon without alpha: its mask tells which pixels are transparent.
        let (_, _, mask) = read_bits(&mask)?;
        if mask.len() != bgra.len() {
            return None;
        }
        for (px, bit) in bgra
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(mask.as_chunks::<4>().0)
        {
            if bit[0] == 0 {
                px[3] = 255;
            } else {
                *px = [0; 4];
            }
        }
    }
    Some(IconImage {
        width,
        height,
        bgra,
    })
}

/// Icons keep straight alpha; the dock draws premultiplied pixels.
fn premultiply(bgra: &mut [u8]) {
    for px in bgra.as_chunks_mut::<4>().0 {
        let alpha = u16::from(px[3]);
        for channel in &mut px[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
}

/// Makes an icon safe to draw over anything: colours never brighter than
/// their alpha allows (Windows hands some icons with such pixels, which
/// show as a glowing edge), and without the faint one-pixel ring the shell
/// draws around small icons it enlarges.
pub fn tidy(image: &mut IconImage) {
    let (w, h) = (image.width as usize, image.height as usize);
    if w < 3 || h < 3 || image.bgra.len() < w * h * 4 {
        return;
    }
    let ring: Vec<usize> = (0..w)
        .flat_map(|x| [x, (h - 1) * w + x])
        .chain((1..h - 1).flat_map(|y| [y * w, y * w + w - 1]))
        .collect();
    let faint = ring.iter().all(|&i| image.bgra[i * 4 + 3] <= 48)
        && ring.iter().filter(|&&i| image.bgra[i * 4 + 3] > 0).count() > ring.len() / 2;
    if faint {
        for &i in &ring {
            image.bgra[i * 4..i * 4 + 4].fill(0);
        }
    }
    for px in image.bgra.as_chunks_mut::<4>().0 {
        let a = px[3];
        px[0] = px[0].min(a);
        px[1] = px[1].min(a);
        px[2] = px[2].min(a);
    }
}

/// The picture of a menu item (`hbmpItem`), which stays the menu's: it is
/// read, not freed. `None` for the system's placeholder values.
#[must_use]
pub fn menu_bitmap(handle: isize) -> Option<IconImage> {
    // HBMMENU_CALLBACK (-1) and HBMMENU_* (1..=11) are not bitmaps.
    if !(16..).contains(&handle) {
        return None;
    }
    let borrowed = std::mem::ManuallyDrop::new(OwnedBitmap(HBITMAP(handle as *mut _)));
    read_pixels(&borrowed)
}

fn read_pixels(bitmap: &OwnedBitmap) -> Option<IconImage> {
    let (width, height, mut bgra) = read_bits(bitmap)?;
    // Legacy icons without an alpha channel have an alpha value of 0 for every pixel.
    if bgra.as_chunks::<4>().0.iter().all(|px| px[3] == 0) {
        bgra.as_chunks_mut::<4>()
            .0
            .iter_mut()
            .for_each(|px| px[3] = 255);
    }
    Some(IconImage {
        width,
        height,
        bgra,
    })
}

/// The bitmap's pixels as 32-bit BGRA, rows from top to bottom.
fn read_bits(bitmap: &OwnedBitmap) -> Option<(u32, u32, Vec<u8>)> {
    let mut desc = BITMAP::default();
    // SAFETY: `desc` has the size specified in its size field.
    let written = unsafe {
        GetObjectW(
            bitmap.0.into(),
            size_of::<BITMAP>() as i32,
            Some((&raw mut desc).cast()),
        )
    };
    if written == 0 || desc.bmWidth <= 0 || desc.bmHeight <= 0 {
        return None;
    }
    let (width, height) = (desc.bmWidth as u32, desc.bmHeight as u32);

    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: desc.bmWidth,
            // A negative height specifies top-down rows.
            biHeight: -desc.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut bgra = vec![0u8; (width * height * 4) as usize];
    // SAFETY: The buffer has `width * height * 4` bytes, the amount GetDIBits writes at 32 bpp.
    let lines = unsafe {
        let dc = GetDC(None);
        let lines = GetDIBits(
            dc,
            bitmap.0,
            0,
            height,
            Some(bgra.as_mut_ptr().cast()),
            &mut info,
            DIB_RGB_COLORS,
        );
        ReleaseDC(None, dc);
        lines
    };
    (lines != 0).then_some((width, height, bgra))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tidy_removes_the_ring_and_bright_edges() {
        let mut bgra = Vec::new();
        for y in 0..4 {
            for x in 0..4 {
                let edge = x == 0 || y == 0 || x == 3 || y == 3;
                bgra.extend_from_slice(if edge {
                    &[85, 85, 85, 30]
                } else {
                    &[200, 10, 10, 100]
                });
            }
        }
        let mut image = IconImage {
            width: 4,
            height: 4,
            bgra,
        };
        tidy(&mut image);
        assert_eq!(&image.bgra[0..4], &[0, 0, 0, 0]);
        let middle = (4 + 1) * 4;
        assert_eq!(&image.bgra[middle..middle + 4], &[100, 10, 10, 100]);
    }

    #[test]
    fn premultiply_should_scale_colors_by_alpha() {
        let mut bgra = [200, 100, 50, 128, 10, 20, 30, 255, 90, 90, 90, 0];
        premultiply(&mut bgra);
        assert_eq!(bgra, [100, 50, 25, 128, 10, 20, 30, 255, 0, 0, 0, 0]);
    }

    #[test]
    #[ignore = "Reads a real program's icon; run explicitly"]
    fn program_icon_should_read_an_exe_icon_with_alpha() {
        let notepad = format!(
            r"{}\System32\notepad.exe",
            std::env::var("WINDIR").unwrap_or_default()
        );
        let icon = program_icon(&notepad, 256);
        assert_eq!(
            icon.as_ref().map(|icon| (icon.width, icon.height)),
            Some((256, 256))
        );
        assert!(icon.is_some_and(|icon| icon.bgra.as_chunks::<4>().0.iter().any(|px| px[3] == 0)));
    }
}
