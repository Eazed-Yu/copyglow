# 开发 CopyGlow

三个平台独立编译。请从仓库根目录执行对应脚本，产物写入 `artifacts/`。各端只使用剪贴板变更通知或计数器，不读取剪贴板内容。

## Windows

使用 Rust stable、Visual Studio 2022 的 C++ 构建工具及 Windows SDK。安装 NSIS 3 和 WiX Toolset 3.14。交叉编译 ARM64 时还需要 Visual Studio 的 ARM64 MSVC 工具。

```powershell
rustup target add x86_64-pc-windows-msvc aarch64-pc-windows-msvc
cargo test --manifest-path windows/Cargo.toml --locked
./windows/build.ps1 -Arch x64
./windows/build.ps1 -Arch arm64
```

Windows 使用 Win32 管理原生窗口、输入、托盘和剪贴板通知。设置界面与「已复制 ✓」提示通过 `windows/src/ui.rs` 共享 CPUI 渲染器。`windows/src/feedback.rs` 在复制时采样一次指针坐标，负责定位、勾号绘制和淡入淡出。安装版将偏好存到当前用户注册表，便携版优先使用程序旁边的 `data/settings.ini`。

打包脚本检查 PE 架构，按清单收集文件。NSIS 安装到用户目录，WiX 生成整机安装包。便携包包含程序、许可证和偏好目录。更新 Windows 版本时保持安装程序标识稳定。

## macOS

安装 Xcode 命令行工具，运行 `bash macos/build.sh`。脚本按当前处理器架构编译 Swift 与 AppKit 应用并临时签名。CI 分别使用 Intel 和 Apple Silicon 构建机。

## Linux

在 Ubuntu x86-64 上执行以下命令。

```sh
sudo apt-get install build-essential pkg-config libgtk-3-dev libayatana-appindicator3-dev libxfixes-dev libxrandr-dev libxext-dev libcairo2-dev
bash linux/build.sh
```

默认构建 DEB。设置 `APPIMAGETOOL` 为官方 appimagetool 的绝对路径后可同时构建 AppImage。CI 下载工具并核对 GitHub 提供的 SHA-256。

## 发布

- 向 main 提交代码、发起拉取请求或手动触发 Build installers 时，五个构建目标分别上传包含校验文件的 Artifact，保留 14 天。
- 修改根目录 `VERSION`，同步更新 `windows/Cargo.toml` 和 `windows/Cargo.lock`。使用三段数字版本号。
- 推送对应的 `vX.Y.Z` 标签时，CI 检查标签、构建全部平台、复核校验文件，并将 10 份分发文件和总校验清单汇入一个 GitHub Release 草稿。由维护者审核后发布。
- 提交检查以编译、单元测试、静态检查和产物校验为主，不运行手动端到端测试。
