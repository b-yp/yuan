<div align="center">
  <img src="assets/logo.svg" width="128" height="128" alt="Yuan Logo" />
  <h1>yuan</h1>
  <p>
    <b>基于 Rust 与 nsh 框架的原生桌面启动器</b>
  </p>
</div>

<div align="center">
  <img src="assets/screenshot.png" width="720" alt="Yuan Launcher Screenshot" />
</div>

<br/>

## 简介

**yuan** 是一个基于 Rust 与 `nsh` 框架构建的跨平台原生桌面启动器，目前集成了应用检索启动、系统托盘、全局快捷键与内嵌 WebView 翻译等核心能力。

## 当前特性

- **应用发现与模糊检索**：后台扫描 macOS / Windows 已安装应用，异步分批加载原生应用图标；支持名称前缀、词首字母、子串、关键词及有序子序列模糊匹配。
- **键盘优先交互**：
  - `Alt + Space`：全局唤起 / 隐藏启动器弹窗
  - `↑` / `↓`：上下选择应用并平滑滚动定位
  - `Enter`：启动选中应用
  - `Esc`：关闭启动器弹窗
- **快速翻译**：
  - `Ctrl + Shift + T`：打开搜狗翻译窗口（自动读取剪贴板文本）
  - 搜索框输入 `translate <文本>` 后回车直接翻译指定内容
- **系统托盘**：常驻托盘菜单，支持快捷切换启动器、打开翻译与退出应用。

## 开发与运行

### 前置依赖

- Rust 工具链
- [nsh CLI](https://github.com/nsh-dev/nsh)（用于运行与测试）

### 常用命令

```bash
# 运行桌面应用
cargo run
# 或使用 nsh
nsh run

# 运行测试
cargo test
nsh test
```

## 项目结构

```text
src/
├── main.rs          # 桌面端入口
├── lib.rs           # 根组件、全局快捷键与状态协调
├── launcher.rs      # 启动器弹窗、搜索面板与异步图标加载
├── tray.rs          # 系统托盘图标与菜单
├── translate.rs     # 搜狗翻译 WebView 窗口
├── apps/            # 跨平台应用扫描、图标提取与匹配排序
└── ui/              # 列表项、状态栏与矢量图标组件
assets/
├── logo.svg         # 应用 Logo
├── tray-icon.svg    # 托盘图标
└── screenshot.png   # 启动器界面截图
```
