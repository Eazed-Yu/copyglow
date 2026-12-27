# CopyGlow

[![构建安装包](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml/badge.svg)](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml)

复制时，鼠标下方会出现一个约 22 × 22 逻辑像素的小勾。勾线短暂展开，在约 650 毫秒后消失。连续复制会重新计时。浮窗不接收点击，也不抢焦点。

打开设置可以预览、暂停提示，或在「跟随系统」「浅色」「深色」之间切换。默认跟随系统，无法判断时使用浅色。强调色来自系统或桌面主题。开启系统减少动态效果后，勾会直接出现和消失。

关闭设置后应用继续运行。通过系统托盘、macOS 菜单栏或再次启动打开设置。在没有托盘的 Linux 桌面也能从设置中退出。

CopyGlow 只观察剪贴板变化，不读取内容，不记录历史。剪切、剪贴板同步和程序写入也可能触发反馈。

## 下载

在 [Build installers](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml) 中打开成功的运行，下载并解压对应的 Artifact。私有仓库需要登录并具有访问权限。

| 平台 | Artifact | 安装包 | 原生实现 |
| --- | --- | --- | --- |
| Windows 10/11 x64 | CopyGlow-windows-x64 | EXE | Win32、WPF |
| macOS 13+ Apple Silicon | CopyGlow-macos-arm64 | DMG | AppKit、Core Animation |
| macOS 13+ Intel | CopyGlow-macos-x64 | DMG | AppKit、Core Animation |
| Linux X11 x64 | CopyGlow-linux-x64 | DEB、AppImage | XFixes、X11、Cairo，设置使用 GTK 3 |

Windows 安装包未签名。macOS 使用临时签名，未经 Apple 公证。Linux 推荐安装 DEB。AppImage 仍需系统提供 GTK 3、Ayatana AppIndicator 和 X11 库，淡出效果需要合成器。原生 Wayland 暂不支持全局剪贴板提示。

每个压缩包都包含 `SHA256SUMS`。Linux 可在解压目录运行 `sha256sum -c SHA256SUMS`，macOS 使用 `shasum -a 256 -c SHA256SUMS`，Windows 使用 PowerShell 的 `Get-FileHash *.exe -Algorithm SHA256` 对照文件。

## 构建

三个目录分别包含独立的源代码和打包脚本。推送代码到 main、向 main 提交拉取请求或手动触发工作流时，GitHub Actions 会并行构建四个目标，检查文件并上传产物，保留 14 天。

[本地构建和贡献指南](CONTRIBUTING.md) · [MIT License](LICENSE)
