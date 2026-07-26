# QuizDesk 学习通题库导入实施计划

> 面向 Claude Code：开始实施前必须完整阅读根目录 `AGENTS.md`、`README.md`、本计划和现有数据库迁移。严格按任务顺序执行，每个任务独立测试、独立提交；不得跳过失败测试，不得强推远程分支。

**日期：** 2026-07-25  
**状态：** 待实施  
**目标平台：** Windows 桌面端（Tauri 2）；浏览器模式仅用于无账号、无网络的交互预览  
**后续平台：** Android，当前只保证领域接口、网络层和数据模型不阻碍移动端适配

## 1. 目标

在 QuizDesk 中增加可扩展的“学习平台连接器”，第一种连接器支持学习通。用户在本地软件中完成学习通登录后，可以选择本人有权访问的课程、自测和已公布结果的作业，将题目转换为 QuizDesk 统一题目模型，经预览和人工校对后写入 SQLite。

本计划完成后，用户应能：

1. 在桌面端打开独立的学习通官方登录窗口，使用账号密码、扫码、学校统一认证或人工验证码登录。
2. 可选使用“手机号密码快速登录”；失败、遇到验证码或学校 SSO 时回退到官方登录窗口。
3. 查看当前账号可访问的学校、课程和支持的题目来源。
4. 批量选择课程来源并创建导入任务。
5. 查看解析进度、失败原因、待人工检查题目和重复题提示。
6. 将题目导入指定学科和题库，同时保留学习通课程、班级、活动、题号、URL 和原始快照。
7. 断开账号、清除本地会话；密码和 Cookie 不进入 SQLite、localStorage、日志或 Git。

## 2. 事实、推测和待验证事项

### 已核实事实

- 当前正式架构是 Vue 3 + TypeScript + Pinia + Tauri 2 + Rust + SQLite，不是 FastAPI 常驻后端。
- `browserService.ts` 仅用于浏览器开发预览；正式 Windows 应用通过 Tauri Command 调用 Rust。
- 当前数据库已有 `import_jobs`、`source_files`、`questions`、`question_options`、`answer_aliases` 和 `question_origins`。
- 当前题型约束为单选、多选、判断和填空。
- 当前 Tauri/Wry 版本在 Windows WebView2 和 Android WebView 上提供 `cookies_for_url`，可以从独立登录 WebView 读取学习通 Cookie。
- `notnotype/xxt` 和 `Samueli924/chaoxing` 使用 GPL-3.0；不得把其实现代码直接复制到未明确采用 GPL 兼容许可证的 QuizDesk。
- `aglorice/new_xxt` 和 `ocsjs/ocsjs` 使用 MIT，但前者已归档，后者主要是浏览器脚本。

### 合理推测

- 通过官方登录 WebView 获取会话，比只维护一个逆向账号密码接口更能兼容验证码、扫码和学校 SSO。
- 学习通页面与接口会变化，因此解析器必须基于脱敏夹具测试，并把“结构变化”报告为可重试错误，不能静默丢题。
- 自测题库将是最容易稳定交付的第一类来源；作业和考试的答案可见性取决于教师设置和用户权限。

### 实施前仍需真实账号验证

- 当前账号所在学校是否使用普通学习通登录、独立学校 SSO 或双重验证。
- 自测、作业和已发布考试结果的实际页面结构及答案可见性。
- 当前学习通接口是否仍接受公开项目中记录的参数组合。
- WebView 登录后哪些域名上的 Cookie 足以建立后端 HTTP 会话。

真实验证必须由用户在本机登录完成。不得要求用户把账号、密码、Cookie 或原始私密页面发送到聊天、Issue 或 GitHub。

## 3. 强制边界

### 功能边界

- 只读取当前账号通过正常界面本来就能查看的内容。
- 不绕过验证码、人脸验证、考试锁定、权限检查、付费限制或学校 SSO。
- 不暴力枚举课程、作业、考试或答案 ID。
- 不实现自动答题、自动提交作业、自动完成课程或第三方搜题接口。
- 未公布答案的题目可以导入题干和选项，但答案必须标记为 `missing`，不得猜测为官方答案。
- 页面结构无法可靠映射时必须进入人工校对，不得静默生成可能错位的答案。

### 安全边界

- 推荐登录方式是独立的官方远程 WebView；该窗口不得获得 QuizDesk IPC 权限。
- 远程导航仅允许 `chaoxing.com` 及经真实登录验证后列入白名单的必要子域名；外部链接交给系统浏览器。
- 快速登录密码只在一次命令调用内存在，使用后清零；默认不提供“记住密码”。
- “保持登录”只复用系统 WebView 的受保护会话，或保存经操作系统保护的会话引用，不在 SQLite 保存 Cookie 明文。
- 所有日志必须经过脱敏，禁止记录密码、Cookie、Authorization、手机号全值、学号、姓名和完整私密 URL 查询参数。
- 测试只使用手工脱敏 HTML/JSON 夹具和模拟 HTTP 服务，不访问真实学习通。

### 架构边界

- 正式连接器只存在于 Rust/Tauri 层；浏览器预览使用固定模拟数据，不接受真实账号密码。
- 不在安装包中捆绑 Python 运行时、Selenium、Playwright 或 Chromium。
- 不直接依赖 GPL 仓库。可参考可观察到的协议事实，但实现、命名、测试和错误模型必须独立完成。
- 网络协议、解析器、数据库写入和 Vue 页面分层，禁止在一个 Tauri Command 中完成全部逻辑。

## 4. 目标架构

```text
Vue 数据源页面
  -> appService.ts
  -> Tauri Commands
  -> PlatformConnector trait
       -> ChaoxingConnector
            -> Auth（WebView/快速登录）
            -> Discovery（学校/课程/来源）
            -> Fetch（限速、重试、会话失效）
            -> Parser（自测/作业/考试结果）
  -> ImportService
       -> staging candidates
       -> duplicate detection
       -> review decisions
       -> SQLite transaction
       -> local raw snapshots
```

### 建议文件布局

```text
src-tauri/src/
├── platforms/
│   ├── mod.rs
│   └── chaoxing/
│       ├── mod.rs
│       ├── auth.rs
│       ├── client.rs
│       ├── models.rs
│       ├── parser.rs
│       └── fixtures/
├── imports/
│   ├── mod.rs
│   ├── model.rs
│   └── service.rs
├── commands.rs
├── db.rs
├── lib.rs
└── models.rs

src/
├── features/imports/
│   ├── AccountConnectionPanel.vue
│   ├── RemoteSourcePicker.vue
│   ├── ImportJobList.vue
│   └── ImportReviewTable.vue
├── views/ImportView.vue
├── stores/imports.ts
├── services/appService.ts
└── types/app.ts
```

### 连接器接口

接口名称可按 Rust 约定微调，但职责不得合并：

```rust
trait PlatformConnector {
    async fn validate_session(&self) -> Result<AccountIdentity, PlatformError>;
    async fn list_courses(&self) -> Result<Vec<RemoteCourse>, PlatformError>;
    async fn list_sources(&self, course: &RemoteCourse) -> Result<Vec<RemoteSource>, PlatformError>;
    async fn fetch_source(&self, source: &RemoteSource) -> Result<RemoteSnapshot, PlatformError>;
    fn parse_snapshot(&self, snapshot: &RemoteSnapshot) -> ParseReport;
}
```

`ParseReport` 必须同时返回：

- 完整解析题目。
- 不完整或不支持题目。
- 每道题的诊断信息。
- 页面识别到的源题目总数。
- 解析器版本。
- 原始快照哈希。

必须验证：`源题目总数 = 完整题目数 + 待校对题目数 + 明确不支持题目数`。任何题目不能无记录消失。

## 5. 数据库迁移 0003

创建 `src-tauri/migrations/0003_platform_imports.sql`，至少包含以下表或等价结构。

### `platform_accounts`

- `id`
- `provider`
- `display_name`
- `username_hint`：仅保存脱敏值，例如手机号后四位
- `auth_method`
- `status`：`connected`、`expired`、`disconnected`
- `last_authenticated_at`
- `created_at`、`updated_at`

禁止出现 `password`、`cookie`、`token` 字段。

### `remote_sources`

- `id`
- `account_id`
- `provider`
- `remote_kind`：`self_test`、`completed_assignment`、`published_exam`
- `course_id`、`class_id`、`cpi`
- `activity_id`
- `title`
- `remote_url_redacted`
- `metadata_json`
- `last_seen_at`
- 远程身份唯一索引

### `import_candidates`

- `id`
- `import_job_id`
- `ordinal`
- `normalized_question_json`
- `validation_json`
- `decision`：`pending`、`accepted`、`rejected`
- `duplicate_of_question_id`
- `created_at`、`updated_at`

### 扩展 `import_jobs`

增加：

- `provider`
- `account_id`
- `stage`
- `retry_count`
- `diagnostics_json`
- `cancel_requested`

迁移必须兼容已有 v1/v2 数据库，重复运行不能破坏数据。`PRAGMA user_version` 更新为 3。

## 6. 任务与提交顺序

### Task 0：关闭当前多学科重构阶段

**原因：** 当前 `feature/multi-subject-redesign` 尚未推送，且审查发现两个未封口问题。不能把学习通功能叠加到未验收分支。

**修改：**

- `src/services/browserService.ts`
- `src/services/browserService.spec.ts`
- `src/features/quiz/ResizableSplitPane.vue`
- `src/features/quiz/ResizableSplitPane.spec.ts`
- 必要时增加窄屏 Playwright 用例

**要求：**

1. `submitAttempt`、`finishSession` 和改判操作验证 `profileId` 与场次所有者一致。
2. 窄屏统计弹层具有 `role="dialog"`、`aria-modal="true"`、初始焦点、Tab 焦点约束、Escape 关闭和关闭后的焦点恢复。
3. 运行完整测试。
4. 提交：`fix: close keyboard redesign review findings`
5. 推送：`git push -u origin feature/multi-subject-redesign`
6. 不自动合并远程 `main`，不强推。

完成后从该提交创建：

```powershell
git switch -c feature/chaoxing-import
```

### Task 1：增加平台导入领域契约

**文件：**

- 创建 `src-tauri/src/platforms/mod.rs`
- 创建 `src-tauri/src/imports/model.rs`
- 修改 `src-tauri/src/models.rs`
- 修改 `src/types/app.ts`
- 增加 Rust 与 Zod 合约测试

**先写失败测试：**

- Provider、账号状态、来源类型和任务阶段只接受已知值。
- `ParseReport` 数量守恒。
- 远程题目保留稳定远程 ID、来源定位和答案可信度。
- 不支持题型不能被伪装成填空题。

**提交：** `feat(imports): define platform connector contracts`

### Task 2：实现并验证数据库迁移 0003

**文件：**

- 创建 `src-tauri/migrations/0003_platform_imports.sql`
- 修改 `src-tauri/src/db.rs`
- 增加迁移、约束、级联和旧数据库升级测试

**验收：**

- v1 -> v2 -> v3 和 v2 -> v3 均通过。
- 数据库中没有凭据字段。
- 一个远程来源重复发现时更新元数据，不产生重复行。
- 候选题必须属于一个导入任务。

**提交：** `feat(db): add platform import staging schema`

### Task 3：实现脱敏日志、域名白名单和 HTTP 基础层

**文件：**

- 创建 `src-tauri/src/platforms/chaoxing/client.rs`
- 创建安全与错误类型测试
- 修改 `src-tauri/Cargo.toml`

**建议依赖：**

- `reqwest`：关闭默认 TLS，使用 `rustls-tls`、`cookies`、`json`
- `url`
- `scraper`
- `zeroize` 或 `secrecy`
- 测试使用 `wiremock` 或等价本地模拟服务器

**要求：**

- 明确区分网络错误、会话过期、权限不足、验证码、结构变化、限速和取消。
- 指数退避只用于幂等 GET；默认单账号并发 1，短时间请求节流。
- `Retry-After` 优先于本地退避。
- 日志测试证明敏感查询参数、Cookie 和手机号不会输出。
- 只允许 HTTPS；测试服务器通过仅测试构造器显式放行 localhost。

**提交：** `feat(chaoxing): add safe HTTP client foundation`

### Task 4：实现官方 WebView 登录

**文件：**

- 创建 `src-tauri/src/platforms/chaoxing/auth.rs`
- 修改 `src-tauri/src/commands.rs`
- 修改 `src-tauri/src/lib.rs`
- 检查 `src-tauri/capabilities/default.json`

**Commands：**

- `open_chaoxing_login`
- `complete_chaoxing_login`
- `get_platform_account_status`
- `disconnect_platform_account`

**要求：**

- 创建标签固定、不可重复的远程登录窗口。
- 远程窗口不加入 `default` capability 的 `windows`，不得调用 QuizDesk Commands。
- 导航白名单最小化；未知域名阻止或交给系统浏览器。
- 用户完成登录后，Rust 从允许域名读取 Cookie，验证身份成功后关闭窗口。
- 断开连接清除学习通 WebView 会话和内存 HTTP 会话。
- 不把 Cookie 返回给 Vue。

**人工验收：**

- 普通账号密码登录。
- 扫码或验证码登录。
- 关闭窗口不登录。
- 已登录后重新连接。
- 断开后重新打开必须要求登录。

**提交：** `feat(chaoxing): add isolated webview authentication`

### Task 5：增加手机号密码快速登录及安全回退

**要求：**

- 先用模拟服务器完成请求、加密输入和错误映射测试。
- 实际端点和字段必须通过用户本机登录验证，不以开源 README 作为已证实的在线事实。
- 密码参数使用敏感类型包裹，命令完成后清零。
- Vue 不持久化密码；浏览器预览不提供真实快速登录。
- 出现验证码、双重验证、SSO 或未知响应时返回 `interactive_login_required`，界面一键打开官方登录窗口。
- 不提供自动破解或识别验证码。

**提交：** `feat(chaoxing): add ephemeral password login fallback`

### Task 6：实现账号、学校和课程发现

**文件：**

- 创建 `src-tauri/src/platforms/chaoxing/models.rs`
- 扩展 `client.rs`
- 增加脱敏 HTML/JSON 夹具
- 增加 Tauri Commands 和前端服务方法

**要求：**

- 返回稳定 ID，不用课程名称作为主键。
- 多学校、多班级课程不得错误合并。
- 会话过期时更新 `platform_accounts.status`，前端展示重新登录。
- 原始响应不直接传给 Vue。
- 夹具移除姓名、手机号、学号、Cookie 和学校私有标识。

**提交：** `feat(chaoxing): discover accessible courses`

### Task 7：实现自测题库解析器

**文件：**

- 创建 `src-tauri/src/platforms/chaoxing/parser.rs`
- 创建 `src-tauri/src/platforms/chaoxing/fixtures/` 下的脱敏夹具
- 增加解析器测试

**第一版支持：**

- 单选题
- 多选题
- 判断题
- 填空题
- 题干、选项、可见官方答案、可见解析

**规则：**

- 答案节点存在且映射可靠：`official`。
- 只有用户历史答案：`student_marked_unverified`。
- 无答案：`missing`。
- 题目节点与答案节点数量不一致：全部相关题目进入待校对，不能按索引强行认定答案。
- 题干内图片下载到本地来源附件目录并改写为本地引用；下载失败保留诊断。
- 保存 `courseId/classId/cpi/dirId/examId/原始题号` 的来源定位，但 URL 查询参数必须脱敏。

**测试至少覆盖：**

- 四种支持题型。
- 多选答案顺序变化。
- 填空多空及多个等价答案。
- 缺答案。
- 题目/答案数量不一致。
- 页面结构完全变化。
- 重复抓取产生相同规范化指纹。

**提交：** `feat(chaoxing): parse accessible self-test questions`

### Task 8：实现导入任务、预览、去重和事务提交

**文件：**

- 创建 `src-tauri/src/imports/service.rs`
- 扩展 `src-tauri/src/db.rs`
- 增加 Commands 和测试

**状态机：**

```text
queued -> authenticating -> discovering -> fetching -> parsing -> review -> importing -> completed
                                                     \-> failed
任意非终态 -> cancelling -> cancelled
```

数据库现有 `status` CHECK 不包含全部新值时，迁移必须重建表或把细阶段放入 `stage`，不得让 Rust 状态与 SQLite 约束冲突。

**要求：**

- 每个远程来源先保存原始响应快照，再解析。
- 快照使用 SHA-256 去重并保存到应用数据目录，不覆盖旧快照。
- 规范化题目指纹用于重复题提示，不能自动删除内容不同的近似题。
- 用户选择接受/拒绝/合并后，单个 SQLite 事务写入题目、选项、答案别名和来源。
- 事务失败不能留下半导入题目。
- 重试复用已有安全快照时，不重复请求远端。

**提交：** `feat(imports): add reviewed transactional import pipeline`

### Task 9：实现桌面导入界面和浏览器模拟服务

**文件：**

- 创建 `src/views/ImportView.vue`
- 创建 `src/stores/imports.ts`
- 创建 `src/features/imports/*`
- 修改路由、导航、`appService.ts`、Zod 类型
- 浏览器服务仅增加固定的模拟账号、课程和导入任务

**交互要求：**

- 所有流程可用键盘完成。
- 登录方式、账号状态、课程多选、来源多选和目标题库清晰分层。
- 密码框不支持复制到日志，不自动回填，不在离开页面后保留值。
- 任务列表显示进度、当前阶段、已解析、待校对、失败数量和重试入口。
- 预览中可筛选缺答案、解析异常、重复题和不支持题型。
- 未选择目标题库、没有来源或仍有阻断性错误时禁用最终导入。
- 关闭窗口或切换页面不应中断已经持久化的导入任务。

**测试：**

- Vitest：store 状态机、Zod 边界、敏感字段不进入持久化状态。
- Playwright：使用模拟服务完成连接、课程多选、预览、拒绝一题、导入流程，全程不访问外网。

**提交：** `feat(ui): add keyboard-first platform import workflow`

### Task 10：实现已完成作业导入

在自测导入稳定后单独实现，不与 Task 7 混合。

**要求：**

- 只读取用户可正常打开的作业和结果页。
- 区分未完成、已提交待批阅、已批阅和答案已公布。
- 只有页面明确显示为标准答案时标记 `official`。
- 用户答案和教师批注分别保存，不把用户答案冒充标准答案。
- 不调用保存、重做或提交作业接口。
- 不支持的简答、论述、编程题保留候选和原始快照，标记不支持，不丢弃。

**提交：** `feat(chaoxing): import visible completed assignments`

### Task 11：恢复、取消、限速和故障演练

**测试场景：**

- 导入中网络断开。
- 429/503 和 `Retry-After`。
- 登录在抓取中途过期。
- 页面只返回部分题目。
- 应用在 `review` 阶段退出并重启。
- 用户取消任务。
- 同一来源连续导入两次。
- 原始快照损坏。
- SQLite 写入失败并回滚。

重启后只恢复安全的本地阶段；任何需要远端访问的阶段必须重新验证会话。

**提交：** `test(imports): cover recovery and failure boundaries`

### Task 12：Windows 真实验收和发布准备

**必须执行：**

```powershell
npm test
npm run build
npm run test:e2e
cargo fmt --manifest-path src-tauri/Cargo.toml -- --check
cargo test --manifest-path src-tauri/Cargo.toml
npm run check
git diff --check
```

然后执行：

```powershell
npm run tauri -- build
```

**人工验收：**

- 使用安装后的 Windows 应用登录，而不是 Vite 浏览器页面。
- 导入一个小型自测来源，核对源题数、预览数和最终写入数。
- 重启应用后题目、来源和原始快照仍可查看。
- 断开学习通后，已导入题目仍可离线使用。
- Windows 安装包中不包含测试夹具、真实账号信息、Python 或 Chromium。
- 卸载应用不会静默删除用户数据；清除数据必须由应用内明确操作完成。

更新 `README.md`，说明支持范围、登录隐私、数据目录、断开连接和已知限制。

**提交：** `docs: document chaoxing import and desktop verification`

推送：

```powershell
git push -u origin feature/chaoxing-import
```

## 7. 明确不进入本轮的内容

- 隐藏答案提取、接口漏洞利用或抓取无权访问的题目。
- 自动做题、自动交卷、自动刷课、签到和考试辅助。
- OCR、DOCX、XLSX 等其他文件导入器的完整实现。
- 学习通之外的平台连接器。
- 后台周期性登录和无人值守定时抓取。
- Android APK 构建与发布；只保留可移植边界。
- 云端同步账号或上传学习通凭据。

## 8. 开源项目使用规则

| 项目 | 许可证 | 允许用途 | 禁止或谨慎事项 |
|---|---|---|---|
| `notnotype/xxt` | GPL-3.0 | 验证功能范围、观察协议事实和错误场景 | 不复制源码、测试或结构到非 GPL 项目 |
| `Samueli924/chaoxing` | GPL-3.0 | 研究登录变化、Cookie 生命周期和异常类别 | 不引入自动刷课逻辑，不复制实现 |
| `aglorice/new_xxt` | MIT、已归档 | 在保留许可证前提下参考旧作业页面概念 | 不能假设旧接口仍有效 |
| `ocsjs/ocsjs` | MIT | 参考题型 DOM 兼容思路 | 不把油猴运行时嵌入桌面正式版 |

任何真正复制的 MIT 代码都必须在提交说明和第三方声明中标明来源、提交版本和许可证。若无法确认某段实现的来源或许可证，则独立重写。

## 9. 阶段完成定义

只有同时满足以下条件，才能宣布“学习通导入第一阶段完成”：

- 当前多学科分支审查问题已修复并推送。
- 官方 WebView 登录可用，快速登录有安全回退。
- 至少一种真实自测来源通过 Windows 安装版导入成功。
- 源题目数量守恒，没有静默丢题。
- 密码、Cookie 和私密 URL 未进入数据库、日志、前端状态、测试产物和 Git。
- 自测解析、导入事务、恢复和浏览器模拟 E2E 全部通过。
- 导入后断网、重启仍可刷题并查看来源。
- Windows NSIS 或 MSI 安装包构建成功。
- `feature/chaoxing-import` 已推送，工作树干净。

“自动化测试全部通过”只是必要条件，不等于真实学习通兼容性已证实；真实账号的小范围验收也是完成条件。

## 10. 交给 Claude Code 的启动提示词

```text
请先完整阅读：
1. AGENTS.md
2. README.md
3. docs/superpowers/plans/2026-07-25-chaoxing-import.md
4. docs/superpowers/specs/2026-07-15-keyboard-first-multi-subject-ui-design.md

严格按学习通导入计划从 Task 0 开始执行。先核对当前分支和工作树，不要覆盖用户改动。
每个 Task 必须遵循：先补失败测试 -> 最小实现 -> 运行该任务测试 -> 运行相关回归 -> 独立提交。

重要边界：
- 正式学习通连接器只在 Tauri/Rust 层实现，浏览器模式只用模拟数据。
- 不要求或输出我的真实账号密码、Cookie。
- 不绕过验证码、人脸、SSO、访问权限，不实现自动答题或提交。
- 不复制 GPL 项目源码。
- 不捆绑 Python、Selenium、Playwright 或 Chromium 到发布包。
- 不强推、不自动合并 main。

先完成 Task 0，并向我报告修改、测试结果、提交哈希和仍存在的风险；确认无误后再进入 Task 1。
```
