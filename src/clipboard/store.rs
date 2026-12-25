//! 基于 SQLite（WAL 模式）的高性能剪贴板历史存储层。

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use nsh_core::prelude::SharedString;
use rusqlite::{Connection, OptionalExtension, params};

const PREVIEW_MAX_CHARS: usize = 120;

/// 单条剪贴板历史记录（入库时已预计算单行摘要与统计信息，降低列表渲染开销）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardItem {
    pub id: i64,
    pub content: String,
    pub preview: SharedString,
    pub hash: u64,
    pub byte_len: usize,
    pub char_len: usize,
    pub line_count: usize,
    pub pinned: bool,
    pub updated_at: i64,
}

/// 线程安全的 SQLite 剪贴板存储句柄。
#[derive(Clone)]
pub struct ClipboardStore {
    db_path: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl ClipboardStore {
    /// 打开默认位置的应用剪贴板数据库（WAL 模式）。
    pub fn open_default() -> Result<Self, String> {
        Self::open_path(default_db_path())
    }

    /// 打开指定路径的 SQLite 数据库并初始化高性能 PRAGMA 与索引。
    pub fn open_path(db_path: PathBuf) -> Result<Self, String> {
        if let Some(parent) = db_path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|err| format!("创建剪贴板数据目录失败：{err}"))?;
        }
        let conn =
            Connection::open(&db_path).map_err(|err| format!("打开剪贴板数据库失败：{err}"))?;
        init_schema(&conn)?;
        Ok(Self {
            db_path,
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// 返回当前数据库文件路径。
    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    /// 记录一条纯文本剪贴板内容：
    /// - 空文本或超过 `max_bytes` 直接忽略；
    /// - 通过 `(hash, byte_len)` 索引快速去重，命中则刷新 `updated_at` 置顶；
    /// - 未命中则插入新记录并按 `max_items` 淘汰最旧的非置顶记录。
    pub fn record_text(
        &self,
        text: &str,
        max_items: usize,
        max_bytes: usize,
    ) -> Result<Option<ClipboardItem>, String> {
        let byte_len = text.len();
        if text.trim().is_empty() || byte_len > max_bytes {
            return Ok(None);
        }

        let hash = fnv1a_64(text.as_bytes());
        let hash_sql = hash as i64;
        let now = now_millis();

        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;

        // 先按 hash + byte_len 走索引查找候选，避免大文本全表扫描。
        let existing_id: Option<i64> = {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT id, content FROM clipboard_history WHERE hash = ?1 AND byte_len = ?2",
                )
                .map_err(|err| format!("查询剪贴板去重索引失败：{err}"))?;
            let mut rows = stmt
                .query(params![hash_sql, byte_len as i64])
                .map_err(|err| format!("执行剪贴板去重查询失败：{err}"))?;
            let mut found = None;
            while let Some(row) = rows
                .next()
                .map_err(|err| format!("读取剪贴板去重结果失败：{err}"))?
            {
                let id: i64 = row
                    .get(0)
                    .map_err(|err| format!("读取剪贴板 ID 失败：{err}"))?;
                let content: String = row
                    .get(1)
                    .map_err(|err| format!("读取剪贴板内容失败：{err}"))?;
                if content == text {
                    found = Some(id);
                    break;
                }
            }
            found
        };

        let target_id = if let Some(id) = existing_id {
            conn.execute(
                "UPDATE clipboard_history SET updated_at = ?1 WHERE id = ?2",
                params![now, id],
            )
            .map_err(|err| format!("刷新剪贴板记录时间失败：{err}"))?;
            id
        } else {
            let preview = build_preview(text);
            let char_len = text.chars().count();
            let line_count = text.lines().count().max(1);
            conn.execute(
                "INSERT INTO clipboard_history
                 (content, preview, hash, byte_len, char_len, line_count, pinned, created_at, updated_at)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, 0, ?7, ?7)",
                params![
                    text,
                    preview,
                    hash_sql,
                    byte_len as i64,
                    char_len as i64,
                    line_count as i64,
                    now
                ],
            )
            .map_err(|err| format!("写入剪贴板历史失败：{err}"))?;
            let new_id = conn.last_insert_rowid();
            prune_excess_unpinned(&conn, max_items)?;
            new_id
        };

        let item = query_item_by_id(&conn, target_id)?;
        Ok(item)
    }

    /// 刷新指定记录的更新时间，使其回到同组（置顶/非置顶）顶部。
    pub fn touch_item(&self, id: i64) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        conn.execute(
            "UPDATE clipboard_history SET updated_at = ?1 WHERE id = ?2",
            params![now_millis(), id],
        )
        .map_err(|err| format!("更新剪贴板记录时间失败：{err}"))?;
        Ok(())
    }

    /// 按纯时间倒序（`updated_at DESC, id DESC`）读取最近 `limit` 条记录。
    /// 收藏项不强制置顶到最前，避免挤占刚复制内容的默认首行位置。
    pub fn list_recent(&self, limit: usize) -> Result<Vec<ClipboardItem>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        let mut stmt = conn
            .prepare_cached(
                "SELECT id, content, preview, hash, byte_len, char_len, line_count, pinned, updated_at
                 FROM clipboard_history
                 ORDER BY updated_at DESC, id DESC
                 LIMIT ?1",
            )
            .map_err(|err| format!("准备剪贴板列表查询失败：{err}"))?;
        let rows = stmt
            .query_map(params![limit as i64], map_row)
            .map_err(|err| format!("执行剪贴板列表查询失败：{err}"))?;

        let mut items = Vec::new();
        for row in rows {
            items.push(row.map_err(|err| format!("读取剪贴板记录失败：{err}"))?);
        }
        Ok(items)
    }

    /// 切换指定记录的置顶状态，返回更新后的 `pinned` 值。
    pub fn toggle_pin(&self, id: i64) -> Result<Option<bool>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        let current: Option<i64> = conn
            .query_row(
                "SELECT pinned FROM clipboard_history WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| format!("读取置顶状态失败：{err}"))?;
        let Some(val) = current else {
            return Ok(None);
        };
        let next = val == 0;
        conn.execute(
            "UPDATE clipboard_history SET pinned = ?1 WHERE id = ?2",
            params![i64::from(next), id],
        )
        .map_err(|err| format!("更新置顶状态失败：{err}"))?;
        Ok(Some(next))
    }

    /// 删除单条记录。
    pub fn delete_item(&self, id: i64) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        conn.execute("DELETE FROM clipboard_history WHERE id = ?1", params![id])
            .map_err(|err| format!("删除剪贴板记录失败：{err}"))?;
        Ok(())
    }

    /// 清空历史记录；当 `include_pinned` 为 `false` 时保留置顶项。
    pub fn clear(&self, include_pinned: bool) -> Result<usize, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        let deleted = if include_pinned {
            conn.execute("DELETE FROM clipboard_history", [])
        } else {
            conn.execute("DELETE FROM clipboard_history WHERE pinned = 0", [])
        }
        .map_err(|err| format!("清空剪贴板历史失败：{err}"))?;
        Ok(deleted)
    }

    /// 根据最大保留条数裁剪超出的非置顶记录。
    pub fn prune(&self, max_items: usize) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        prune_excess_unpinned(&conn, max_items)
    }
}

fn init_schema(conn: &Connection) -> Result<(), String> {
    conn.execute_batch(
        "PRAGMA journal_mode = WAL;
         PRAGMA synchronous = NORMAL;
         PRAGMA temp_store = MEMORY;
         PRAGMA mmap_size = 67108864;
         PRAGMA cache_size = -8000;

         CREATE TABLE IF NOT EXISTS clipboard_history (
             id         INTEGER PRIMARY KEY AUTOINCREMENT,
             content    TEXT    NOT NULL,
             preview    TEXT    NOT NULL,
             hash       INTEGER NOT NULL,
             byte_len   INTEGER NOT NULL,
             char_len   INTEGER NOT NULL,
             line_count INTEGER NOT NULL,
             pinned     INTEGER NOT NULL DEFAULT 0,
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL
         );

         CREATE INDEX IF NOT EXISTS idx_clip_sort
             ON clipboard_history(pinned DESC, updated_at DESC);

         CREATE INDEX IF NOT EXISTS idx_clip_hash_len
             ON clipboard_history(hash, byte_len);",
    )
    .map_err(|err| format!("初始化剪贴板数据库表结构失败：{err}"))
}

fn query_item_by_id(conn: &Connection, id: i64) -> Result<Option<ClipboardItem>, String> {
    conn.query_row(
        "SELECT id, content, preview, hash, byte_len, char_len, line_count, pinned, updated_at
         FROM clipboard_history
         WHERE id = ?1",
        params![id],
        map_row,
    )
    .optional()
    .map_err(|err| format!("读取剪贴板记录失败：{err}"))
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClipboardItem> {
    let preview: String = row.get(2)?;
    let hash_sql: i64 = row.get(3)?;
    let byte_len: i64 = row.get(4)?;
    let char_len: i64 = row.get(5)?;
    let line_count: i64 = row.get(6)?;
    let pinned: i64 = row.get(7)?;
    Ok(ClipboardItem {
        id: row.get(0)?,
        content: row.get(1)?,
        preview: SharedString::from(preview),
        hash: hash_sql as u64,
        byte_len: byte_len.max(0) as usize,
        char_len: char_len.max(0) as usize,
        line_count: line_count.max(1) as usize,
        pinned: pinned != 0,
        updated_at: row.get(8)?,
    })
}

fn prune_excess_unpinned(conn: &Connection, max_items: usize) -> Result<(), String> {
    conn.execute(
        "DELETE FROM clipboard_history
         WHERE pinned = 0
           AND id NOT IN (
               SELECT id FROM clipboard_history
               WHERE pinned = 0
               ORDER BY updated_at DESC, id DESC
               LIMIT ?1
           )",
        params![max_items as i64],
    )
    .map_err(|err| format!("裁剪过期剪贴板历史失败：{err}"))?;
    Ok(())
}

/// 生成单行轻量摘要（合并连续空白并限制字符数），避免虚拟列表渲染大文本。
pub fn build_preview(text: &str) -> String {
    let mut out = String::with_capacity(PREVIEW_MAX_CHARS.min(text.len()));
    let mut last_was_space = true;
    let mut count = 0usize;

    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                if count >= PREVIEW_MAX_CHARS {
                    out.push('…');
                    break;
                }
                out.push(' ');
                count += 1;
                last_was_space = true;
            }
            continue;
        }
        if count >= PREVIEW_MAX_CHARS {
            out.push('…');
            break;
        }
        out.push(ch);
        count += 1;
        last_was_space = false;
    }

    if out.ends_with(' ') {
        out.pop();
    }
    out
}

/// 计算稳定的 64 位 FNV-1a 哈希值，用于快速索引去重。
pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}

/// 当前 Unix 毫秒时间戳。
pub fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

/// 解析当前平台默认的应用数据目录。
fn default_db_path() -> PathBuf {
    #[cfg(target_os = "windows")]
    {
        if let Some(base) = std::env::var_os("LOCALAPPDATA") {
            return PathBuf::from(base).join("yuan").join("clipboard.db");
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join("Library")
                .join("Application Support")
                .join("yuan")
                .join("clipboard.db");
        }
    }
    #[cfg(target_os = "linux")]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME") {
            return PathBuf::from(xdg).join("yuan").join("clipboard.db");
        }
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home)
                .join(".local")
                .join("share")
                .join("yuan")
                .join("clipboard.db");
        }
    }
    std::env::temp_dir().join("yuan").join("clipboard.db")
}

/// 格式化相对时间标签（如「刚刚」「3 分钟前」）。
pub fn format_relative_time(updated_at_ms: i64) -> String {
    let delta_secs = ((now_millis() - updated_at_ms) / 1000).max(0);
    if delta_secs < 10 {
        "刚刚".to_owned()
    } else if delta_secs < 60 {
        format!("{delta_secs} 秒前")
    } else if delta_secs < 3600 {
        format!("{} 分钟前", delta_secs / 60)
    } else if delta_secs < 86_400 {
        format!("{} 小时前", delta_secs / 3600)
    } else {
        format!("{} 天前", delta_secs / 86_400)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_db(name: &str) -> PathBuf {
        std::env::temp_dir().join(format!("yuan_clip_test_{name}_{}.db", now_millis()))
    }

    #[test]
    fn deduplicates_pins_and_prunes_unpinned() {
        let path = temp_db("basic");
        let store = ClipboardStore::open_path(path.clone()).expect("open sqlite");

        let a = store.record_text("hello", 2, 1024).unwrap().unwrap();
        let _b = store.record_text("world", 2, 1024).unwrap().unwrap();
        assert_eq!(store.toggle_pin(a.id).unwrap(), Some(true));

        let _c = store.record_text("third", 2, 1024).unwrap().unwrap();
        let _d = store.record_text("fourth", 2, 1024).unwrap().unwrap();
        let items = store.list_recent(20).unwrap();
        // 收藏项不受容量淘汰影响，且列表按纯时间倒序排列（最新复制在最前）。
        assert_eq!(items.len(), 3);
        assert_eq!(items[0].content, "fourth");
        assert!(items.iter().any(|item| item.content == "hello" && item.pinned));

        // 重复记录不新增条数。
        let _ = store.record_text("third", 2, 1024).unwrap();
        assert_eq!(store.list_recent(20).unwrap().len(), 3);

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn preview_collapses_whitespace() {
        assert_eq!(build_preview("  hello\n\t  world  "), "hello world");
    }
}
