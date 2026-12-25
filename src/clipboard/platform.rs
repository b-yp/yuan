//! 剪贴板底层平台能力：低开销序号检测、纯文本读写与自动粘贴。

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

/// 同步读取系统剪贴板纯文本（仅在确认序号变化后在后台线程调用）。
pub fn read_clipboard_text() -> Option<String> {
    #[cfg(target_os = "windows")]
    {
        windows_impl::read_clipboard_text()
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

/// 读取当前前台窗口句柄；若该窗口属于本进程则返回 `0`（避免把启动器自身当作粘贴目标）。
pub fn capture_external_foreground_window() -> isize {
    #[cfg(target_os = "windows")]
    {
        windows_impl::capture_external_foreground_window()
    }
    #[cfg(not(target_os = "windows"))]
    {
        0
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

#[cfg(target_os = "windows")]
mod windows_impl {
    use std::ffi::c_void;
    use std::ptr;

    use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, GetClipboardSequenceNumber,
        OpenClipboard, SetClipboardData,
    };
    use windows::Win32::System::Memory::{GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalUnlock};
    use windows::Win32::System::Threading::{
        AttachThreadInput, GetCurrentProcessId, GetCurrentThreadId,
    };
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        INPUT, INPUT_0, INPUT_KEYBOARD, KEYBDINPUT, KEYEVENTF_KEYUP, SendInput, VK_CONTROL, VK_V,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        GetForegroundWindow, GetWindowThreadProcessId, IsIconic, IsWindow, SW_RESTORE,
        SetForegroundWindow, ShowWindow,
    };

    /// Windows `CF_UNICODETEXT` 剪贴板格式常量。
    const CF_UNICODETEXT: u32 = 13;

    pub fn clipboard_sequence() -> u64 {
        u64::from(unsafe { GetClipboardSequenceNumber() })
    }

    pub fn read_clipboard_text() -> Option<String> {
        unsafe {
            if OpenClipboard(None).is_err() {
                return None;
            }
            let result = read_unicode_text_locked();
            let _ = CloseClipboard();
            result
        }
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

    pub fn write_clipboard_text(content: &str) -> Result<u64, String> {
        let mut wide: Vec<u16> = content.encode_utf16().collect();
        wide.push(0);
        let byte_len = wide.len() * std::mem::size_of::<u16>();

        unsafe {
            if OpenClipboard(None).is_err() {
                return Err("无法打开系统剪贴板".to_owned());
            }
            if EmptyClipboard().is_err() {
                let _ = CloseClipboard();
                return Err("无法清空系统剪贴板".to_owned());
            }

            let hmem = match GlobalAlloc(GMEM_MOVEABLE, byte_len) {
                Ok(h) => h,
                Err(_) => {
                    let _ = CloseClipboard();
                    return Err("剪贴板内存分配失败".to_owned());
                }
            };

            let dst = GlobalLock(hmem) as *mut u16;
            if dst.is_null() {
                let _ = CloseClipboard();
                return Err("剪贴板内存锁定失败".to_owned());
            }
            ptr::copy_nonoverlapping(wide.as_ptr(), dst, wide.len());
            let _ = GlobalUnlock(hmem);

            if SetClipboardData(CF_UNICODETEXT, Some(HANDLE(hmem.0))).is_err() {
                let _ = CloseClipboard();
                return Err("写入系统剪贴板失败".to_owned());
            }
            let _ = CloseClipboard();
            Ok(clipboard_sequence())
        }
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
