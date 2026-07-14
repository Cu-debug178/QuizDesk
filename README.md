# QuizDesk

本地优先、键盘优先的专门刷题应用。当前工程使用 Vue 3 + TypeScript + Tauri 2 + Rust + SQLite，旧的 `javaWeb` 原型只作为迁移来源，不再继续修改。

## 开发命令

```powershell
npm install
npm run prepare:seed
npm run dev
```

浏览器开发预览使用 localStorage 模拟传输层。正式桌面应用通过 Tauri Command 调用 Rust，并把 SQLite 与原始资料副本保存到 Windows 本地应用数据目录。

```powershell
npm test
npm run build
npm run tauri dev
```

Windows 首次构建需要 Rust stable、Visual Studio 2022 Build Tools（Desktop development with C++）和 WebView2。安装包输出到：

`src-tauri/target/debug/bundle/nsis/QuizDesk_0.1.0_x64-setup.exe`

应用数据库与原始来源副本默认保存在：

`%LOCALAPPDATA%/cn.quizdesk.desktop`

## 键盘操作

- `A-D` / `1-4`：选择选项
- `Enter`：提交或下一题
- `J` / `K`：下一题 / 上一题
- `R`：查看答案
- `C` / `X`：手动判对 / 判错
- `M` / `W` / `E`：掌握 / 不熟 / 错题
- `/`：搜索
- `Ctrl+K`：命令面板

This template should help get you started developing with Vue 3 and TypeScript in Vite. The template uses Vue 3 `<script setup>` SFCs, check out the [script setup docs](https://v3.vuejs.org/api/sfc-script-setup.html#sfc-script-setup) to learn more.

Learn more about the recommended Project Setup and IDE Support in the [Vue Docs TypeScript Guide](https://vuejs.org/guide/typescript/overview.html#project-setup).
