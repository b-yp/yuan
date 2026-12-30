//! 应用内静默更新与手动更新管理（基于 `nsh-updater`）。
//!
//! - 打包版应用启动后会延迟检查 GitHub Releases 的 `latest.json` 与签名 `latest.json.sig`。
//! - 「自动更新」开启时，发现新版本会自动静默下载并校验，就绪后仅提示重启。
//! - 「自动更新」关闭时，仅提示发现新版本，由用户在「关于」页或提示条手动触发下载与重启。
//! - 开发环境（缺少 `assets/nsh-updater.json`）下自动检查静默跳过，不打扰开发。

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU8, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;

use nsh_core::prelude::*;
use nsh_core::storage::Storage;
use nsh_updater::install::Installation;
use nsh_updater::{Available, CONFIG_ASSET, Config, Download};

const STORAGE_KEY_AUTO_UPDATE: &str = "auto_update";
const INITIAL_CHECK_DELAY: Duration = Duration::from_secs(10);
const PERIODIC_CHECK_INTERVAL: Duration = Duration::from_secs(6 * 60 * 60);
const DOWNLOAD_CHUNK_SIZE: usize = 64 * 1024;

/// 暂存的待安装更新信息（检查成功后供手动下载/安装复用）。
struct PendingUpdate {
    available: Available,
    installation: Option<Installation>,
    archive_path: Option<PathBuf>,
}

fn pending_slot() -> &'static Arc<Mutex<Option<PendingUpdate>>> {
    static SLOT: OnceLock<Arc<Mutex<Option<PendingUpdate>>>> = OnceLock::new();
    SLOT.get_or_init(|| Arc::new(Mutex::new(None)))
}

/// 当前更新状态机。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdatePhase {
    /// 尚未检查更新。
    Idle,
    /// 正在检查更新。
    Checking,
    /// 已是最新版本。
    UpToDate,
    /// 发现新版本，等待用户决定是否下载。
    Available {
        version: String,
        notes: Option<String>,
    },
    /// 正在下载并校验更新包（0..=100）。
    Downloading { version: String, progress: u8 },
    /// 已下载并校验完成，可立即重启安装。
    Ready {
        version: String,
        notes: Option<String>,
    },
    /// 检查、下载或安装失败。
    Failed { message: String },
}

impl UpdatePhase {
    /// 是否需要在启动器底部状态栏或侧边栏显示轻提示徽标。
    pub fn has_badge(&self) -> bool {
        matches!(
            self,
            UpdatePhase::Available { .. }
                | UpdatePhase::Downloading { .. }
                | UpdatePhase::Ready { .. }
        )
    }

    /// 启动器底部状态栏的简短徽标文案。
    pub fn badge_label(&self) -> Option<SharedString> {
        match self {
            UpdatePhase::Available { version, .. } => {
                Some(SharedString::from(format!("新版本 v{version}")))
            }
            UpdatePhase::Downloading { progress, .. } => {
                Some(SharedString::from(format!("正在下载 {progress}%")))
            }
            UpdatePhase::Ready { .. } => Some(SharedString::from("更新就绪")),
            _ => None,
        }
    }

    /// 是否已下载就绪（可切换为成功强调色）。
    pub fn is_ready(&self) -> bool {
        matches!(self, UpdatePhase::Ready { .. })
    }
}

/// 更新系统的共享响应式状态。
#[derive(Clone, Copy)]
pub struct UpdateState {
    pub auto_update: Signal<bool>,
    pub phase: Signal<UpdatePhase>,
    /// 用户在当前会话关闭右下角胶囊提示后，避免重复弹出。
    pub notice_dismissed: Signal<bool>,
}

impl UpdateState {
    /// 初始化更新状态，从本地持久化读取「自动更新」开关（默认开启）。
    pub fn new() -> Self {
        Self {
            auto_update: signal(load_auto_update()),
            phase: signal(UpdatePhase::Idle),
            notice_dismissed: signal(false),
        }
    }
}

impl Default for UpdateState {
    fn default() -> Self {
        Self::new()
    }
}

/// 读取「自动更新」设置（默认为开启）。
pub fn load_auto_update() -> bool {
    Storage::get_item(STORAGE_KEY_AUTO_UPDATE).as_deref() != Some("0")
}

/// 保存「自动更新」设置；若从关闭切到开启且已有待下载版本，则自动开始后台下载。
pub fn set_auto_update(state: UpdateState, enabled: bool) {
    state.auto_update.set(enabled);
    let _ = Storage::set_item(STORAGE_KEY_AUTO_UPDATE, if enabled { "1" } else { "0" });

    if enabled && matches!(state.phase.get_untracked(), UpdatePhase::Available { .. }) {
        start_download(state);
    }
}

/// 关闭当前会话的右下角胶囊提示条。
pub fn dismiss_notice(state: UpdateState) {
    state.notice_dismissed.set(true);
}

/// 启动后台延迟检查与定时检查任务。
pub fn start_background_checks(state: UpdateState) {
    #[cfg(not(target_arch = "wasm32"))]
    spawn(async move {
        let _ = blocking(|| std::thread::sleep(INITIAL_CHECK_DELAY)).await;
        loop {
            check_for_update(state, false);
            let _ = blocking(|| std::thread::sleep(PERIODIC_CHECK_INTERVAL)).await;
        }
    });
}

/// 检查更新。`manual = true` 时在开发环境或失败状态下会显示明确提示。
pub fn check_for_update(state: UpdateState, manual: bool) {
    if matches!(
        state.phase.get_untracked(),
        UpdatePhase::Checking | UpdatePhase::Downloading { .. }
    ) {
        return;
    }

    if manual {
        state.phase.set(UpdatePhase::Checking);
    }

    #[cfg(not(target_arch = "wasm32"))]
    spawn(async move {
        let result = blocking(fetch_update_manifest).await;
        match result {
            Ok(Ok(Some((available, installation)))) => {
                let version = available.version.clone();
                let notes = available.notes.clone();
                let can_install = installation
                    .as_ref()
                    .is_some_and(Installation::can_install);

                if let Ok(mut guard) = pending_slot().lock() {
                    *guard = Some(PendingUpdate {
                        available,
                        installation,
                        archive_path: None,
                    });
                }

                state.notice_dismissed.set(false);
                if state.auto_update.get_untracked() && can_install {
                    state.phase.set(UpdatePhase::Downloading {
                        version,
                        progress: 0,
                    });
                    start_download(state);
                } else {
                    state.phase.set(UpdatePhase::Available { version, notes });
                }
            }
            Ok(Ok(None)) => {
                if manual || !matches!(state.phase.get_untracked(), UpdatePhase::Ready { .. }) {
                    state.phase.set(UpdatePhase::UpToDate);
                }
            }
            Ok(Err(CheckError::NotPackaged)) => {
                if manual {
                    state.phase.set(UpdatePhase::Failed {
                        message: "当前为开发环境，暂不支持应用内更新".to_owned(),
                    });
                }
            }
            Ok(Err(CheckError::Message(message))) => {
                if manual {
                    state.phase.set(UpdatePhase::Failed { message });
                } else {
                    eprintln!("[updater] auto update check failed: {message}");
                }
            }
            Err(err) => {
                if manual {
                    state.phase.set(UpdatePhase::Failed {
                        message: format!("检查更新失败：{err}"),
                    });
                }
            }
        }
    });
}

/// 开始下载当前已发现的新版本更新包并校验 SHA-256。
pub fn start_download(state: UpdateState) {
    let snapshot = match pending_slot().lock() {
        Ok(guard) => guard
            .as_ref()
            .map(|p| (p.available.clone(), p.installation.is_some())),
        Err(_) => None,
    };

    let Some((available, has_installation)) = snapshot else {
        return;
    };

    if !has_installation {
        // 无法原位替换时，直接用系统浏览器打开下载地址
        open_external_url(&available.url);
        return;
    }

    let Some(expected_sha256) = available.sha256.clone() else {
        open_external_url(&available.url);
        return;
    };

    let version = available.version.clone();
    let notes = available.notes.clone();
    let url = available.url.clone();
    let expected_size = available.size;

    state.phase.set(UpdatePhase::Downloading {
        version: version.clone(),
        progress: 0,
    });

    #[cfg(not(target_arch = "wasm32"))]
    spawn(async move {
        let progress_pct = Arc::new(AtomicU8::new(0));
        let done = Arc::new(AtomicBool::new(false));

        // 在主线程异步循环中定期将后台进度原子值同步到响应式 Signal
        let progress_reader = Arc::clone(&progress_pct);
        let done_reader = Arc::clone(&done);
        let version_for_ui = version.clone();
        let phase_signal = state.phase;
        spawn(async move {
            let mut last = 0u8;
            while !done_reader.load(Ordering::Relaxed) {
                let _ = blocking(|| std::thread::sleep(Duration::from_millis(150))).await;
                if done_reader.load(Ordering::Relaxed) {
                    break;
                }
                let pct = progress_reader.load(Ordering::Relaxed);
                if pct != last {
                    last = pct;
                    phase_signal.set(UpdatePhase::Downloading {
                        version: version_for_ui.clone(),
                        progress: pct,
                    });
                }
            }
        });

        let version_for_task = version.clone();
        let progress_writer = Arc::clone(&progress_pct);
        let result = blocking(move || {
            download_and_verify(
                &url,
                &version_for_task,
                &expected_sha256,
                expected_size,
                move |pct| {
                    progress_writer.store(pct, Ordering::Relaxed);
                },
            )
        })
        .await;
        done.store(true, Ordering::Relaxed);

        match result {
            Ok(Ok(archive_path)) => {
                if let Ok(mut guard) = pending_slot().lock()
                    && let Some(pending) = guard.as_mut()
                {
                    pending.archive_path = Some(archive_path);
                }
                state.notice_dismissed.set(false);
                state.phase.set(UpdatePhase::Ready { version, notes });
            }
            Ok(Err(message)) => {
                state.phase.set(UpdatePhase::Failed { message });
            }
            Err(err) => {
                state.phase.set(UpdatePhase::Failed {
                    message: format!("下载更新失败：{err}"),
                });
            }
        }
    });
}

/// 原位安装已下载的更新包并重启应用。
pub fn install_and_restart(state: UpdateState) {
    let payload = match pending_slot().lock() {
        Ok(guard) => guard.as_ref().and_then(|p| {
            let installation = p.installation.clone()?;
            let archive_path = p.archive_path.clone()?;
            Some((installation, archive_path))
        }),
        Err(_) => None,
    };

    let Some((installation, archive_path)) = payload else {
        // 如果还没下载，转去下载；否则提示重新检查
        if matches!(state.phase.get_untracked(), UpdatePhase::Available { .. }) {
            start_download(state);
        } else {
            check_for_update(state, true);
        }
        return;
    };

    #[cfg(not(target_arch = "wasm32"))]
    spawn(async move {
        let result = blocking(move || {
            installation
                .install(&archive_path)
                .map_err(|e| format!("安装更新失败：{e}"))?;
            let _ = fs::remove_file(&archive_path);
            Ok::<(), String>(())
        })
        .await;

        match result {
            Ok(Ok(())) => {
                nsh_core::element::desktop::restart();
            }
            Ok(Err(message)) => {
                state.phase.set(UpdatePhase::Failed { message });
            }
            Err(err) => {
                state.phase.set(UpdatePhase::Failed {
                    message: format!("安装更新失败：{err}"),
                });
            }
        }
    });
}

fn open_external_url(url: &str) {
    #[cfg(target_os = "windows")]
    {
        let _ = std::process::Command::new("explorer").arg(url).spawn();
    }
    #[cfg(target_os = "macos")]
    {
        let _ = std::process::Command::new("open").arg(url).spawn();
    }
    #[cfg(target_os = "linux")]
    {
        let _ = std::process::Command::new("xdg-open").arg(url).spawn();
    }
}

enum CheckError {
    NotPackaged,
    Message(String),
}

/// 查找打包产物中的 `nsh/assets/nsh-updater.json`（与 `nsh-updater::install::resources` 路径一致）。
fn load_packaged_config() -> Option<(Vec<u8>, Config)> {
    let exe = std::env::current_exe().ok()?;
    let exe_dir = exe.parent()?;

    let candidates = if cfg!(target_os = "macos") {
        // macOS: <App>.app/Contents/Resources/nsh/assets/nsh-updater.json
        vec![
            exe_dir.parent().map(|contents| {
                contents
                    .join("Resources")
                    .join("nsh")
                    .join("assets")
                    .join(CONFIG_ASSET)
            }),
            exe_dir
                .parent()
                .map(|contents| contents.join("Resources").join("assets").join(CONFIG_ASSET)),
            Some(exe_dir.join("nsh").join("assets").join(CONFIG_ASSET)),
        ]
    } else {
        // Windows / Linux: <AppDir>/nsh/assets/nsh-updater.json
        vec![
            Some(exe_dir.join("nsh").join("assets").join(CONFIG_ASSET)),
            Some(exe_dir.join("assets").join(CONFIG_ASSET)),
        ]
    };

    for path in candidates.into_iter().flatten() {
        if let Ok(bytes) = fs::read(&path)
            && let Ok(config) = Config::parse(&bytes)
        {
            return Some((bytes, config));
        }
    }
    None
}

fn fetch_update_manifest() -> Result<Option<(Available, Option<Installation>)>, CheckError> {
    let Some((config_bytes, config)) = load_packaged_config() else {
        return Err(CheckError::NotPackaged);
    };

    let manifest_url = config.manifest_url();
    if manifest_url.is_empty() {
        return Err(CheckError::Message("未配置更新源地址".to_owned()));
    }

    let manifest_bytes = http_get_bytes(&manifest_url)?;
    let sig_bytes = if let Some(sig_url) = config.signature_url() {
        Some(http_get_bytes(&sig_url)?)
    } else {
        None
    };

    let available = config
        .check(
            &manifest_bytes,
            sig_bytes.as_deref(),
            &nsh_updater::platform(),
        )
        .map_err(|e| CheckError::Message(format!("校验更新清单失败：{e}")))?;

    Ok(available.map(|avail| {
        let installation = Installation::current(&config.id, &config_bytes);
        (avail, installation)
    }))
}

fn http_get_bytes(url: &str) -> Result<Vec<u8>, CheckError> {
    let response = ureq::get(url)
        .header("User-Agent", concat!("yuan/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| CheckError::Message(format!("请求更新信息失败：{e}")))?;

    let mut body = Vec::new();
    response
        .into_body()
        .into_reader()
        .read_to_end(&mut body)
        .map_err(|e| CheckError::Message(format!("读取更新响应失败：{e}")))?;
    Ok(body)
}

fn download_and_verify(
    url: &str,
    version: &str,
    expected_sha256: &str,
    expected_size: Option<u64>,
    mut on_progress: impl FnMut(u8),
) -> Result<PathBuf, String> {
    let ext = if cfg!(target_os = "windows") {
        "zip"
    } else {
        "tar.gz"
    };
    let archive_path = std::env::temp_dir().join(format!("yuan-update-{version}.{ext}"));

    let response = ureq::get(url)
        .header("User-Agent", concat!("yuan/", env!("CARGO_PKG_VERSION")))
        .call()
        .map_err(|e| format!("下载更新包失败：{e}"))?;

    let total = expected_size.or_else(|| {
        response
            .headers()
            .get("content-length")
            .and_then(|v| v.to_str().ok())
            .and_then(|s| s.parse::<u64>().ok())
    });

    let mut reader = response.into_body().into_reader();
    let mut file = File::create(&archive_path).map_err(|e| format!("创建临时文件失败：{e}"))?;
    let mut verifier = Download::new(expected_sha256, expected_size);
    let mut buf = vec![0u8; DOWNLOAD_CHUNK_SIZE];
    let mut received: u64 = 0;
    let mut last_pct: u8 = 0;

    loop {
        let n = reader
            .read(&mut buf)
            .map_err(|e| format!("读取更新包失败：{e}"))?;
        if n == 0 {
            break;
        }
        let chunk = &buf[..n];
        verifier
            .update(chunk)
            .map_err(|e| format!("校验更新包失败：{e}"))?;
        file.write_all(chunk)
            .map_err(|e| format!("写入临时文件失败：{e}"))?;
        received += n as u64;

        if let Some(total) = total
            && total > 0
        {
            let pct = ((received.saturating_mul(100)) / total).min(100) as u8;
            if pct >= last_pct.saturating_add(2) || pct == 100 {
                last_pct = pct;
                on_progress(pct);
            }
        }
    }

    file.flush()
        .map_err(|e| format!("刷新临时文件失败：{e}"))?;
    drop(file);

    verifier.finish().map_err(|e| {
        let _ = fs::remove_file(&archive_path);
        format!("更新包校验未通过：{e}")
    })?;

    Ok(archive_path)
}
