# CopyGlow

[![构建安装包](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml/badge.svg)](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml)

复制时，鼠标旁会出现「已复制 ✓」胶囊提示。提示固定在复制瞬间的指针附近，靠近屏幕边缘时自动换侧，不会跟着鼠标移动，也不会获取焦点或拦截点击。

<picture>
  <source media="(prefers-reduced-motion: reduce)" srcset="docs/feedback.svg">
  <img src="docs/feedback.gif" width="516" alt="浅色与深色模式下的复制提示，Windows 实际渲染帧，放大三倍">
</picture>

从托盘或 macOS 菜单栏打开设置。「提示样式」和「提示内容」可以独立选择。简约胶囊使用黑白底色和绿色对勾，拟物胶囊沿用图标里的绿色和白色对勾。两种样式都可以显示「已复制 ✓」或仅显示对勾。升级后会保留原来的显示组合。

<img src="docs/styles.png" width="600" alt="浅色和深色背景上的四种组合，从左至右分别是简约带文字、简约仅对勾、拟物带文字、拟物仅对勾">

- 「提示位置」可以选鼠标指针的右侧（默认）、左侧、上方或下方。
- 「提示大小」可在 75% 到 200% 之间调整，默认 100%。同一内容在两种样式下大小相同。
- 「不透明度」可在 50% 到 100% 之间调整，默认 90%。Linux 的 X11 桌面需要开启合成才能显示半透明效果。

调整后会立即预览，重启后保留选择。提示持续约 0.78 秒，动画按指针所在屏幕的刷新率调度，最高 144 帧/秒，停留时暂停绘制。开启系统减少动态效果后，直接显示静态胶囊。Windows 版使用 [CPUI](https://github.com/DEEIX-AI/cpui) 绘制设置和提示。

在设置中可以暂停提示、开启开机自启、切换「自动」「浅色」「深色」外观或预览动效。关闭设置后应用继续在后台运行，开机自启时也会静默驻留托盘或 macOS 菜单栏；可直接从托盘/菜单栏快捷开关提示、预览或打开设置，也可以再次启动应用唤起设置窗口。

CopyGlow 监听剪贴板变化，不查询选区，不读取或保存剪贴板内容。剪切、程序写入或剪贴板同步也可能触发提示。

## 下载

从 [GitHub Actions](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml) 打开成功的运行，下载并解压对应的 Artifact。私有仓库需要登录并拥有访问权限。正式发布后也可从 [Releases](https://github.com/Eazed-Yu/copyglow/releases) 下载单个文件。

| 平台 | Artifact | 文件 |
| --- | --- | --- |
| Windows 10 / 11 x64 | CopyGlow-windows-x64 | Setup EXE、MSI、便携 ZIP |
| Windows ARM64 | CopyGlow-windows-arm64 | Setup EXE、MSI、便携 ZIP |
| macOS 13+ Apple Silicon | CopyGlow-macos-arm64 | DMG |
| macOS 13+ Intel | CopyGlow-macos-x64 | DMG |
| Linux X11 x64 | CopyGlow-linux-x64 | DEB、AppImage |

Windows 选择一个版本即可。**Setup EXE** 安装到当前用户目录，**MSI** 面向整机部署，**便携 ZIP** 解压后直接运行 `CopyGlow.exe`，保留旁边的 `data` 目录即可就地保存偏好。无需安装 .NET。升级旧版时请先从托盘退出，并卸载旧的 Inno Setup 版本，避免重复安装。

Windows 安装包未签名。macOS 使用临时签名，未经 Apple 公证。Linux 推荐安装 DEB，AppImage 仍依赖系统提供的 GTK 3、Ayatana AppIndicator 和 X11 库，淡出效果需要合成器。原生 Wayland 暂不支持全局剪贴板提示。

每个 Artifact 都包含 `SHA256SUMS`。Linux 使用 `sha256sum -c SHA256SUMS`，macOS 使用 `shasum -a 256 -c SHA256SUMS`，Windows 使用 PowerShell 的 `Get-FileHash <文件名> -Algorithm SHA256` 核对文件。

[本地构建与发布](CONTRIBUTING.md) · [MIT License](LICENSE)
