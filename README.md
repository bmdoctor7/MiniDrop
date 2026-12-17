<div align="center">
  <img src="docs/icon.png" alt="MiniDrop Icon" width="96" height="96" />
  <h1>MiniDrop</h1>
  <p>
    极简轻量的 <strong>Windows + Android</strong> 局域网 / 手机热点双向离线文件与文字传输助手<br/>
    <sub>“Mini” 取名自 Gemini —— 零云端中转、零后台保活、即连即同步</sub>
  </p>
  <p>
    <a href="https://github.com/bmdoctor7/MiniDrop/releases"><strong>下载最新安装包 (Releases)</strong></a>
  </p>
</div>

---

## 核心特性

- **极低系统占用**：Windows 常驻托盘服务使用 **Rust** 编写，空闲内存仅约 **10 MB**；桌面客户端 **WinUI 3** 按需拉起，关闭窗口立即释放全部 UI 内存。
- **类微信「文件传输助手」离线队列**：手机或电脑任意一端不在线时照样先把文字或文件放进本地离线发件箱；只要双端连入同一局域网 Wi-Fi 或手机热点并打开应用，自动完成双向同步与 `✓ 已同步` 状态回执。
- **双端原生现代体验**：
  - **Windows 端（WinUI 3 + Mica）**：Windows 11 云母材质、原生中文输入法支持、拖拽传文件、二维码/PIN 设置二级页、自定义接收目录、开机自启开关（写入 `HKCU\...\Run\MiniDrop`）。
  - **Android 端（Kotlin + Jetpack Compose）**：原生复刻 **shadcn/ui (Zinc)** 设计系统，支持深色 / 浅色 / 跟随系统切换、系统「分享」菜单直接发送单文件或多文件、点击文件卡片直接打开或分享（含 `.apk` 直装调起）、前台 10 秒自动静默同步。
- **大文件断点续传与 SHA-256 校验**：
  - 下载端支持 HTTP `Range / 206 Partial Content` 断点续传；
  - 上传端支持 2 MB 分片断点续传与 `409 Conflict` 偏移自动对齐，传输完成逐字节校验 SHA-256。
- **内置 Web 伴侣兜底**：同一局域网下未安装 Android App 时，手机浏览器扫码即可直连 PC 端内嵌网页收发文字与文件。

---

## 目录结构

```text
MiniDrop/
├── pc-rust/                  # Rust 后台守护 + Axum HTTP/SSE 服务 + UDP 发现 + Windows 托盘 + 内嵌 WebUI
├── pc-winui/                 # Windows WinUI 3 (.NET 8 Self-Contained) 原生桌面客户端
├── android-app/              # Android 原生应用 (Kotlin + Jetpack Compose + shadcn/ui Zinc)
├── docs/                     # 文档静态资源 (应用图标等)
├── LICENSE
└── README.md
```

---

## 从源码构建

### 1. Windows 后台与托盘守护（Rust）

前置环境：Rust (`cargo`) + Windows SDK (`rc.exe` 用于嵌入应用图标)。

```powershell
cd pc-rust
cargo test
cargo build --release
# 产物：pc-rust\target\release\minidrop.exe
```

### 2. Windows WinUI 3 桌面客户端（.NET 8）

前置环境：.NET 8 SDK。

```powershell
cd pc-winui
dotnet build -c Release -p:Platform=x64
# 产物：pc-winui\bin\x64\Release\net8.0-windows10.0.22621.0\win-x64\MiniDrop.UI.exe
```

将 `minidrop.exe` 放入 `MiniDrop.UI.exe` 所在目录即可双击运行（点击托盘图标自动拉起桌面窗口，关闭窗口后台继续静默驻留托盘）。

### 3. Android 客户端（Gradle）

前置环境：JDK 21 + Android SDK (API 34)。

```powershell
cd android-app
gradle assembleDebug
# 产物：android-app\app\build\outputs\apk\debug\app-debug.apk
```

---

## 快速使用

1. 在 Windows 运行 `minidrop.exe`，点击右下角托盘图标打开客户端右上角 **⚙ 设置**，查看 6 位配对 `PIN`、二维码与接收目录。
2. 手机安装 `MiniDrop-debug.apk`，连接同一局域网 Wi-Fi 或电脑连入手机热点：
   - 同局域网下会自动通过 UDP `45878` 发现电脑，只需在 Android 端「设置」填入 6 位 PIN 即可开始双向同步；
   - 手机开热点时若跨网段无法广播，可同时在 Android「设置」中填入电脑 IP 与 PIN。
3. 手机接收到的文件会自动保存至 `Downloads/MiniDrop/`，并可在消息卡片中**一键直接打开或分享**；使用桌面端时如需长期放行局域网端口，请在 Windows 防火墙放行 TCP `7878` 与 UDP `45878`。

---

## Contributors

<table>
  <tr>
    <td align="center">
      <a href="https://github.com/bmdoctor7">
        <img src="https://avatars.githubusercontent.com/u/125173788?v=4&s=96" width="64" alt="bmdoctor7" /><br/>
        <strong>Viper7 (@bmdoctor7)</strong>
      </a><br/>
      <sub>Author · Product Design &amp; Engineering</sub>
    </td>
    <td align="center">
      <a href="https://github.com/gemini-code-assist">
        <img src="https://avatars.githubusercontent.com/u/200291788?v=4&s=96" width="64" alt="Gemini" /><br/>
        <strong>Gemini (@gemini-code-assist)</strong>
      </a><br/>
      <sub>Co-Author · Architecture, Rust / WinUI 3 / Android Implementation</sub>
    </td>
  </tr>
</table>
