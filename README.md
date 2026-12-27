# CopyGlow

CopyGlow 在系统剪贴板更新时显示一个短暂的「已复制」胶囊。提示浮在鼠标所在屏幕的可用区域内，支持顶部或底部居中。它不会获取焦点或拦截鼠标。

- 监听剪贴板变化事件，不读取内容，不记录历史。
- 在设置中暂停提示、调整位置和停留时间，或预览动效。
- 关闭设置窗口后继续运行。可从托盘重新打开设置或退出，也可再次启动 CopyGlow 打开设置。
- 尊重系统的减少动态效果偏好。

系统剪贴板也会被剪切、应用写入和剪贴板同步更新，因此这些变化同样可能触发提示。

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

推送到 `main` 或手动运行 **Build installers** 会并行构建四个目标。每个目标单独上传安装包，产物保留 14 天。

设置界面和浮窗使用 Vite 与 Web Animations API。系统剪贴板监听、托盘和窗口管理由 Rust 与 Tauri 负责。

[MIT License](LICENSE)
