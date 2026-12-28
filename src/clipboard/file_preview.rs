//! 本地单文件轻量预览读取（仅在预览区按需读取，不写入 SQLite）。

use std::fs::{self, File};
use std::io::Read;
use std::path::Path;
use std::time::UNIX_EPOCH;

/// 纯文本文件预览读取上限（128 KiB），防止大文件或慢盘卡顿。
pub const MAX_PREVIEW_BYTES: usize = 128 * 1024;

/// 单个文件的预览内容分类。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilePreviewContent {
    Image { uri: String },
    Text { text: String, truncated: bool },
    Directory,
    Missing,
    Unsupported,
}

/// 单个文件的元信息与预览结果。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilePreviewData {
    pub path: String,
    pub size_bytes: u64,
    pub modified_ms: Option<i64>,
    pub content: FilePreviewContent,
}

/// 在后台线程按需读取单个文件的元信息与轻量预览。
pub fn load_file_preview(path_str: &str) -> FilePreviewData {
    let path = Path::new(path_str);
    let Ok(meta) = fs::metadata(path) else {
        return FilePreviewData {
            path: path_str.to_owned(),
            size_bytes: 0,
            modified_ms: None,
            content: FilePreviewContent::Missing,
        };
    };

    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as i64);
    let size_bytes = if meta.is_file() { meta.len() } else { 0 };

    if meta.is_dir() {
        return FilePreviewData {
            path: path_str.to_owned(),
            size_bytes,
            modified_ms,
            content: FilePreviewContent::Directory,
        };
    }

    let content = if is_image_path(path) {
        FilePreviewContent::Image {
            uri: path_to_file_uri(path_str),
        }
    } else if is_text_path(path) {
        read_text_preview(path, MAX_PREVIEW_BYTES)
    } else {
        FilePreviewContent::Unsupported
    };

    FilePreviewData {
        path: path_str.to_owned(),
        size_bytes,
        modified_ms,
        content,
    }
}

/// 将本地文件路径转换为 `ImageSrc` 可加载的 `file://` URI。
pub fn path_to_file_uri(path: &str) -> String {
    if path.is_empty() {
        return String::new();
    }
    if path.starts_with("file://") {
        return path.to_owned();
    }
    let normalized = path.replace('\\', "/");
    if normalized.starts_with('/') {
        format!("file://{normalized}")
    } else {
        format!("file:///{normalized}")
    }
}

fn read_text_preview(path: &Path, max_bytes: usize) -> FilePreviewContent {
    let Ok(file) = File::open(path) else {
        return FilePreviewContent::Unsupported;
    };

    let mut buf = Vec::with_capacity(max_bytes.min(8192));
    let mut limited = file.take((max_bytes as u64).saturating_add(1));
    if limited.read_to_end(&mut buf).is_err() {
        return FilePreviewContent::Unsupported;
    }

    let truncated = buf.len() > max_bytes;
    if truncated {
        buf.truncate(max_bytes);
    }

    // 含有 NUL 字节视为二进制文件，直接退回元信息展示。
    if buf.contains(&0) {
        return FilePreviewContent::Unsupported;
    }

    // 避免截断落在多字节 UTF-8 字符中间导致尾部出现乱码占位符。
    let slice = if truncated {
        trim_incomplete_utf8_tail(&buf)
    } else {
        buf.as_slice()
    };

    let text = String::from_utf8_lossy(slice).into_owned();
    FilePreviewContent::Text { text, truncated }
}

fn trim_incomplete_utf8_tail(bytes: &[u8]) -> &[u8] {
    match std::str::from_utf8(bytes) {
        Ok(_) => bytes,
        Err(err) => {
            if err.error_len().is_none() {
                &bytes[..err.valid_up_to()]
            } else {
                bytes
            }
        }
    }
}

fn is_image_path(path: &Path) -> bool {
    let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
        return false;
    };
    matches!(
        ext.to_ascii_lowercase().as_str(),
        "png" | "jpg" | "jpeg" | "webp" | "gif" | "bmp" | "ico"
    )
}

fn is_text_path(path: &Path) -> bool {
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        return matches!(
            ext.to_ascii_lowercase().as_str(),
            "txt"
                | "md"
                | "markdown"
                | "json"
                | "jsonc"
                | "toml"
                | "yaml"
                | "yml"
                | "xml"
                | "html"
                | "htm"
                | "css"
                | "scss"
                | "less"
                | "js"
                | "jsx"
                | "ts"
                | "tsx"
                | "mjs"
                | "cjs"
                | "rs"
                | "py"
                | "go"
                | "java"
                | "kt"
                | "swift"
                | "c"
                | "h"
                | "cpp"
                | "hpp"
                | "cs"
                | "rb"
                | "php"
                | "sh"
                | "bash"
                | "zsh"
                | "ps1"
                | "bat"
                | "cmd"
                | "sql"
                | "ini"
                | "cfg"
                | "conf"
                | "env"
                | "log"
                | "csv"
                | "tsv"
                | "svg"
                | "svelte"
                | "vue"
                | "astro"
                | "gitignore"
                | "gitattributes"
                | "editorconfig"
        );
    }

    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    matches!(
        name.to_ascii_lowercase().as_str(),
        "readme" | "license" | "changelog" | "makefile" | "dockerfile" | ".gitignore" | ".env"
    )
}
