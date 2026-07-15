# QuizDesk 键盘优先多学科界面设计

日期：2026-07-15
状态：待用户书面审查
范围：现有 Vue 3 + TypeScript + Pinia + Tauri 2 + Rust + SQLite 应用的第二阶段界面与交互重构

## 1. 目标

把当前由 `App.vue` 承担的固定三栏刷题页重构成一个可长期扩展的本地学习工作台。本阶段交付必须同时满足：

1. 冷启动先进入学科主页，并提供“继续上次练习”。
2. 信息层级固定为 `学科 → 题库 → 来源文件 → 题目`。
3. 刷题页不保留常驻筛选侧栏，只保留一个“自定义组题”入口。
4. 来源使用稳定 ID 多选，允许同时选择“线上测试 1”和“线上测试 2”等多个来源。
5. 采用已经确认的 A「专注画布」布局和 A1「学习脉搏」统计。
6. 统计首次默认显示，用户可通过顶部按钮或 `S` 隐藏；题目与统计区域比例可拖动并持久化。
7. 所有高频刷题动作都经过统一动作系统，用户可以修改快捷键、选项标记和选项按键。
8. 提供“打乱选项顺序”开关，打乱后仍能正确判题、恢复场次和复盘。
9. 保留现有 374 道题、11 个来源、档案、进度和作答记录，不破坏旧数据库。
10. 界面和领域逻辑保持与 Tauri Windows 打包兼容，并为以后 Android 外壳复用保留边界。

## 2. 本阶段不做的内容

- 不在本轮完成 DOCX、XLSX、OCR 等全部导入适配器。
- 不在本轮完成题目批量编辑、重复题合并、备份恢复的完整管理界面。
- 不在本轮打包 APK；只避免引入阻碍 Android 适配的桌面专属领域逻辑。
- 不允许继续在旧单文件三栏模板上叠加条件分支；主页面必须拆分为路由视图和聚焦组件。

## 3. 已确认的产品决策

### 3.1 启动与导航

- 应用每次冷启动进入学科主页，而不是直接进入答题页。
- 学科主页顶部显示最近一个可继续的活动场次；没有活动场次时显示“开始第一组”。
- 顶部导航承载“学科、题库、导入、统计”，档案切换和全局搜索位于右侧。
- 本阶段实现学科、学科详情和刷题三条可用主路径；尚未完成的管理路径不得伪装为已完成。

### 3.2 学科层级

- 一个学科可以拥有多个题库。
- 一个题库可以关联多个来源文件。
- 题目属于一个题库，并保留一个或多个来源记录。
- 迁移时创建首个学科“Java”，并把现有“Java Web 原始题库”归入该学科。
- 学科卡片仅显示名称、题目数、来源数、题库数和真实题型构成；详细统计进入学科页查看。

### 3.3 刷题工作区

- 页面主体为题目画布，顶部显示当前学科、题库、来源组合、档案和两个主按钮：“统计”“自定义组题”。
- 底部操作条保留掌握、不熟、错题、查看答案和下一题等高频动作。
- 正确答案自动进入下一题的现有行为保留；错误答案停留并显示参考答案。
- 填空题继续支持 `Enter` 提交、`Shift+Enter` 换行和手动改判。

### 3.4 可调统计面板

- 默认比例为题目 78%、统计 22%。
- 中间使用可聚焦的垂直分隔线；拖动改变比例，方向键按小步长微调，双击恢复 78/22。
- 统计宽度受下限和上限约束，同时保证题目画布最小可读宽度；窗口变窄时优先保护题目区域。
- `S` 和顶部按钮切换统计显隐；隐藏不会丢失用户设置的比例。
- 比例和显隐状态按学习档案保存，新档案默认显示统计。
- A1「学习脉搏」展示：本场正确率、当前连续正确、当前学科待复习数、本场最近 10 次作答、当前题库掌握分布、当前题历史。
- 图形必须由真实作答与进度数据生成，不使用装饰性假数据。

### 3.5 自定义组题抽屉

- 点击“自定义组题”或触发对应动作后，从右侧打开覆盖式抽屉；它不会永久占用题目宽度。
- 组题范围限定在当前题库；题库切换在学科页或抽屉顶部完成。
- 来源使用 `source_file_id` 多选，而不是易重复的来源名称字符串。
- 来源区提供搜索、全选、清空、已选数量、每个来源题目数和来源类型。
- 清空全部来源时不把它隐式解释为“全部”，而是禁用“开始本组”并显示明确原因。
- 可同时设置模式、题型、关键词、抽题数量、题目顺序和选项顺序。
- “随机题目顺序”和“随机选项顺序”是两个独立开关。
- 用户的选项乱序默认值来自档案偏好；每次组题可临时覆盖，但临时覆盖不会反写全局偏好。

### 3.6 快捷键与选项标记

- 所有键盘操作统一为稳定的 `ActionId`，界面按钮和物理键都调用相同动作，禁止在组件中散落 `keydown` 分支。
- 初始动作至少包括：打开组题、切换统计、命令面板、搜索、上一题、下一题/提交、查看答案、手动判对、手动判错、掌握、不熟、错题和选项位置 1 至 9。
- 用户可为每个动作绑定一个或多个按键或组合键。
- 用户可选择选项标记方案 `A–D`、`1–4` 或自定义标记序列；标记只代表当前显示位置，不改变数据库中的原始选项身份。
- 快捷键编辑器实时检测同一上下文中的冲突、空绑定和系统保留组合；冲突未解决时不能保存。
- 输入框、文本域、下拉框、IME 组合输入和打开的模态框拥有明确上下文，避免按键穿透。
- `Escape` 始终保留为关闭最上层浮层的安全后备键，即使用户另行绑定关闭动作。
- 每个档案独立保存快捷键和选项标记偏好，并提供“恢复默认”。

初始绑定保持现有用户已经熟悉的方案：

| 动作 | 默认绑定 | 生效上下文 |
| --- | --- | --- |
| 选项位置 1–4 | `A–D` 与 `1–4` | 题目未揭晓且焦点不在可编辑控件 |
| 选项位置 5–9 | `5–9` | 题目未揭晓且焦点不在可编辑控件 |
| 提交/主操作 | `Enter` | 按题型和揭晓状态解释 |
| 下一题 / 上一题 | `J` / `K` | 刷题工作区 |
| 查看答案 | `R` | 题目未揭晓 |
| 手动判对 / 判错 | `C` / `X` | 已揭晓且允许手动改判 |
| 掌握 / 不熟 / 错题 | `M` / `W` / `E` | 刷题工作区 |
| 显示或隐藏统计 | `S` | 刷题工作区 |
| 打开自定义组题 | `F` | 非文本输入上下文 |
| 搜索 | `/` | 无模态框时 |
| 命令面板 | `Ctrl+K` | 全局 |

同一个物理键可以出现在互斥上下文中，例如答题前的 `C` 选择第三项和揭晓后的 `C` 手动判对；如果两个动作可能在同一上下文同时生效，则视为冲突。

### 3.7 选项乱序与判题安全

- 数据库中 `question_options.option_key` 和官方答案保持原始身份，任何显示逻辑都不得原地改写它们。
- 开始场次时为每道选择题生成一次 `canonical option key[]` 显示顺序，并写入 `session_questions.option_order_json`。
- 同一场次中返回上一题、下一题、重启应用或恢复活动场次后，选项顺序保持不变。
- 选项位置上的自定义标记和快捷键先解析为显示位置，再映射到原始 `option_key`；提交给 Rust 判题层的始终是原始 key。
- 多选题把所有原始 key 排序后提交，确保显示顺序不会影响等价性。
- 填空题不参与选项乱序。
- 判断题默认不参与乱序，避免“正确/错误”位置变化造成习惯性误触；以后可以增加独立的高级开关。
- 后端必须验证传入的显示顺序是该题全部原始 key 的无重复全排列。验证失败则拒绝创建场次，不静默回退。

## 4. 信息架构与页面边界

建议路由：

| 路由 | 责任 |
| --- | --- |
| `/subjects` | 学科主页、继续上次场次、新建学科入口 |
| `/subjects/:subjectId` | 学科概览、题库列表、真实题型分布、开始练习 |
| `/quiz/:sessionId` | 专注画布、统计面板、作答和场次报告 |
| `/settings/shortcuts` | 完整快捷键、选项标记与选项乱序默认值 |

覆盖式组件：

- `QuizComposerDrawer`：多来源组题，不参与路由历史。
- `LearningPulsePane`：可调宽度、可隐藏的统计区。
- `CommandPalette`：调用统一动作。
- `ShortcutEditorDialog`：也可从设置页内打开单项录键弹窗。
- `SessionReport`：答题完成后在刷题路由中替换题目画布。

## 5. 前端模块边界

`App.vue` 只负责初始化、全局错误边界、应用外壳和路由出口。建议拆分如下：

```text
src/
  app/
    AppShell.vue
    router.ts
  views/
    SubjectsView.vue
    SubjectDetailView.vue
    QuizView.vue
    ShortcutSettingsView.vue
  features/
    subjects/
      SubjectCard.vue
      subjectSelectors.ts
    quiz/
      QuizComposerDrawer.vue
      QuestionCanvas.vue
      OptionList.vue
      LearningPulsePane.vue
      ResizableSplitPane.vue
      SessionReport.vue
      optionPresentation.ts
      questionFilter.ts
    shortcuts/
      actionRegistry.ts
      keyboardDispatcher.ts
      keybindingValidation.ts
      ShortcutRecorder.vue
  stores/
    workspace.ts
    quiz.ts
    preferences.ts
  services/
    appService.ts
    browserService.ts
  types/
    app.ts
    preferences.ts
```

边界规则：

- `questionFilter.ts` 只接收题目和组题条件，返回匹配题目，不访问 Pinia 或 DOM。
- `optionPresentation.ts` 只负责生成和验证显示顺序、把显示位置映射为原始 key。
- `actionRegistry.ts` 定义动作元数据和默认绑定；`keyboardDispatcher.ts` 只做上下文匹配和派发。
- `ResizableSplitPane.vue` 不知道统计内容，只管理比例、隐藏状态、ARIA separator 和偏好更新。
- Tauri 与浏览器预览必须实现同一个服务接口；浏览器预览不可拥有独立的业务规则副本。

## 6. SQLite 与数据契约

新增 `0002_subjects_preferences_and_session_options.sql`，迁移过程由 Rust 按 `PRAGMA user_version` 顺序执行。

### 6.1 新表与字段

```sql
CREATE TABLE subjects (
  id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  description TEXT NOT NULL DEFAULT '',
  accent TEXT NOT NULL DEFAULT '#19764d',
  sort_order INTEGER NOT NULL DEFAULT 0,
  created_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  archived_at TEXT
);

ALTER TABLE question_banks ADD COLUMN subject_id TEXT REFERENCES subjects(id) ON DELETE RESTRICT;

ALTER TABLE quiz_sessions ADD COLUMN current_position INTEGER NOT NULL DEFAULT 0;

CREATE TABLE profile_preferences (
  profile_id TEXT NOT NULL REFERENCES profiles(id) ON DELETE CASCADE,
  key TEXT NOT NULL,
  value_json TEXT NOT NULL,
  updated_at TEXT NOT NULL DEFAULT CURRENT_TIMESTAMP,
  PRIMARY KEY(profile_id, key)
);

ALTER TABLE session_questions ADD COLUMN option_order_json TEXT NOT NULL DEFAULT '[]';

UPDATE quiz_sessions AS old
SET status = 'abandoned'
WHERE old.status = 'active'
  AND EXISTS (
    SELECT 1 FROM quiz_sessions AS newer
    WHERE newer.profile_id = old.profile_id
      AND newer.status = 'active'
      AND (
        newer.started_at > old.started_at OR
        (newer.started_at = old.started_at AND newer.id > old.id)
      )
  );

CREATE UNIQUE INDEX idx_quiz_sessions_one_active_profile
  ON quiz_sessions(profile_id) WHERE status = 'active';
```

迁移随后创建稳定 ID 的 Java 学科，把所有现有未归类题库归入 Java，并验证不存在 `subject_id IS NULL`。SQLite 新增列暂时保持可空以兼容 `ALTER TABLE` 限制；所有写入 API 和迁移审计把非空归属作为应用级不变量。

每个档案最多保留一个活动场次。存在活动场次时启动新组题，界面先提供“继续原场次”或“放弃并开始新场次”；只有用户确认后，Rust 才在同一事务中把旧场次标为 `abandoned` 并创建新场次。

### 6.2 Bootstrap DTO

`Bootstrap` 增加：

- `subjects: Subject[]`
- `banks[].subjectId`
- `sources: SourceSummary[]`，包含稳定 ID、显示名称、类型和总题目数
- `questions[].sourceFileIds`，保留一道题的全部来源关联；当前 374 道题也按同一数组契约返回
- `preferences: ProfilePreferences`
- `activeSession: ActiveSessionSummary | null`
- `stats: ProfileStatsSummary`

所有前端响应继续先经过 Zod 解析；Rust DTO 使用 camelCase 序列化。数据库查询失败、Zod 失败或迁移审计失败都进入可恢复的初始化错误页，并保留错误详情供诊断。

### 6.3 偏好键

第一版固定以下偏好，不把任意 UI 临时状态写入数据库：

- `quiz.statsVisible: boolean`，默认 `true`
- `quiz.statsRatio: number`，默认 `0.22`，合法范围 `0.17..0.34`
- `quiz.shuffleOptions: boolean`，默认 `false`
- `quiz.optionLabels: string[]`，默认 `A..I`
- `keyboard.bindings: Record<ActionId, KeyChord[]>`

偏好写入使用 upsert，Rust 和 Zod 两侧都校验。损坏的单个偏好回退到该项默认值并给出一次非阻断提示，不影响题库启动。

## 7. 数据流

### 7.1 启动

1. Rust 运行迁移并审计 374 题、11 来源和 Java 学科归属。
2. `bootstrap` 返回档案、学科、题库、来源摘要、题目、偏好、活动场次（含当前位置）和统计摘要。
3. `workspace` store 保存稳定实体；`preferences` store 保存当前档案偏好。
4. 路由进入 `/subjects`，活动场次只作为“继续上次”卡片，不强制跳转。

### 7.2 组题

1. 用户在当前题库打开组题抽屉。
2. 选择一个或多个 `sourceFileId`、题型、关键词、模式、数量和两个乱序开关。
3. 纯函数根据条件过滤；题目顺序随机只改变 question ID 列表。
4. `optionPresentation` 为每道题生成原始 key 的显示顺序。
5. Rust 在事务中验证题目属于当前题库、选项顺序是合法全排列，然后写入场次和 `session_questions`。
6. 路由进入 `/quiz/:sessionId`。

### 7.3 作答

1. 键盘事件解析为 `ActionId`。
2. 选项动作解析当前显示位置，得到原始 key。
3. 前端以原始 key 提交，Rust 使用原始答案判定并写 attempts/progress。
4. 返回的新进度同时更新题目、学习脉搏和当前场次状态。
5. 恢复场次时从 `session_questions.option_order_json` 重建相同显示顺序。

用户在上一题、下一题或直接跳题时同步更新 `quiz_sessions.current_position`；崩溃或关闭应用后以数据库位置恢复，不依赖浏览器历史。

## 8. 错误与边界条件

| 情况 | 行为 |
| --- | --- |
| 没有选择来源 | 禁用开始按钮，提示“至少选择一个来源” |
| 选中来源无匹配题目 | 显示各过滤条件造成的 0 题结果，不创建空场次 |
| 抽题数量大于匹配数 | 明示实际将抽取的数量，不复制题目补足 |
| 来源名称重复 | 仍按 `sourceFileId` 区分，显示文件名和类型辅助识别 |
| 快捷键冲突 | 标出冲突双方，保存按钮禁用 |
| 录入 IME 组合键 | 不触发动作，也不把 keyCode 229 录成绑定 |
| 选项标签少于选项数量 | 设置不能保存；旧损坏配置回退默认标签 |
| 非法选项顺序 | Rust 拒绝创建或恢复场次，并保留数据库原记录供诊断 |
| 统计分隔线拖到极端 | clamp 到合法范围，不让题目低于最小宽度 |
| 窗口不足以并排显示 | 统计改为覆盖式抽屉；题目保持完整宽度 |
| 切换档案 | 先关闭当前浮层，再载入该档案偏好和活动场次 |
| 当前场次尚无作答 | 正确率显示 `—`，不把无数据误写为 0% |

## 9. 无障碍与键盘规则

- 任何可点击控件都有可见焦点状态和可读名称。
- 分隔线使用 `role="separator"`、`aria-orientation="vertical"`、`aria-valuemin/max/now`。
- 抽屉和对话框打开后移动焦点、限制焦点范围，关闭后归还触发按钮。
- 答题热键在可编辑控件中不生效；填空题 Enter 规则是显式上下文例外。
- 自定义绑定显示规范化后的键名，支持键盘完成录制、删除、恢复默认和保存。
- 所有鼠标按钮都调用动作系统，因此快捷键和点击路径不会产生两套行为。

## 10. 验收与测试策略

### 10.1 TypeScript 单元测试

- 多来源并集过滤、题型/关键词交集过滤、0 结果和数量上限。
- 选项乱序是合法全排列；同一场次映射稳定；显示位置能映射回原始 key。
- 单选、多选和判断题在显示乱序后仍提交正确原始答案。
- 动作上下文、IME 隔离、可编辑控件隔离、冲突检测和恢复默认。
- 统计比例 clamp、默认值和显隐偏好序列化。

### 10.2 Rust 测试

- 0001 数据库可以无损升级到 0002，仍有 374 题、11 来源、1 个 Java 学科和 1 个归属题库。
- 迁移幂等，重新启动不重复创建学科。
- 偏好按档案隔离，损坏值回退不破坏其他偏好。
- 场次拒绝缺失、重复或包含外来 key 的选项顺序。
- 选项映射保存和读取一致，原始答案判题不受显示顺序影响。

### 10.3 Vue/Playwright 验收

- 冷启动显示多学科主页，Java 卡片使用真实统计。
- 进入 Java → Java Web，打开组题抽屉并同时选择两个来源。
- 开启选项乱序后用自定义按键完成一道题，结果与官方答案一致。
- 返回上一题或刷新恢复场次后，选项顺序不变。
- 拖动统计分隔线、用方向键微调、双击重置、按 `S` 隐藏并重启验证持久化。
- 完整核心流程无需鼠标：进入继续场次、答题、查看答案、标记状态、下一题和完成报告。
- 浏览器控制台无 error；Windows Tauri 构建通过。

## 11. 实施切片

本设计作为一个功能主题，但实施分为可单独验证的六个切片：

1. 0002 数据迁移、学科/来源/偏好/活动场次数据契约。
2. 路由外壳、学科主页和学科详情。
3. 多来源组题抽屉和纯函数过滤。
4. 选项显示映射、场次持久化和安全判题。
5. 统一动作系统、快捷键设置和选项标记设置。
6. 专注画布、可调学习脉搏统计、报告与完整 E2E。

每个切片遵循测试先行：先写能准确失败的最小测试，确认失败原因，再写最小实现并运行完整相关测试。生产代码全部完成后再构建 Windows 安装包和推送远端。

## 12. 视觉基准

- 已确认方案：A「专注画布」+ A1「学习脉搏」。
- 首屏学科卡片采用三列自适应网格；窄桌面降为两列。
- 使用离线可用的中文系统字体栈，标题允许衬线回退，正文使用清晰无衬线字体。
- 主色保持克制的深绿；不同学科只在小面积标记中使用辅助色，不让整张卡片变成彩色装饰。
- 不使用常驻深色左栏、紫色渐变、无意义图标或虚构数据填充空白。
- 本地交互原型保存在 `.superpowers/brainstorm/`，不进入产品构建和 Git 历史。

## 13. 设计自检结论

- 未留下未决占位符或需要实现者自行猜测的关键选择。
- 多来源、选项乱序、自定义按键和判题之间使用原始 option key 建立了单一可信映射。
- 学科层级与现有单题库数据兼容，迁移有明确的默认归属和审计条件。
- 统计面板的每项数据都有来源，未把原型示例数值当成生产数据。
- 范围限制在本轮界面与支撑数据，不混入完整导入、管理和备份子系统。
