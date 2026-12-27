# CopyGlow

[![构建安装包](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml/badge.svg)](https://github.com/Eazed-Yu/copyglow/actions/workflows/build.yml)

复制后，鼠标右下角会出现一个小勾，随指针移动，约半秒后淡出。你可以继续选字、点击和粘贴。提示不会获取焦点或截获点击。

![浅色与深色模式的光标跟随动效示意，放大两倍](docs/feedback.svg)

小勾直径约 14 个逻辑像素，靠近屏幕边缘时自动换侧。连续复制会延长显示时间。开启系统减少动态效果后，小勾直接出现和消失，仍然跟随鼠标。

在设置中可以预览、暂停提示，切换「自动」「浅色」「深色」外观，并在 4 种动效预设（**轻弹微勾 Spring**、**光环脉冲 Pulse**、**折纸浮现 Lift**、**双层叠影 Dupe**）之间即时切换预览。默认跟随系统，无法判断时使用浅色。关闭设置后应用继续运行，通过托盘、macOS 菜单栏或再次启动打开设置。

CopyGlow 只观察剪贴板变化，不读取或保存内容，也不查询当前选中的文字。剪切、程序写入或剪贴板同步也可能触发提示。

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
