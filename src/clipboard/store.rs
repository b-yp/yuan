//! 基于 SQLite（WAL 模式）的高性能剪贴板历史存储层。
//! 大体积附件（如图片）按哈希去重落盘到独立目录，数据库仅存储轻量元信息与路径。

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use nsh_core::prelude::SharedString;
use rusqlite::{Connection, OptionalExtension, params};

const PREVIEW_MAX_CHARS: usize = 120;

/// 剪贴板记录类型。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ClipboardKind {
    #[default]
    Text,
    Image,
    Files,
}

impl ClipboardKind {
    #[allow(dead_code)]
    pub const fn as_tag(self) -> &'static str {
        match self {
            ClipboardKind::Text => "text",
            ClipboardKind::Image => "image",
            ClipboardKind::Files => "files",
        }
    }

    pub fn from_tag(tag: &str) -> Self {
        match tag {
            "image" => ClipboardKind::Image,
            "files" => ClipboardKind::Files,
            _ => ClipboardKind::Text,
        }
    }
}

/// 单条剪贴板历史轻量记录（列表查询不加载大体积 `content`，预览与回写时按 `id` 懒加载）。
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ClipboardItem {
    pub id: i64,
    pub kind: ClipboardKind,
    pub content: String,
    pub preview: SharedString,
    pub preview_lower: String,
    pub asset_path: Option<String>,
    pub width: u32,
    pub height: u32,
    pub meta: String,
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
    assets_dir: PathBuf,
    conn: Arc<Mutex<Connection>>,
}

impl ClipboardStore {
    /// 打开默认位置的应用剪贴板数据库（WAL 模式）。
    pub fn open_default() -> Result<Self, String> {
        Self::open_path(default_db_path())
    }

    /// 打开指定路径的 SQLite 数据库并初始化高性能 PRAGMA、表结构与兼容迁移。
    pub fn open_path(db_path: PathBuf) -> Result<Self, String> {
        let parent = db_path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| PathBuf::from("."));
        std::fs::create_dir_all(&parent)
            .map_err(|err| format!("创建剪贴板数据目录失败：{err}"))?;

        let assets_dir = parent.join("clipboard_assets");
        std::fs::create_dir_all(&assets_dir)
            .map_err(|err| format!("创建剪贴板附件目录失败：{err}"))?;

        let conn =
            Connection::open(&db_path).map_err(|err| format!("打开剪贴板数据库失败：{err}"))?;
        init_schema(&conn)?;
        migrate_schema(&conn)?;

        Ok(Self {
            db_path,
            assets_dir,
            conn: Arc::new(Mutex::new(conn)),
        })
    }

    /// 返回当前数据库文件路径。
    pub fn db_path(&self) -> &Path {
        &self.db_path
    }

    /// 返回附件目录路径。
    pub fn assets_dir(&self) -> &Path {
        &self.assets_dir
    }

    /// 记录一条纯文本剪贴板内容：
    /// - 空文本或超过 `max_bytes` 直接忽略；
    /// - 通过 `(hash, byte_len)` 索引快速去重，命中则刷新 `updated_at`；
    /// - 未命中则插入新记录并按 `max_items` 淘汰最旧的非收藏记录。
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

        let existing_id: Option<i64> = {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT id, content FROM clipboard_history
                     WHERE kind = 'text' AND hash = ?1 AND byte_len = ?2",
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
                 (kind, content, preview, asset_path, width, height, meta, hash, byte_len, char_len, line_count, pinned, created_at, updated_at)
                 VALUES ('text', ?1, ?2, NULL, 0, 0, '', ?3, ?4, ?5, ?6, 0, ?7, ?7)",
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
            let removed_assets = prune_excess_unpinned(&conn, max_items)?;
            cleanup_orphan_assets(&conn, &removed_assets);
            new_id
        };

        query_item_by_id(&conn, target_id)
    }

    /// 记录一张剪贴板图片：按 `(hash, byte_len)` 去重并落盘到独立附件目录。
    pub fn record_image(
        &self,
        bytes: &[u8],
        ext: &str,
        width: u32,
        height: u32,
        max_items: usize,
        max_bytes: usize,
    ) -> Result<Option<ClipboardItem>, String> {
        let byte_len = bytes.len();
        if byte_len == 0 || byte_len > max_bytes {
            return Ok(None);
        }

        let hash = fnv1a_64(bytes);
        let hash_sql = hash as i64;
        let now = now_millis();
        let file_name = format!("{hash:016x}_{byte_len}.{ext}");
        let file_path = self.assets_dir.join(&file_name);
        let asset_path_str = file_path.to_string_lossy().into_owned();

        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;

        let existing_id: Option<i64> = conn
            .query_row(
                "SELECT id FROM clipboard_history
                 WHERE kind = 'image' AND hash = ?1 AND byte_len = ?2
                 LIMIT 1",
                params![hash_sql, byte_len as i64],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| format!("查询图片去重索引失败：{err}"))?;

        let target_id = if let Some(id) = existing_id {
            if !file_path.exists() {
                std::fs::write(&file_path, bytes)
                    .map_err(|err| format!("恢复剪贴板图片文件失败：{err}"))?;
            }
            conn.execute(
                "UPDATE clipboard_history SET updated_at = ?1, asset_path = ?2 WHERE id = ?3",
                params![now, asset_path_str, id],
            )
            .map_err(|err| format!("刷新图片记录时间失败：{err}"))?;
            id
        } else {
            if !file_path.exists() {
                std::fs::write(&file_path, bytes)
                    .map_err(|err| format!("保存剪贴板图片文件失败：{err}"))?;
            }
            let preview = if width > 0 && height > 0 {
                format!("图片 {width}×{height}")
            } else {
                "图片".to_owned()
            };
            conn.execute(
                "INSERT INTO clipboard_history
                 (kind, content, preview, asset_path, width, height, meta, hash, byte_len, char_len, line_count, pinned, created_at, updated_at)
                 VALUES ('image', '', ?1, ?2, ?3, ?4, ?5, ?6, ?7, 0, 1, 0, ?8, ?8)",
                params![
                    preview,
                    asset_path_str,
                    i64::from(width),
                    i64::from(height),
                    ext,
                    hash_sql,
                    byte_len as i64,
                    now
                ],
            )
            .map_err(|err| format!("写入图片历史失败：{err}"))?;
            let new_id = conn.last_insert_rowid();
            let removed_assets = prune_excess_unpinned(&conn, max_items)?;
            cleanup_orphan_assets(&conn, &removed_assets);
            new_id
        };

        query_item_by_id(&conn, target_id)
    }

    /// 记录文件/文件夹路径引用列表（不复制原文件，仅保存 `\n` 分隔路径）。
    pub fn record_files(
        &self,
        paths: &[String],
        max_items: usize,
    ) -> Result<Option<ClipboardItem>, String> {
        let cleaned: Vec<&str> = paths
            .iter()
            .map(|p| p.trim())
            .filter(|p| !p.is_empty())
            .collect();
        if cleaned.is_empty() {
            return Ok(None);
        }

        let content = cleaned.join("\n");
        let byte_len = content.len();
        let hash = fnv1a_64(content.as_bytes());
        let hash_sql = hash as i64;
        let now = now_millis();

        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;

        let existing_id: Option<i64> = {
            let mut stmt = conn
                .prepare_cached(
                    "SELECT id, content FROM clipboard_history
                     WHERE kind = 'files' AND hash = ?1 AND byte_len = ?2",
                )
                .map_err(|err| format!("查询文件去重索引失败：{err}"))?;
            let mut rows = stmt
                .query(params![hash_sql, byte_len as i64])
                .map_err(|err| format!("执行文件去重查询失败：{err}"))?;
            let mut found = None;
            while let Some(row) = rows
                .next()
                .map_err(|err| format!("读取文件去重结果失败：{err}"))?
            {
                let id: i64 = row
                    .get(0)
                    .map_err(|err| format!("读取记录 ID 失败：{err}"))?;
                let existing_content: String = row
                    .get(1)
                    .map_err(|err| format!("读取文件路径内容失败：{err}"))?;
                if existing_content == content {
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
            .map_err(|err| format!("刷新文件记录时间失败：{err}"))?;
            id
        } else {
            let first_name = file_display_name(cleaned[0]);
            let preview = if cleaned.len() == 1 {
                first_name
            } else {
                format!("{first_name} 等 {} 项", cleaned.len())
            };
            let line_count = cleaned.len();
            let meta = if line_count == 1 && Path::new(cleaned[0]).is_dir() {
                "folder".to_owned()
            } else {
                "file".to_owned()
            };
            conn.execute(
                "INSERT INTO clipboard_history
                 (kind, content, preview, asset_path, width, height, meta, hash, byte_len, char_len, line_count, pinned, created_at, updated_at)
                 VALUES ('files', ?1, ?2, NULL, 0, 0, ?3, ?4, ?5, 0, ?6, 0, ?7, ?7)",
                params![
                    content,
                    preview,
                    meta,
                    hash_sql,
                    byte_len as i64,
                    line_count as i64,
                    now
                ],
            )
            .map_err(|err| format!("写入文件历史失败：{err}"))?;
            let new_id = conn.last_insert_rowid();
            let removed_assets = prune_excess_unpinned(&conn, max_items)?;
            cleanup_orphan_assets(&conn, &removed_assets);
            new_id
        };

        query_item_by_id(&conn, target_id)
    }

    /// 刷新指定记录的更新时间，使其回到时间序顶部。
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

    /// 按纯时间倒序（`updated_at DESC, id DESC`）读取最近 `limit` 条轻量记录。
    /// 不查询大体积 `content` 列，降低内存占用与全量刷新开销。
    pub fn list_recent(&self, limit: usize) -> Result<Vec<ClipboardItem>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        let mut stmt = conn
            .prepare_cached(
                "SELECT id, kind, '' AS content, preview, asset_path, width, height, meta,
                        hash, byte_len, char_len, line_count, pinned, updated_at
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

    /// 按主键懒加载单条记录的完整纯文本内容（用于预览区展示与写回剪贴板）。
    pub fn get_content(&self, id: i64) -> Result<Option<String>, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        conn.query_row(
            "SELECT content FROM clipboard_history WHERE id = ?1",
            params![id],
            |row| row.get(0),
        )
        .optional()
        .map_err(|err| format!("读取剪贴板正文失败：{err}"))
    }

    /// 切换指定记录的收藏状态，返回更新后的 `pinned` 值。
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
            .map_err(|err| format!("读取收藏状态失败：{err}"))?;
        let Some(val) = current else {
            return Ok(None);
        };
        let next = val == 0;
        conn.execute(
            "UPDATE clipboard_history SET pinned = ?1 WHERE id = ?2",
            params![i64::from(next), id],
        )
        .map_err(|err| format!("更新收藏状态失败：{err}"))?;
        Ok(Some(next))
    }

    /// 删除单条记录，并在无其他记录引用时同步清理附件文件。
    pub fn delete_item(&self, id: i64) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        let asset_path: Option<String> = conn
            .query_row(
                "SELECT asset_path FROM clipboard_history WHERE id = ?1",
                params![id],
                |row| row.get(0),
            )
            .optional()
            .map_err(|err| format!("查询待删除附件路径失败：{err}"))?
            .flatten();

        conn.execute("DELETE FROM clipboard_history WHERE id = ?1", params![id])
            .map_err(|err| format!("删除剪贴板记录失败：{err}"))?;

        if let Some(path) = asset_path {
            cleanup_orphan_assets(&conn, &[path]);
        }
        Ok(())
    }

    /// 清空历史记录；当 `include_pinned` 为 `false` 时保留收藏项。
    pub fn clear(&self, include_pinned: bool) -> Result<usize, String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        let asset_paths = if include_pinned {
            collect_asset_paths(&conn, "SELECT asset_path FROM clipboard_history WHERE asset_path IS NOT NULL")?
        } else {
            collect_asset_paths(&conn, "SELECT asset_path FROM clipboard_history WHERE pinned = 0 AND asset_path IS NOT NULL")?
        };

        let deleted = if include_pinned {
            conn.execute("DELETE FROM clipboard_history", [])
        } else {
            conn.execute("DELETE FROM clipboard_history WHERE pinned = 0", [])
        }
        .map_err(|err| format!("清空剪贴板历史失败：{err}"))?;

        cleanup_orphan_assets(&conn, &asset_paths);
        Ok(deleted)
    }

    /// 根据最大保留条数裁剪超出的非收藏记录并清理无引用附件。
    pub fn prune(&self, max_items: usize) -> Result<(), String> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| "剪贴板数据库锁异常".to_owned())?;
        let removed_assets = prune_excess_unpinned(&conn, max_items)?;
        cleanup_orphan_assets(&conn, &removed_assets);
        Ok(())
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
             kind       TEXT    NOT NULL DEFAULT 'text',
             content    TEXT    NOT NULL,
             preview    TEXT    NOT NULL,
             asset_path TEXT,
             width      INTEGER NOT NULL DEFAULT 0,
             height     INTEGER NOT NULL DEFAULT 0,
             meta       TEXT    NOT NULL DEFAULT '',
             hash       INTEGER NOT NULL,
             byte_len   INTEGER NOT NULL,
             char_len   INTEGER NOT NULL,
             line_count INTEGER NOT NULL,
             pinned     INTEGER NOT NULL DEFAULT 0,
             created_at INTEGER NOT NULL,
             updated_at INTEGER NOT NULL
         );

         CREATE INDEX IF NOT EXISTS idx_clip_time_id
             ON clipboard_history(updated_at DESC, id DESC);

         CREATE INDEX IF NOT EXISTS idx_clip_hash_len
             ON clipboard_history(hash, byte_len);",
    )
    .map_err(|err| format!("初始化剪贴板数据库表结构失败：{err}"))
}

/// 为旧版纯文本数据库幂等补齐附件相关列。
fn migrate_schema(conn: &Connection) -> Result<(), String> {
    let existing_cols = {
        let mut stmt = conn
            .prepare("PRAGMA table_info(clipboard_history)")
            .map_err(|err| format!("读取表结构信息失败：{err}"))?;
        let mut rows = stmt
            .query([])
            .map_err(|err| format!("查询表结构信息失败：{err}"))?;
        let mut cols = HashSet::new();
        while let Some(row) = rows
            .next()
            .map_err(|err| format!("解析表结构列失败：{err}"))?
        {
            let name: String = row
                .get(1)
                .map_err(|err| format!("读取列名失败：{err}"))?;
            cols.insert(name);
        }
        cols
    };

    let migrations = [
        (
            "kind",
            "ALTER TABLE clipboard_history ADD COLUMN kind TEXT NOT NULL DEFAULT 'text'",
        ),
        (
            "asset_path",
            "ALTER TABLE clipboard_history ADD COLUMN asset_path TEXT",
        ),
        (
            "width",
            "ALTER TABLE clipboard_history ADD COLUMN width INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "height",
            "ALTER TABLE clipboard_history ADD COLUMN height INTEGER NOT NULL DEFAULT 0",
        ),
        (
            "meta",
            "ALTER TABLE clipboard_history ADD COLUMN meta TEXT NOT NULL DEFAULT ''",
        ),
    ];

    for (col, sql) in migrations {
        if !existing_cols.contains(col) {
            conn.execute(sql, [])
                .map_err(|err| format!("迁移剪贴板表列 `{col}` 失败：{err}"))?;
        }
    }

    // 确保纯时间倒序覆盖索引存在，并清理旧版不再匹配的排序索引。
    conn.execute_batch(
        "DROP INDEX IF EXISTS idx_clip_sort;
         CREATE INDEX IF NOT EXISTS idx_clip_time_id
             ON clipboard_history(updated_at DESC, id DESC);",
    )
    .map_err(|err| format!("更新剪贴板排序索引失败：{err}"))?;
    Ok(())
}

fn query_item_by_id(conn: &Connection, id: i64) -> Result<Option<ClipboardItem>, String> {
    conn.query_row(
        "SELECT id, kind, content, preview, asset_path, width, height, meta,
                hash, byte_len, char_len, line_count, pinned, updated_at
         FROM clipboard_history
         WHERE id = ?1",
        params![id],
        map_row,
    )
    .optional()
    .map_err(|err| format!("读取剪贴板记录失败：{err}"))
}

fn map_row(row: &rusqlite::Row<'_>) -> rusqlite::Result<ClipboardItem> {
    let kind_raw: String = row.get(1)?;
    let preview: String = row.get(3)?;
    let preview_lower = preview.to_lowercase();
    let asset_path: Option<String> = row.get(4)?;
    let width: i64 = row.get(5)?;
    let height: i64 = row.get(6)?;
    let meta: String = row.get(7)?;
    let hash_sql: i64 = row.get(8)?;
    let byte_len: i64 = row.get(9)?;
    let char_len: i64 = row.get(10)?;
    let line_count: i64 = row.get(11)?;
    let pinned: i64 = row.get(12)?;
    Ok(ClipboardItem {
        id: row.get(0)?,
        kind: ClipboardKind::from_tag(&kind_raw),
        content: row.get(2)?,
        preview: SharedString::from(preview),
        preview_lower,
        asset_path,
        width: width.max(0) as u32,
        height: height.max(0) as u32,
        meta,
        hash: hash_sql as u64,
        byte_len: byte_len.max(0) as usize,
        char_len: char_len.max(0) as usize,
        line_count: line_count.max(1) as usize,
        pinned: pinned != 0,
        updated_at: row.get(13)?,
    })
}

fn collect_asset_paths(conn: &Connection, sql: &str) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(sql)
        .map_err(|err| format!("查询附件路径失败：{err}"))?;
    let rows = stmt
        .query_map([], |row| row.get::<_, String>(0))
        .map_err(|err| format!("执行附件路径查询失败：{err}"))?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row.map_err(|err| format!("读取附件路径失败：{err}"))?);
    }
    Ok(out)
}

fn prune_excess_unpinned(conn: &Connection, max_items: usize) -> Result<Vec<String>, String> {
    let mut stmt = conn
        .prepare(
            "SELECT asset_path FROM clipboard_history
             WHERE pinned = 0
               AND asset_path IS NOT NULL
               AND id NOT IN (
                   SELECT id FROM clipboard_history
                   WHERE pinned = 0
                   ORDER BY updated_at DESC, id DESC
                   LIMIT ?1
               )",
        )
        .map_err(|err| format!("查询待淘汰附件失败：{err}"))?;
    let rows = stmt
        .query_map(params![max_items as i64], |row| row.get::<_, String>(0))
        .map_err(|err| format!("执行待淘汰附件查询失败：{err}"))?;
    let mut removed_assets = Vec::new();
    for row in rows {
        removed_assets.push(row.map_err(|err| format!("读取待淘汰附件路径失败：{err}"))?);
    }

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
    Ok(removed_assets)
}

fn cleanup_orphan_assets(conn: &Connection, candidates: &[String]) {
    for path in candidates {
        let ref_count: i64 = conn
            .query_row(
                "SELECT COUNT(1) FROM clipboard_history WHERE asset_path = ?1",
                params![path],
                |row| row.get(0),
            )
            .unwrap_or(1);
        if ref_count == 0 {
            let _ = std::fs::remove_file(path);
        }
    }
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

/// 从完整路径提取可读的文件名或文件夹名（兼容 Windows 与 POSIX 分隔符）。
pub fn file_display_name(path: &str) -> String {
    let trimmed = path.trim_end_matches(['\\', '/']);
    trimmed
        .rsplit(['\\', '/'])
        .next()
        .filter(|n| !n.is_empty())
        .map(str::to_owned)
        .unwrap_or_else(|| path.to_owned())
}

/// 格式化文件大小（B / KB / MB）。
pub fn format_byte_size(bytes: usize) -> String {
    if bytes < 1024 {
        format!("{bytes} B")
    } else if bytes < 1024 * 1024 {
        format!("{:.1} KB", bytes as f64 / 1024.0)
    } else {
        format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
    }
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
        assert_eq!(items[0].preview.as_ref(), "fourth");
        assert!(items.iter().any(|item| item.preview.as_ref() == "hello" && item.pinned));
        // 正文按 ID 懒加载。
        assert_eq!(store.get_content(a.id).unwrap().as_deref(), Some("hello"));

        // 重复记录不新增条数。
        let _ = store.record_text("third", 2, 1024).unwrap();
        assert_eq!(store.list_recent(20).unwrap().len(), 3);

        let _ = std::fs::remove_file(path);
    }

    #[test]
    fn stores_deduplicates_and_cleans_image_assets() {
        let dir = std::env::temp_dir().join(format!("yuan_clip_img_test_{}", now_millis()));
        let path = dir.join("clipboard.db");
        let store = ClipboardStore::open_path(path).expect("open sqlite");

        let fake_png = b"\x89PNG\r\n\x1a\n\x00\x00\x00\x0dIHDR\x00\x00\x00\x10\x00\x00\x00\x08";
        let item1 = store
            .record_image(fake_png, "png", 16, 8, 10, 1024 * 1024)
            .unwrap()
            .unwrap();
        let asset_path = PathBuf::from(item1.asset_path.clone().unwrap());
        assert!(asset_path.exists());

        // 重复图片去重复用同一个文件。
        let item2 = store
            .record_image(fake_png, "png", 16, 8, 10, 1024 * 1024)
            .unwrap()
            .unwrap();
        assert_eq!(item1.id, item2.id);

        // 删除后同步清理无引用图片文件。
        store.delete_item(item1.id).unwrap();
        assert!(!asset_path.exists());

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn stores_and_deduplicates_file_entries() {
        let dir = std::env::temp_dir().join(format!("yuan_clip_files_test_{}", now_millis()));
        let path = dir.join("clipboard.db");
        let store = ClipboardStore::open_path(path).expect("open sqlite");

        let files = vec![
            r"C:\docs\a.txt".to_owned(),
            r"C:\docs\b.pdf".to_owned(),
        ];
        let item1 = store.record_files(&files, 10).unwrap().unwrap();
        assert_eq!(item1.kind, ClipboardKind::Files);
        assert_eq!(item1.line_count, 2);
        assert_eq!(item1.preview.as_ref(), "a.txt 等 2 项");

        // 相同路径列表去重。
        let item2 = store.record_files(&files, 10).unwrap().unwrap();
        assert_eq!(item1.id, item2.id);
        assert_eq!(
            store.get_content(item1.id).unwrap().as_deref(),
            Some("C:\\docs\\a.txt\nC:\\docs\\b.pdf")
        );

        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn preview_collapses_whitespace() {
        assert_eq!(build_preview("  hello\n\t  world  "), "hello world");
    }
}
