# 开发 CopyGlow

各平台独立编译。请从仓库根目录执行对应脚本，产物写入 `artifacts/`。各端使用各自的原生剪贴板变更通知或计数器，不读取剪贴板内容。提交问题时请省略真实剪贴板数据。

## Windows

安装 .NET 10 SDK 和 Inno Setup 6。使用 PowerShell 运行 `./windows/build.ps1`。打包目标是 win-x64，安装后无需单独安装 .NET 运行时。

## macOS

需要 Xcode 命令行工具。运行 `bash macos/build.sh`，脚本按当前处理器架构编译，并对应用临时签名。CI 分别使用 Intel 和 Apple Silicon 构建机。

## Linux

在 Ubuntu x86-64 上执行以下命令。

```sh
sudo apt-get install build-essential pkg-config libgtk-3-dev libayatana-appindicator3-dev libxfixes-dev libxrandr-dev libxext-dev libcairo2-dev
bash linux/build.sh
```

默认构建 DEB。设置 `APPIMAGETOOL` 为官方 appimagetool 的绝对路径后可同时构建 AppImage。CI 会下载该工具并核对 GitHub 提供的 SHA-256。

## 提交

保持反馈小巧、鼠标穿透和不抢焦点。只提交源代码、必要资源和构建脚本。拉取请求中说明影响的平台和自动构建结果。检查以编译、静态检查和产物校验为主，不运行手动端到端测试。
