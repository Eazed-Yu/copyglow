# CopyGlow

[![构建安装包](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml/badge.svg)](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml)

CopyGlow 在系统剪贴板更新时显示一个短暂的「已复制」胶囊。提示浮在鼠标所在屏幕的可用区域内，支持顶部或底部居中。它不会获取焦点或拦截鼠标。

- 监听剪贴板变化事件，不读取内容，不记录历史。
- 在托盘或设置页暂停、恢复提示。设置会保存到本机。
- 选择顶部或底部，预览图会同步显示位置。可选停留时长为 0.65、1 或 1.6 秒。
- 在设置窗口按 Ctrl + Enter（macOS 用 ⌘ + Enter）预览真实浮窗。即使暂停提示也可以预览。
- 关闭设置窗口后继续运行。可从托盘重新打开设置或退出，也可再次启动 CopyGlow 打开设置。
- 尊重系统的减少动态效果偏好。

系统剪贴板也会被剪切、应用写入和剪贴板同步更新，因此这些变化同样可能触发提示。

![CopyGlow 设置页预览](docs/settings.png)

## 下载

在 [GitHub Actions](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml) 打开一次成功的 **Build installers** 运行，在 **Artifacts** 下载对应平台的压缩包并解压。

| 平台 | 架构 | 安装包 |
| --- | --- | --- |
| Windows 10 / 11 | x86-64 | NSIS 安装程序 |
| macOS 13+ | Apple Silicon、Intel | DMG |
| Linux X11 | x86-64 | DEB、AppImage |

当前 macOS 产物使用 ad hoc 签名，未经 Apple 公证。Windows 安装程序没有代码签名。原生 Wayland 全局监听与浮窗定位尚未支持。

## 本地开发

需要 Node.js 22.12+、Rust stable，以及 [Tauri 2 平台依赖](https://v2.tauri.app/start/prerequisites/)。Linux 构建使用 GTK 3、WebKitGTK 4.1、Ayatana AppIndicator 和 librsvg。

```sh
npm ci
npm run tauri dev
```

`npm run build` 生成前端资源。`npm run tauri build` 在当前平台生成安装包。

## GitHub Actions

推送到 `main`、向 `main` 发起拉取请求或手动运行 **Build installers** 会并行构建四个目标。每个任务检查 Rust 格式、运行测试并构建安装包。只有预期格式全部生成后才上传，产物保留 14 天。

解压下载的产物，在解压目录运行 `sha256sum -c SHA256SUMS`（Linux）或 `shasum -a 256 -c SHA256SUMS`（macOS）。Windows 在 PowerShell 中运行 `Get-FileHash *.exe -Algorithm SHA256`，与同目录的 `SHA256SUMS` 对照。

开发检查与手动验证步骤见 [贡献指南](CONTRIBUTING.md)。

设置界面和浮窗使用 Vite 与 Web Animations API。系统剪贴板监听、托盘和窗口管理由 Rust 与 Tauri 负责。

[MIT License](LICENSE)
