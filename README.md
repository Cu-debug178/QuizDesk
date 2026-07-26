# QuizDesk

QuizDesk 是一个本地优先、键盘优先的刷题工作台。题库、学习档案、作答记录、进度、偏好和未完成场次都保存在本机；应用运行时不依赖账号、云同步或远程题库服务，也不会上传原始资料。浏览器模式只用于开发和交互预览，正式桌面模式使用本地 SQLite。

当前支持目标是 Windows。前端与数据服务边界保持平台无关，Rust 入口也保留了 Tauri mobile entry point，为未来 Android 版本留出边界；Android 的文件资源、交互和发布流程尚未完成验证，当前不是受支持的交付目标。

## 架构

- Vue 3 + TypeScript + Vue Router 负责学科、题库、刷题和设置界面。
- Pinia 管理工作区、场次和每个学习档案独立的偏好。
- `src/services/appService.ts` 是传输边界：浏览器中使用 localStorage 预览服务；Tauri 中通过 Command 调用 Rust。
- Tauri 2 承载 Windows WebView、资源打包和原生命令。
- Rust + rusqlite 管理迁移、种子校验、学习档案、场次、作答和进度；SQLite 使用 bundled 特性，不要求单独安装 SQLite。
- `src-tauri/resources` 保存可复现的种子清单与原始来源，首次启动时会校验并复制到应用本地数据目录。

## 环境要求

- Windows 10/11 x64
- Node.js 20.19+ 或 22.12+，以及 npm（对应 Vite 8 的 engine 要求）
- Rust stable（项目最低 `rust-version` 为 1.77.2），并确保 `cargo` 在 `PATH` 中
- Visual Studio 2022 Build Tools，勾选 **Desktop development with C++** 和 Windows SDK
- Microsoft Edge WebView2 Runtime

安装依赖：

```powershell
npm ci
```

## 浏览器开发与预览

```powershell
# 校验并重新生成迁移种子
npm run prepare:seed

# Vite 开发服务器
npm run dev

# 类型检查、生产构建，再预览 dist
npm run build
npm run preview
```

浏览器模式把预览状态保存在当前浏览器的 localStorage（键名 `quizdesk-browser-preview-v2`），不会读写桌面版 SQLite；它适合前端开发和 Playwright 验证，不应当作桌面数据的备份。

## Tauri 开发与 Windows 构建

```powershell
# 开发窗口；Tauri 会自动启动 Vite
npm run tauri -- dev

# 按 tauri.conf.json 的 targets = "all" 构建 Windows 可执行文件、NSIS 和 MSI
npm run tauri -- build
```

主要输出位于：

- 开发可执行文件：`src-tauri/target/debug/quizdesk.exe`
- 发布可执行文件：`src-tauri/target/release/quizdesk.exe`
- NSIS 安装包：`src-tauri/target/release/bundle/nsis/QuizDesk_0.1.0_x64-setup.exe`
- MSI 安装包：`src-tauri/target/release/bundle/msi/QuizDesk_0.1.0_x64_zh-CN.msi`

安装包只由 release 构建产生；旧的 `target/debug/bundle/...` 路径不是有效的发布输出位置。

## 使用流程

应用从“学科”主页开始。当前种子真实包含一个 Java 学科卡片；进入学科后可查看题型分布和题库，再打开“自定义组题”。组题器可以同时选择多个真实来源（例如 `线上测试1.pdf` 与 `线上测试2.pdf`），并按刷题模式、题型、关键词和题量过滤，还可分别随机题目顺序和选项顺序。未完成场次会按学习档案保留，并在学科主页显示“继续上次练习”。

当前 Java Web 种子有 374 道题：单选题 169、判断题 120、填空题 85。原始来源目录有 11 份文件；其中 `模拟考试.pdf` 和 `线上测试3.pdf` 当前没有关联题目，因此学科总览显示 11 份原始来源，题库与组题器显示 9 份实际含题来源。

## 键盘与学习档案

右上角设置页可为当前学习档案修改九个显示位置标记、默认随机选项开关和每个动作的一个或多个按键。设置、统计栏比例和未完成场次都按学习档案隔离；切换档案不会覆盖其他档案的绑定。

默认绑定：

- `A-D` / `1-4` 选择前四个显示位置，`5-9` 选择后续位置
- `Enter` 提交或执行当前主操作
- `J` / `K` 下一题 / 上一题
- `R` 查看答案，`C` / `X` 手动判为正确 / 错误
- `M` / `W` / `E` 标记掌握 / 不熟 / 错题
- `S` 显示或隐藏学习统计，`F` 打开自定义组题

快捷键选择的是“显示位置”，不是题目的原始答案字母。开启随机选项后，每道题会把显示顺序与 canonical option key 一起写入场次；重启或从“继续上次练习”恢复时会重用完全相同的顺序。点击或按键最终映射回原始选项标识后再判题，因此即使正确内容显示为 B、C 或 D，仍会按原始答案正确评分。

## 本地数据与隐私

Tauri 标识符是 `cn.quizdesk.desktop`，Rust 使用 `app_local_data_dir()`。Windows 默认目录为：

```text
%LOCALAPPDATA%\cn.quizdesk.desktop\
├── quizdesk.sqlite3
└── sources\<sha256>\<原始文件名>
```

SQLite 保存学习档案、偏好、场次、作答和进度；打包的原始来源按 SHA-256 目录复制并在恢复后再次校验。删除此目录会删除桌面版的本地学习数据，请先自行备份。

## 测试与完整校验

```powershell
# 种子可复现校验 + Vitest
npm test

# 前端类型检查与生产构建
npm run build

# Rust 格式与单元/集成测试
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml

# Playwright 浏览器端到端测试
npm run test:e2e

# 种子、Vue TypeScript 与 cargo check 的组合校验
npm run check

# 确认种子脚本没有改写已提交资源，并检查补丁空白错误
git diff --exit-code -- src-tauri/resources
git diff --check
```

`src-tauri/target/`、`dist/`、`output/`、Playwright 报告和测试结果均为忽略的生成物，不应提交。
