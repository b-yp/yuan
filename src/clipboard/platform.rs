//! 剪贴板底层平台能力：低开销序号检测、纯文本与图片读写、外部窗口捕获与自动粘贴。

use std::sync::atomic::{AtomicIsize, Ordering};

/// 最近一次捕获到的外部前台窗口句柄（解决从启动器打开扩展时无法拿到目标窗口的问题）。
static LAST_EXTERNAL_HWND: AtomicIsize = AtomicIsize::new(0);

/// 从系统剪贴板读取到的内容。
#[derive(Debug, Clone)]
pub enum CapturedClipboard {
    Text(String),
    Image {
        bytes: Vec<u8>,
        ext: &'static str,
        width: u32,
        height: u32,
    },
    Files(Vec<String>),
}

/// 读取系统剪贴板变更序号；序号未变化时无需读取剪贴板内容（接近 0 CPU）。
pub fn clipboard_sequence() -> u64 {
    #[cfg(target_os = "windows")]
    {
        windows_impl::clipboard_sequence()
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

/// 同步读取系统剪贴板内容（优先图片 PNG/DIB，其次纯文本）。
/// 仅在确认序号变化后在后台线程调用。
pub fn read_clipboard() -> Option<CapturedClipboard> {
    #[cfg(target_os = "windows")]
    {
        windows_impl::read_clipboard()
    }
    #[cfg(not(target_os = "windows"))]
    {
        None
    }
}

/// 同步写入纯文本到系统剪贴板，并返回写入后的最新剪贴板序号（用于忽略自身回写）。
pub fn write_clipboard_text(content: &str) -> Result<u64, String> {
    #[cfg(target_os = "windows")]
    {
        windows_impl::write_clipboard_text(content)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = content;
        Err("当前平台暂未实现原生剪贴板写入".to_owned())
    }
}

/// 同步写入图片到系统剪贴板（PNG/BMP 写图片格式，其他格式通过 `CF_HDROP` 写回文件引用），返回最新序号。
pub fn write_clipboard_image(bytes: &[u8], ext: &str, asset_path: &str) -> Result<u64, String> {
    #[cfg(target_os = "windows")]
    {
        windows_impl::write_clipboard_image(bytes, ext, asset_path)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = (bytes, ext, asset_path);
        Err("当前平台暂未实现原生剪贴板图片写入".to_owned())
    }
}

/// 同步写入文件/文件夹路径列表（`CF_HDROP`）到系统剪贴板，并返回最新剪贴板序号。
pub fn write_clipboard_files(paths: &[String]) -> Result<u64, String> {
    #[cfg(target_os = "windows")]
    {
        let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
        windows_impl::write_drop_files(&refs)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = paths;
        Err("当前平台暂未实现原生剪贴板文件写入".to_owned())
    }
}

/// 读取当前前台窗口句柄；若该窗口属于本进程则返回 `0`（避免把启动器自身当作粘贴目标）。
pub fn capture_external_foreground_window() -> isize {
    #[cfg(target_os = "windows")]
    {
        let hwnd = windows_impl::capture_external_foreground_window();
        if hwnd != 0 {
            LAST_EXTERNAL_HWND.store(hwnd, Ordering::Relaxed);
        }
        hwnd
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
    }
}

/// 优先捕获当前外部前台窗口；若当前前台为本进程（例如从启动器唤起），则回退使用最近记录的外部窗口。
pub fn last_external_foreground_window() -> isize {
    let live = capture_external_foreground_window();
    if live != 0 {
        live
    } else {
        LAST_EXTERNAL_HWND.load(Ordering::Relaxed)
    }
}

/// 切回目标窗口并模拟粘贴快捷键（`Ctrl+V`）；若目标窗口已失效则安全跳过。
pub fn paste_to_window(hwnd: isize) {
    #[cfg(target_os = "windows")]
    {
        windows_impl::paste_to_window(hwnd);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hwnd;
    }
}

/// 从 PNG 文件头（IHDR）零解码读取宽高。
pub fn parse_png_dimensions(bytes: &[u8]) -> Option<(u32, u32)> {
    const PNG_SIG: &[u8; 8] = b"\x89PNG\r\n\x1a\n";
    if bytes.len() < 24 || &bytes[..8] != PNG_SIG {
        return None;
    }
    let width = u32::from_be_bytes([bytes[16], bytes[17], bytes[18], bytes[19]]);
    let height = u32::from_be_bytes([bytes[20], bytes[21], bytes[22], bytes[23]]);
    if width == 0 || height == 0 {
        return None;
    }
    Some((width, height))
}

/// 从 DIB（`BITMAPINFOHEADER`）零解码读取宽高。
pub fn parse_dib_dimensions(dib: &[u8]) -> Option<(u32, u32)> {
    if dib.len() < 16 {
        return None;
    }
    let width = i32::from_le_bytes([dib[4], dib[5], dib[6], dib[7]]).unsigned_abs();
    let height = i32::from_le_bytes([dib[8], dib[9], dib[10], dib[11]]).unsigned_abs();
    if width == 0 || height == 0 {
        return None;
    }
    Some((width, height))
}

/// 从 BMP 文件头零解码读取宽高。
pub fn parse_bmp_dimensions(bmp: &[u8]) -> Option<(u32, u32)> {
    if bmp.len() < 30 || &bmp[..2] != b"BM" {
        return None;
    }
    parse_dib_dimensions(&bmp[14..])
}

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::ffi::c_void;
    use std::ptr;
    use std::sync::OnceLock;

    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
        IsClipboardFormatAvailable, OpenClipboard, RegisterClipboardFormatW, SetClipboardData,
    };
    use windows::Win32::System::Memory::{
        GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
    };
    use windows::Win32::System::Threading::{
        AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_CONTROL, VK_V,
    };
    use windows::Win32::UI::Shell::{DragQueryFileW, HDROP};
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SW_RESTORE,
        SetForegroundWindow, ShowWindow,
    };
    use windows::core::w;

    use super::{
        CapturedClipboard, parse_bmp_dimensions, parse_dib_dimensions, parse_png_dimensions,
    };

    /// Windows `CF_UNICODETEXT` 剪贴板格式常量。
    const CF_UNICODETEXT: u32 = 13;
    /// Windows `CF_DIB` 剪贴板格式常量。
    const CF_DIB: u32 = 8;
    /// Windows `CF_HDROP` 剪贴板格式常量（文件管理器复制的文件列表）。
    const CF_HDROP: u32 = 15;
    /// BMP 文件头固定长度。
    const BMP_FILE_HEADER_LEN: usize = 14;
    /// `CF_HDROP` 图片文件直接读取的最大字节数（16 MiB）。
    const MAX_DROP_IMAGE_BYTES: u64 = 16 * 1024 * 1024;

    fn png_format_id() -> u32 {
        static FORMAT: OnceLock<u32> = OnceLock::new();
        *FORMAT.get_or_init(|| unsafe { RegisterClipboardFormatW(w!("PNG")) })
    }

    pub fn clipboard_sequence() -> u64 {
        u64::from(unsafe { GetClipboardSequenceNumber() })
    }

    pub fn read_clipboard() -> Option<CapturedClipboard> {
        unsafe {
            if OpenClipboard(None).is_err() {
                return None;
            }
            let result = read_clipboard_locked();
            let _ = CloseClipboard();
            result
        }
    }

    unsafe fn read_clipboard_locked() -> Option<CapturedClipboard> {
        // 优先读取 PNG 格式（体积小、无需编码，现代截图/浏览器均会写入）。
        let png_fmt = png_format_id();
        if png_fmt != 0
            && unsafe { IsClipboardFormatAvailable(png_fmt) }.is_ok()
            && let Some(bytes) = unsafe { read_bytes_locked(png_fmt) }
            && !bytes.is_empty()
        {
            let (width, height) = parse_png_dimensions(&bytes).unwrap_or((0, 0));
            return Some(CapturedClipboard::Image {
                bytes,
                ext: "png",
                width,
                height,
            });
        }

        // 回退读取 CF_DIB，并补齐 14 字节 BMP 文件头以便直接落盘预览。
        if unsafe { IsClipboardFormatAvailable(CF_DIB) }.is_ok()
            && let Some(dib) = unsafe { read_bytes_locked(CF_DIB) }
            && let Some(bmp) = dib_to_bmp(&dib)
        {
            let (width, height) = parse_dib_dimensions(&dib).unwrap_or((0, 0));
            return Some(CapturedClipboard::Image {
                bytes: bmp,
                ext: "bmp",
                width,
                height,
            });
        }

        // 文件管理器复制的文件/文件夹（CF_HDROP）：
        // 若恰好是单个常见图片文件则按图片记录；其余情况按文件/文件夹引用列表记录。
        if unsafe { IsClipboardFormatAvailable(CF_HDROP) }.is_ok()
            && let Some(paths) = unsafe { read_drop_files_locked() }
        {
            if paths.len() == 1
                && let Some(image_item) = read_image_file(&paths[0])
            {
                return Some(image_item);
            }
            let cleaned: Vec<String> = paths
                .into_iter()
                .map(|p| p.trim().to_owned())
                .filter(|p| !p.is_empty())
                .collect();
            if !cleaned.is_empty() {
                return Some(CapturedClipboard::Files(cleaned));
            }
        }

        // 最后读取纯文本。
        if unsafe { IsClipboardFormatAvailable(CF_UNICODETEXT) }.is_ok()
            && let Some(text) = unsafe { read_unicode_text_locked() }
        {
            return Some(CapturedClipboard::Text(text));
        }

        None
    }

    unsafe fn read_bytes_locked(format: u32) -> Option<Vec<u8>> {
        let handle = unsafe { GetClipboardData(format) }.ok()?;
        let hglobal = HGLOBAL(handle.0);
        let size = unsafe { GlobalSize(hglobal) };
        if size == 0 {
            return None;
        }
        let ptr = unsafe { GlobalLock(hglobal) } as *const u8;
        if ptr.is_null() {
            return None;
        }
        let slice = unsafe { std::slice::from_raw_parts(ptr, size) };
        let data = slice.to_vec();
        let _ = unsafe { GlobalUnlock(hglobal) };
        Some(data)
    }

    unsafe fn read_drop_files_locked() -> Option<Vec<String>> {
        let handle = unsafe { GetClipboardData(CF_HDROP) }.ok()?;
        let hdrop = HDROP(handle.0);
        let count = unsafe { DragQueryFileW(hdrop, u32::MAX, None) };
        if count == 0 {
            return None;
        }
        let mut paths = Vec::with_capacity(count as usize);
        for i in 0..count {
            let len = unsafe { DragQueryFileW(hdrop, i, None) };
            if len == 0 {
                continue;
            }
            let mut buf = vec![0u16; len as usize + 1];
            let copied = unsafe { DragQueryFileW(hdrop, i, Some(&mut buf)) };
            if copied > 0 {
                paths.push(String::from_utf16_lossy(&buf[..copied as usize]));
            }
        }
        Some(paths)
    }

    fn read_image_file(path_str: &str) -> Option<CapturedClipboard> {
        let path = std::path::Path::new(path_str);
        let ext_raw = path.extension()?.to_str()?.to_ascii_lowercase();
        let ext: &'static str = match ext_raw.as_str() {
            "png" => "png",
            "jpg" => "jpg",
            "jpeg" => "jpeg",
            "webp" => "webp",
            "gif" => "gif",
            "bmp" => "bmp",
            _ => return None,
        };
        let meta = std::fs::metadata(path).ok()?;
        if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_DROP_IMAGE_BYTES {
            return None;
        }
        let bytes = std::fs::read(path).ok()?;
        let (width, height) = match ext {
            "png" => parse_png_dimensions(&bytes).unwrap_or((0, 0)),
            "bmp" => parse_bmp_dimensions(&bytes).unwrap_or((0, 0)),
            _ => (0, 0),
        };
        Some(CapturedClipboard::Image {
            bytes,
            ext,
            width,
            height,
        })
    }

    unsafe fn read_unicode_text_locked() -> Option<String> {
        let handle = unsafe { GetClipboardData(CF_UNICODETEXT) }.ok()?;
        let hglobal = HGLOBAL(handle.0);
        let ptr = unsafe { GlobalLock(hglobal) } as *const u16;
        if ptr.is_null() {
            return None;
        }

        let mut len = 0usize;
        while unsafe { *ptr.add(len) } != 0 {
            len += 1;
        }
        let slice = unsafe { std::slice::from_raw_parts(ptr, len) };
        let text = String::from_utf16_lossy(slice);
        let _ = unsafe { GlobalUnlock(hglobal) };
        Some(text)
    }

    fn dib_to_bmp(dib: &[u8]) -> Option<Vec<u8>> {
        if dib.len() < 40 {
            return None;
        }
        let header_size = u32::from_le_bytes([dib[0], dib[1], dib[2], dib[3]]) as usize;
        let bit_count = u16::from_le_bytes([dib[14], dib[15]]) as usize;
        let colors_used = u32::from_le_bytes([dib[32], dib[33], dib[34], dib[35]]) as usize;
        let compression = u32::from_le_bytes([dib[16], dib[17], dib[18], dib[19]]);

        let palette_entries = if colors_used > 0 {
            colors_used
        } else if bit_count > 0 && bit_count <= 8 {
            1usize << bit_count
        } else {
            0
        };
        // BI_BITFIELDS (3) 且使用 40 字节 BITMAPINFOHEADER 时，紧跟 12 字节掩码。
        let mask_bytes = if header_size == 40 && compression == 3 {
            12
        } else {
            0
        };
        let pixel_offset = BMP_FILE_HEADER_LEN + header_size + mask_bytes + palette_entries * 4;
        let total_size = BMP_FILE_HEADER_LEN + dib.len();

        let mut bmp = Vec::with_capacity(total_size);
        bmp.extend_from_slice(b"BM");
        bmp.extend_from_slice(&(total_size as u32).to_le_bytes());
        bmp.extend_from_slice(&0u32.to_le_bytes());
        bmp.extend_from_slice(&(pixel_offset as u32).to_le_bytes());
        bmp.extend_from_slice(dib);
        Some(bmp)
    }

    unsafe fn set_clipboard_bytes_locked(format: u32, bytes: &[u8]) -> Result<(), String> {
        let hmem = unsafe { GlobalAlloc(GMEM_MOVEABLE, bytes.len()) }
            .map_err(|_| "剪贴板内存分配失败".to_owned())?;
        let dst = unsafe { GlobalLock(hmem) } as *mut u8;
        if dst.is_null() {
            return Err("剪贴板内存锁定失败".to_owned());
        }
        unsafe {
            ptr::copy_nonoverlapping(bytes.as_ptr(), dst, bytes.len());
            let _ = GlobalUnlock(hmem);
            SetClipboardData(format, Some(HANDLE(hmem.0)))
                .map_err(|_| "写入系统剪贴板失败".to_owned())?;
        }
        Ok(())
    }

    pub fn write_clipboard_text(content: &str) -> Result<u64, String> {
        let mut wide: Vec<u16> = content.encode_utf16().collect();
        wide.push(0);
        let bytes =
            unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };

        unsafe {
            if OpenClipboard(None).is_err() {
                return Err("无法打开系统剪贴板".to_owned());
            }
            if EmptyClipboard().is_err() {
                let _ = CloseClipboard();
                return Err("无法清空系统剪贴板".to_owned());
            }
            let res = set_clipboard_bytes_locked(CF_UNICODETEXT, bytes);
            let _ = CloseClipboard();
            res?;
            Ok(clipboard_sequence())
        }
    }

    pub fn write_clipboard_image(bytes: &[u8], ext: &str, asset_path: &str) -> Result<u64, String> {
        if ext.eq_ignore_ascii_case("png") {
            let fmt = png_format_id();
            if fmt == 0 {
                return Err("无法注册 PNG 剪贴板格式".to_owned());
            }
            return write_format_bytes(fmt, bytes);
        }
        if ext.eq_ignore_ascii_case("bmp") {
            if bytes.len() <= BMP_FILE_HEADER_LEN || &bytes[..2] != b"BM" {
                return Err("无效的 BMP 图片数据".to_owned());
            }
            return write_format_bytes(CF_DIB, &bytes[BMP_FILE_HEADER_LEN..]);
        }
        // 其他图片格式（jpg/jpeg/webp/gif 等）以 CF_HDROP 文件引用形式写回剪贴板。
        write_drop_files(&[asset_path])
    }

    fn write_format_bytes(format: u32, payload: &[u8]) -> Result<u64, String> {
        unsafe {
            if OpenClipboard(None).is_err() {
                return Err("无法打开系统剪贴板".to_owned());
            }
            if EmptyClipboard().is_err() {
                let _ = CloseClipboard();
                return Err("无法清空系统剪贴板".to_owned());
            }
            let res = set_clipboard_bytes_locked(format, payload);
            let _ = CloseClipboard();
            res?;
            Ok(clipboard_sequence())
        }
    }

    /// 按 Windows `DROPFILES` 结构构造 `CF_HDROP` 写回文件路径列表。
    pub fn write_drop_files(paths: &[&str]) -> Result<u64, String> {
        if paths.is_empty() {
            return Err("文件路径列表为空".to_owned());
        }
        // DROPFILES 结构固定 20 字节：pFiles(4) + pt(8) + fNC(4) + fWide(4)
        let mut payload = Vec::<u8>::with_capacity(20 + 256);
        payload.extend_from_slice(&20u32.to_le_bytes()); // pFiles
        payload.extend_from_slice(&0i32.to_le_bytes()); // pt.x
        payload.extend_from_slice(&0i32.to_le_bytes()); // pt.y
        payload.extend_from_slice(&0u32.to_le_bytes()); // fNC
        payload.extend_from_slice(&1u32.to_le_bytes()); // fWide = TRUE (UTF-16)
        for path in paths {
            for unit in path.encode_utf16() {
                payload.extend_from_slice(&unit.to_le_bytes());
            }
            payload.extend_from_slice(&0u16.to_le_bytes());
        }
        payload.extend_from_slice(&0u16.to_le_bytes()); // 双 NUL 结尾
        write_format_bytes(CF_HDROP, &payload)
    }

    pub fn capture_external_foreground_window() -> isize {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
                return 0;
            }
            let mut pid = 0u32;
            let _ = GetWindowThreadProcessId(hwnd, Some(&mut pid));
            if pid == 0 || pid == GetCurrentProcessId() {
                return 0;
            }
            hwnd.0 as isize
        }
    }

    pub fn paste_to_window(raw_hwnd: isize) {
        if raw_hwnd == 0 {
            return;
        }
        let hwnd = HWND(raw_hwnd as *mut c_void);
        // 先等待弹窗隐藏帧完成，避免本进程窗口抢回焦点。
        std::thread::sleep(std::time::Duration::from_millis(80));

        unsafe {
            if !IsWindow(Some(hwnd)).as_bool() {
                return;
            }
            if IsIconic(hwnd).as_bool() {
                let _ = ShowWindow(hwnd, SW_RESTORE);
            }

            let target_thread = GetWindowThreadProcessId(hwnd, None);
            let current_thread = GetCurrentThreadId();
            let fg_hwnd = GetForegroundWindow();
            let fg_thread = if fg_hwnd.0.is_null() {
                0
            } else {
                GetWindowThreadProcessId(fg_hwnd, None)
            };

            let attached_fg = fg_thread != 0 && fg_thread != current_thread;
            let attached_target =
                target_thread != 0 && target_thread != current_thread && target_thread != fg_thread;
            if attached_fg {
                let _ = AttachThreadInput(current_thread, fg_thread, true);
            }
            if attached_target {
                let _ = AttachThreadInput(current_thread, target_thread, true);
            }

            let _ = SetForegroundWindow(hwnd);

            if attached_target {
                let _ = AttachThreadInput(current_thread, target_thread, false);
            }
            if attached_fg {
                let _ = AttachThreadInput(current_thread, fg_thread, false);
            }
        }

        // 等待目标窗口稳定接管键盘焦点后再发送 Ctrl+V。
        std::thread::sleep(std::time::Duration::from_millis(50));

        let inputs = [
            key_input(VK_CONTROL.0, false),
            key_input(VK_V.0, false),
            key_input(VK_V.0, true),
            key_input(VK_CONTROL.0, true),
        ];
        unsafe {
            let sent = SendInput(&inputs, std::mem::size_of::<INPUT>() as i32);
            if sent != inputs.len() as u32 {
                eprintln!(
                    "clipboard auto-paste SendInput sent {sent}/{} events",
                    inputs.len()
                );
            }
        }
    }

    fn key_input(vk: u16, key_up: bool) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: windows::Win32::UI::Input::KeyboardAndMouse::VIRTUAL_KEY(vk),
                    wScan: 0,
                    dwFlags: if key_up {
                        KEYEVENTF_KEYUP
                    } else {
                        Default::default()
                    },
                    time: 0,
                    dwExtraInfo: 0,
                },
            },
        }
    }
}
