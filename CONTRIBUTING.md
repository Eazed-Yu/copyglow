# 参与 CopyGlow 开发

从 main 创建分支，使用 Node.js 22.12+、Rust stable 和 [Tauri 平台依赖](https://v2.tauri.app/start/prerequisites/)。首次运行 `npm ci`，开发时用 `npm run tauri dev`。单独启动 Vite 只能查看页面布局。

## 代码结构

- `index.html`、`src/settings.js` 管理设置和监听状态。
- `hud.html`、`src/hud.js` 管理透明浮窗。每次提示有独立编号，旧提示结束时不能关闭新提示。
- `src-tauri/src/main.rs` 处理剪贴板事件、窗口、托盘和偏好存储。仅使用变更通知，禁止在日志、IPC 和偏好文件中写入剪贴板内容。
- 修改依赖时一并提交对应的锁文件。修改版本时同步 package.json、Cargo.toml、tauri.conf.json 和锁文件。

## 提交前检查

```sh
npm ci
npm run build
cargo fmt --manifest-path src-tauri/Cargo.toml --check
cargo test --manifest-path src-tauri/Cargo.toml --locked
```

在涉及的平台运行桌面应用，记录操作系统、架构和显示缩放比例。

- 在编辑器复制测试文本后立即粘贴，确认焦点未变，浮窗不会拦截点击。
- 连续复制，确认提示保持可见并在最后一次更新后消失。
- 切换顶部和底部，在不同缩放比例的显示器上检查定位。
- 暂停提示后复制应保持安静，手动预览仍可用。重启后验证偏好。
- 关闭设置，从托盘重新打开，最后退出应用。启用系统减少动态效果后再次检查。

截图和日志请使用虚构数据。
