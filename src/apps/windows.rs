//! Windows application discovery via `shell:AppsFolder`, icon extraction to `ImageSrc::rgba`,
//! and native launching via `ShellExecuteW`.

use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;

use nsh_core::element::ImageSrc;
use nsh_core::geometry::{Size as NshSize, px};
use nsh_core::prelude::SharedString;
use windows::Win32::Foundation::{RPC_E_CHANGED_MODE, SIZE};
use windows::Win32::Graphics::Gdi::{
    BI_RGB, BITMAP, BITMAPINFO, BITMAPINFOHEADER, DIB_RGB_COLORS, DeleteObject, GetDC, GetDIBits,
    GetObjectW, HBITMAP, ReleaseDC,
};
use windows::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows::Win32::UI::Shell::{
    BHID_EnumItems, FOLDERID_AppsFolder, IEnumShellItems, IShellItem, IShellItemImageFactory,
    KF_FLAG_DEFAULT, SHCreateItemFromParsingName, SHGetKnownFolderItem, SIGDN_NORMALDISPLAY,
    SIGDN_PARENTRELATIVEPARSING, SIIGBF_ICONONLY, SIIGBF_RESIZETOFIT, ShellExecuteW,
};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{Interface, PCWSTR, PWSTR};

use super::AppEntry;

const UNINSTALLER_PREFIXES: &[&str] = &["uninstall", "uninst", "卸载", "卸載"];
const ICON_PIXEL_SIZE: i32 = 48;

/// Scans installed Windows applications directly from `shell:AppsFolder`.
pub fn scan_apps() -> Vec<AppEntry> {
    let Ok(_com) = ComGuard::init() else {
        return Vec::new();
    };

    let apps_folder: IShellItem =
        match unsafe { SHGetKnownFolderItem(&FOLDERID_AppsFolder, KF_FLAG_DEFAULT, None) } {
            Ok(item) => item,
            Err(_) => return Vec::new(),
        };

    let enum_items: IEnumShellItems =
        match unsafe { apps_folder.BindToHandler(None, &BHID_EnumItems) } {
            Ok(items) => items,
            Err(_) => return Vec::new(),
        };

    let mut apps = Vec::new();
    let mut batch: [Option<IShellItem>; 1] = [None];
    while unsafe { enum_items.Next(&mut batch, None).is_ok() } && batch[0].is_some() {
        let Some(item) = batch[0].take() else {
            continue;
        };

        let name = unsafe { item.GetDisplayName(SIGDN_NORMALDISPLAY) }
            .map(take_pwstr)
            .unwrap_or_default();
        let parsing = unsafe { item.GetDisplayName(SIGDN_PARENTRELATIVEPARSING) }
            .map(take_pwstr)
            .unwrap_or_default();

        if name.is_empty() || parsing.is_empty() || is_uninstaller_name(&name) {
            continue;
        }

        let launch_target = format!("shell:AppsFolder\\{parsing}");
        let mut keywords = Vec::new();
        if parsing.contains('_') && parsing.contains('!') {
            if let Some(pkg) = parsing
                .split('_')
                .next()
                .and_then(|s| s.split('.').last())
                .map(str::to_lowercase)
            {
                keywords.push(pkg);
            }
        }

        apps.push(AppEntry {
            id: SharedString::from(launch_target.clone()),
            name: SharedString::from(name),
            subtitle: SharedString::from("应用"),
            launch_target,
            keywords,
            icon: None,
            kind: super::EntryKind::App,
        });
    }

    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps
}

/// Extracts icons directly to `ImageSrc::rgba` without PNG/Base64 encoding or disk I/O.
pub fn load_icons(targets: Vec<String>) -> Vec<(String, ImageSrc)> {
    let Ok(_com) = ComGuard::init() else {
        return Vec::new();
    };

    let hdc = unsafe { GetDC(None) };
    if hdc.is_invalid() {
        return Vec::new();
    }

    let mut out = Vec::with_capacity(targets.len());
    for target in targets {
        let wide = to_wide(&target);
        let Ok(item) = (unsafe { SHCreateItemFromParsingName::<_, _, IShellItem>(PCWSTR(wide.as_ptr()), None) }) else {
            continue;
        };
        if let Some(src) = extract_item_icon(hdc, &item) {
            out.push((target, src));
        }
    }

    unsafe { ReleaseDC(None, hdc) };
    out
}

fn extract_item_icon(hdc: windows::Win32::Graphics::Gdi::HDC, item: &IShellItem) -> Option<ImageSrc> {
    let factory: IShellItemImageFactory = item.cast().ok()?;
    let size = SIZE {
        cx: ICON_PIXEL_SIZE,
        cy: ICON_PIXEL_SIZE,
    };

    let hbitmap = unsafe { factory.GetImage(size, SIIGBF_ICONONLY) }
        .or_else(|_| unsafe { factory.GetImage(size, SIIGBF_RESIZETOFIT) })
        .ok()?;

    let rgba = hbitmap_to_rgba(hdc, hbitmap);
    unsafe {
        let _ = DeleteObject(hbitmap.into());
    }

    rgba.map(|(w, h, pixels)| ImageSrc::rgba(w, h, pixels).size(NshSize::new(px(24.0), px(24.0))))
}

fn hbitmap_to_rgba(
    hdc: windows::Win32::Graphics::Gdi::HDC,
    hbitmap: HBITMAP,
) -> Option<(u32, u32, Vec<u8>)> {
    let mut bmp = BITMAP::default();
    let got = unsafe {
        GetObjectW(
            hbitmap.into(),
            std::mem::size_of::<BITMAP>() as i32,
            Some(&mut bmp as *mut BITMAP as *mut _),
        )
    };
    if got == 0 || bmp.bmWidth <= 0 || bmp.bmHeight <= 0 {
        return None;
    }

    let width = bmp.bmWidth as u32;
    let height = bmp.bmHeight as u32;
    let byte_len = (width as usize).checked_mul(height as usize)?.checked_mul(4)?;
    let mut pixels = vec![0u8; byte_len];

    let mut info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: bmp.bmWidth,
            // Negative height requests top-down rows, matching ImageSrc::rgba.
            biHeight: -bmp.bmHeight,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };

    let lines = unsafe {
        GetDIBits(
            hdc,
            hbitmap,
            0,
            height,
            Some(pixels.as_mut_ptr() as *mut _),
            &mut info,
            DIB_RGB_COLORS,
        )
    };
    if lines == 0 {
        return None;
    }

    // Convert BGRA (and premultiplied Windows DIBs when valid) to straight RGBA.
    for px in pixels.chunks_exact_mut(4) {
        let b = px[0];
        let g = px[1];
        let r = px[2];
        let a = px[3];
        if a > 0 && a < 255 && r <= a && g <= a && b <= a {
            let alpha = a as u16;
            px[0] = ((r as u16 * 255) / alpha).min(255) as u8;
            px[1] = ((g as u16 * 255) / alpha).min(255) as u8;
            px[2] = ((b as u16 * 255) / alpha).min(255) as u8;
        } else {
            px[0] = r;
            px[1] = g;
            px[2] = b;
        }
    }

    Some((width, height, pixels))
}

/// Launches a Windows application target (`shell:AppsFolder\...` or file path).
pub fn open_app(target: &str) -> Result<(), String> {
    let open_verb = to_wide("open");
    let res = if target.starts_with("shell:AppsFolder\\") {
        let explorer = to_wide("explorer.exe");
        let params = to_wide(target);
        unsafe {
            ShellExecuteW(
                None,
                PCWSTR(open_verb.as_ptr()),
                PCWSTR(explorer.as_ptr()),
                PCWSTR(params.as_ptr()),
                None,
                SW_SHOWNORMAL,
            )
        }
    } else {
        let file = to_wide(target);
        unsafe {
            ShellExecuteW(
                None,
                PCWSTR(open_verb.as_ptr()),
                PCWSTR(file.as_ptr()),
                PCWSTR::null(),
                None,
                SW_SHOWNORMAL,
            )
        }
    };

    if (res.0 as isize) <= 32 {
        Err(format!("启动应用失败 (ShellExecuteW={})", res.0 as isize))
    } else {
        Ok(())
    }
}

struct ComGuard {
    should_uninit: bool,
}

impl ComGuard {
    fn init() -> Result<Self, ()> {
        let hr = unsafe { CoInitializeEx(None, COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) };
        if hr.is_ok() {
            Ok(Self {
                should_uninit: true,
            })
        } else if hr == RPC_E_CHANGED_MODE {
            Ok(Self {
                should_uninit: false,
            })
        } else {
            Err(())
        }
    }
}

impl Drop for ComGuard {
    fn drop(&mut self) {
        if self.should_uninit {
            unsafe { CoUninitialize() };
        }
    }
}

fn take_pwstr(pwstr: PWSTR) -> String {
    if pwstr.is_null() {
        return String::new();
    }
    let s = unsafe { pwstr.to_string().unwrap_or_default() };
    unsafe { CoTaskMemFree(Some(pwstr.0 as *const _)) };
    s
}

fn is_uninstaller_name(name: &str) -> bool {
    let lower = name.trim().to_lowercase();
    UNINSTALLER_PREFIXES
        .iter()
        .any(|prefix| lower.starts_with(prefix))
}

fn to_wide(s: &str) -> Vec<u16> {
    OsStr::new(s).encode_wide().chain(Some(0)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filters_obvious_uninstallers() {
        assert!(is_uninstaller_name("卸载微信"));
        assert!(is_uninstaller_name("Uninstall Node.js"));
        assert!(!is_uninstaller_name("Visual Studio Code"));
    }
}
