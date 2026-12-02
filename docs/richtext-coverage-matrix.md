# Plinth 富文本编辑覆盖矩阵与缺陷清单

> 状态：**R1 + R2 + R3 + R4 + B-01 ~ B-10 全部完成（全量绿灯）**。本文档将「手工点测一个修一个」的被动模式，升级为可量化、可自动回归的工程覆盖体系。

---

## 1. 背景、摸底基线与盲改边界

### 1.1 当前代码与测试基线（实测摸底）

对当前仓库核心编辑器与实时预览层进行静态与测试分布摸底，关键数据如下：

| 层级 / 模块 | 代码路径 | 代码规模 | 当前测试覆盖 | 核心观察 |
| :--- | :--- | :--- | :--- | :--- |
| **富文本内核** | [`crates/plinth-richtext/src/`](../crates/plinth-richtext/src/lib.rs) | ~5,800+ 行（`commands.rs` 1,299 行、`layout.rs` 1,472 行、`mapping.rs` 768 行、`clipboard.rs` 536 行、`decorations.rs` 513 行、`session.rs` 468 行、`input_rules.rs` 337 行等） | 仅 **22 个 `#[test]`**（`mapping.rs` 6、`commands.rs` 5、`clipboard.rs` 4、`input_rules.rs` 3、`session.rs` 2、`decorations.rs` 1、`layout/widgets.rs` 1、`layout.rs` **0**） | 内核单测严重稀疏；`commands.rs`、`layout.rs` 与 `session.rs` 过度依赖顶层集成测试兜底。 |
| **增量解析与行内显隐** | [`crates/plinth-preview/src/markdown/`](../crates/plinth-preview/src/markdown/reveal.rs) | `reveal.rs` 607 行、`incremental.rs` 525 行、`enter.rs` 577 行、`cells.rs` 390 行等 | 中等，但增量与全文对齐缺少每步随机验证 | `reparse_local` 遇围栏/公式/脚注/HTML/链接定义/`[TOC]`/YAML 即 `return None` 回退全文解析。 |
| **应用层实时预览胶水** | [`crates/plinth-app/src/app/preview/markdown/`](../crates/plinth-app/src/app/preview/markdown/live.rs) | **5,647 行**（`scroll.rs` 757、`properties.rs` 730、`live.rs` 597、`images.rs` 596、`live_caret.rs` 470 等） | 与内核状态耦合紧密，局部状态清理分散 | 宿主层逻辑偏重，`LiveState` 瞬态字段分散在多条交互路径中。 |
| **端到端快照与不变量** | [`crates/plinth-app/src/app/snapshot/preview/`](../crates/plinth-app/src/app/snapshot/preview/invariants.rs) | ~110+ 个集成/快照测试（含 `invariants.rs` 15 条不变量） | 骨架优秀，但 [`invariant_11_deterministic_random_edit_fuzz`](../crates/plinth-app/src/app/snapshot/preview/invariants.rs#L1009-L1128) 仅跑 **60 步 / 11 个基础动作** | 缺少 `Delete`、`Tab`/`⇧Tab`、`⇧Enter`、选区替换、`Undo`/`Redo` 交错、IME、表格、围栏、CRLF、Emoji。 |

### 1.2 盲改安全分层（AI 自主修复边界）

为确保「交由 AI 集中盲改」时既能高效率清零隐藏 Bug，又绝不擅自改坏产品原有体验，所有需求与缺陷严格划分为两类：

- **A 类 — 可直接交由 AI 盲改的「标准答案区」（约占 75%）**
  - **判定标准**：存在数学/工程上的唯一正确性，改对不会引起主观争议。
  - **覆盖范围**：UTF-8 字符边界与字节/字符偏移换算、`usize` 下溢/越界防护、`reparse_local` 与全文 `parse` 逐字段等价、任意操作序列连续 `Undo`/`Redo` 100% 闭环、隐藏标记选区删除平衡修复、跨块删除与粘贴不破坏 Markdown 语法结构、视图坐标 `hit_test` ↔ `caret_point` 往返一致、异步解析追平时滚动不漂移、永不 panic。
- **B 类 — 须产品拍板后再改的「主观手感约定区」（约占 25%）**
  - **判定标准**：不同即时渲染写作工具之间存在交互习惯分歧，改错方向会直接改变用户体感。
  - **操作铁律**：**未确认前绝不擅自更改现有行为**，仅先补齐“锁住当前行为”的回归测试；确认约定后再统一落代码。

#### B 类主观手感待拍板清单（~10 项）

| 编号 | 交互场景 | 当前 Plinth 实现 | 理想即时排版预期 / 常见惯例 | 落地约定 | 状态 |
| :---: | :--- | :--- | :--- | :--- | :---: |
| **B-01** | 空列表项按 `Enter` | 退出一层缩进，顶层则退回普通段落（[`enter.rs`](../crates/plinth-preview/src/markdown/enter.rs)） | 逐级退回上一层缩进，顶层退回普通段落；部分编辑器一步清空 | 维持逐级退出，已由矩阵用例锁定 | 已完成并锁定 |
| **B-02** | 空引用行 `> ` 按 `Enter` | 退出一层引用，顶层退回普通段落 | 空引用行回车退出一层引用（或连续两次退出） | 维持空引用行 `Enter` 退出一层（嵌套退回保留外层分隔行 `>\n> `） | 已完成并锁定 |
| **B-03** | 表格最后一行末列按 `Enter` / `Tab` | `Tab` / `Enter` 走 `cells::step` 自动新增行，`⌘Enter` 插入下方行；新增 `⌘⇧Enter` 从表格下方跳出段落（[`commands.rs`](../crates/plinth-richtext/src/commands.rs)） | `Tab` / `Enter` 扩展单元格，组合键跳出表格 | 保留 `⌘Enter` 末行加行，新增 `⌘⇧Enter`（`LeaveTable`）从表格下方另起空段 | 已完成并锁定 |
| **B-04** | 光标进入行内标记 `**bold**` 展开时机 | 光标接触（进入或贴边）元素即显露该元素标记（[`reveal.rs`](../crates/plinth-preview/src/markdown/reveal.rs)） | 落入原地无跳变显露或贴边显露，不破坏行内排版对齐 | 维持接触即显露，已由矩阵用例锁定 | 已完成并锁定 |
| **B-05** | 行内成对符号（`*`、`` ` ``、`~`、`$`）自动闭合 | 在 [`input_rules.rs`](../crates/plinth-richtext/src/input_rules.rs) 提供显式开关控制的 `plan_inline_pair_rule` 与 `plan_inline_pair_skip` | 可选成对补全 + 按右符号跳出 | 默认关闭以免干扰常规键入；开启时支持两段式单步 Undo 与右定界符跳过 | 已完成并锁定 |
| **B-06** | 块前缀输入规则（`# `、`- `、`1. `、`> `、`---`） | [`input_rules.rs`](../crates/plinth-richtext/src/input_rules.rs) 统一扩展中文全角块前缀（`＃`、`＞`、`1、` / `1．` + 空格）与独立分隔线（`---` / `***` / `___` + `Enter`）两段式规则 | 输入前缀加空格即时转换，按一次 `Backspace`/`Cmd+Z` 可撤回转换保留文本 | 两段式原子事务支持第 1 次 Undo 还原输入、第 2 次 Undo 撤回触发键，IME 组字期间不触发 | 已完成并锁定 |
| **B-07** | 单击文末下方空白区 | 创建一个可收回空段（[`LiveState::matching_empty_paragraph`](../crates/plinth-richtext/src/session.rs)） | 直接聚焦末段或打开可编辑空段 | 维持现状并由 `EditTransient` 互斥枚举收口状态残留 | 已完成并锁定 |
| **B-08** | 正文段首按 `Backspace` 遇到上方代码块/表格 | 当前 `plan_backspace`（[`commands.rs`](../crates/plinth-richtext/src/commands.rs)）仅把光标移入代码块末尾或表格末格，不删结构 | 移入上一块末尾而不破坏围栏/表格结构 | 维持只移光标的保护策略，已由矩阵用例锁定 | 已完成并锁定 |
| **B-09** | 有序列表中间插入/删除项 | `plan_enter` 自动顺延重排；退格删除空有序项时调用 [`renumber_after_removal`](../crates/plinth-preview/src/markdown/enter.rs) 同步重编下方序号（[`commands.rs`](../crates/plinth-richtext/src/commands.rs)） | 插入顺延重排；删除空项后连续重编号 | 插入顺延重排维持；空有序项退格剥离标记时原子重排后续同层序号并支持单步 Undo | 已完成并锁定 |
| **B-10** | 在非实时块（代码块/公式）首行按 `Backspace` | [`plan_fenced_backspace`](../crates/plinth-richtext/src/commands.rs) 仅允许空围栏整块删除或裸开行剥离围栏 | 空代码块按 `Backspace` 退化为普通段落 | 维持保护策略并补齐多语言 / CRLF / 裸开行回归测试 | 已完成并锁定 |

---

## 2. 富文本编辑行为覆盖矩阵（Editable Markdown Spec Matrix）

状态图例：**已测**（核心断言明确覆盖）｜**弱覆盖**（仅零散场景提及，缺边界与组合）｜**缺口**（尚无针对性测试）。

### M-1 块级结构编辑矩阵

| 编号 | 场景与输入 | 期望结果（标准契约） | 当前覆盖状态 | 风险等级 | 是否可盲改 |
| :--- | :--- | :--- | :---: | :---: | :---: |
| **M-1.1** | 普通段落中/末尾 `Enter` & `⇧Enter` | `Enter` 拆段并在必要时保留分隔空行；`⇧Enter` 插入硬换行 `  \n`（保留行尾风格 LF/CRLF） | 已测 | 中 | A（标准契约） |
| **M-1.2** | 标题（H1–H6）中段/行首/行尾 `Enter` & `Backspace` | 标题行尾 `Enter` 生成普通段落而非新标题；行首 `Backspace` 剥离 `# `；空段落追回不留幽灵分隔行 | 弱覆盖 | 中 | A（行首/换行语义） |
| **M-1.3** | 无序/有序/任务列表（1~3 层嵌套）`Enter` | 非空项延续同级同类型列表（有序自增，任务重置为 `[ ]`）；空项逐级减缩进直至退回正文；有序项插入重排下方序号 | 已测（单层）/ 缺口（3 层嵌套） | 高 | B-01 / B-09 |
| **M-1.4** | 列表项 `Tab` / `⇧Tab` 缩进联动 | 仅当存在合法上一同级/父级项时允许缩进；联动缩进其子项与多行续行；光标相对文本位置保持正确 | 弱覆盖 | 高 | A（偏移正确性） |
| **M-1.5** | 列表项行首 `Backspace` | 光标紧跟 `- ` / `1. ` / `- [ ] ` 后退格：先移除列表标记保留正文；跨空行退格不误合并两块 | 弱覆盖 | 高 | A |
| **M-1.6** | 引用块（单层/多层 `> > `）及引用内嵌套列表 | `Enter` 延续当前引用前缀；空引用行 `Enter` 退出一层；`Backspace` 在 `> ` 后剥离一层引用；`⇧Enter` 保持同段引用换行 | 弱覆盖 | 高 | B-02 |
| **M-1.7** | 围栏代码块 & `$$` 数学块（`Enter` / `Backspace` / `Delete` / `⌘Enter`） | 块内允许自由编辑；`Backspace` / `Delete` 严禁把开闭围栏删残；`⌘Enter` 从闭合围栏下方逃逸出新段落 | 弱覆盖 | 高 | B-10 |
| **M-1.8** | 块间折叠分隔行与多余空行（`Enter` / `Backspace` / `Delete`） | 多次 `Enter` 后等次数 `Backspace` 精确还原，不残留幽灵空行；唯一分隔空行上 `Backspace` 只退回上一段末尾 | 已测（基础）/ 弱覆盖（混排块） | 高 | A |
| **M-1.9** | 分割线（`---`）与 YAML Frontmatter 边界 | `---` 下方/上方编辑不误触发缩进或跨块错位；YAML 属性区编辑/折叠/焦点切换保持像素与偏移稳定 | 弱覆盖 | 中 | A |

### M-2 行内标记显隐与选区矩阵

| 编号 | 场景与输入 | 期望结果（标准契约） | 当前覆盖状态 | 风险等级 | 是否可盲改 |
| :--- | :--- | :--- | :---: | :---: | :---: |
| **M-2.1** | 光标进出 `**bold**`、`*italic*`、`~~del~~`、`==mark==` | 离开时隐藏定界符，接触或进入时原地显露；嵌套如 `***bold italic***` 或 `**a *b* c**` 显隐与偏移映射准确 | 弱覆盖 | 高 | B-04 / A（偏移） |
| **M-2.2** | 行内代码 `` `code` `` & 行内公式 `$math$` | 内部 `==`、`*`、`_` 不误触发高亮或斜体；源码与渲染态切换时光标落点精确对应 | 弱覆盖 | 中 | A |
| **M-2.3** | Markdown 链接 `[text](url)`、`[[wikilink]]`、`![img](url)` | 默认显示标签/渲染态；点击或键盘进入显露完整语法；拖拽部分 Wikilink 标签保留在标签内不泄露 `[[` | 已测（部分）/ 弱覆盖 | 高 | A |
| **M-2.4** | 跨行内标记选区删除与平衡修复（`plan_repair_emphasis`） | 删除横跨多段或半边 `**` 时自动平衡修复，不留孤立未闭合定界符；完全选中时连隐藏标记一并删净 | 已测（部分）/ 弱覆盖（嵌套） | 高 | A |
| **M-2.5** | 紧贴隐藏标记边缘打字（前/后边界） | 在隐藏语法外侧打字不误吸进加粗/链接内部；在内部末尾打字自然延续样式（或按约定归属） | 缺口 | 高 | B-04 / A |
| **M-2.6** | 双击/三击选词选段 & 异步解析追平时选区保持 | 中文分词与英文单词双击边界正确；三击按 Markdown 段落选取；后台解析追平时选区范围不漂移 | 已测 | 中 | A |

### M-3 光标导航、空行与视口稳定矩阵

| 编号 | 场景与输入 | 期望结果（标准契约） | 当前覆盖状态 | 风险等级 | 是否可盲改 |
| :--- | :--- | :--- | :---: | :---: | :---: |
| **M-3.1** | 左右方向键跨越隐藏前缀与折叠分隔行 | `visible_position` 自动跳过隐藏标记与折叠分隔行；不会死循环或卡在不可见偏移上；不会在第 0 行下溢 | 弱覆盖（含 D5 隐患） | **极高** | A |
| **M-3.2** | 上下方向键在折行、跨块与空行间移动 | 保持 `goal_x` 目标横坐标不跑偏；折行边界正确维护 `row_affinity`（`line_end` 上/下行归属）；不跳过可编辑空行 | 已测（基础）/ 缺口（混排） | 高 | A |
| **M-3.3** | `Home` / `End` / `⌘←` / `⌘→`（含长中文折行） | 在软折行处停在当前**显示行**首尾，而非整段源码首尾；`End` 后不跳到下一显示行行首 | 已测（基础）/ 弱覆盖 | 中 | A |
| **M-3.4** | 鼠标点击与光标往返一致（`hit_test` ↔ `caret_point`） | 任意段落、标题、列表、引用、公式、空白行点击后的字节偏移反查屏幕坐标偏差在半字符内 | 已测（`invariant_1`） | 高 | A |
| **M-3.5** | 文末空白点击空段生命周期 | 点击文末创建可收回空段；立即按 `Backspace` 一键收回；光标移走或编辑后空段状态及时清理，不污染后续编辑 | 弱覆盖 | 高 | B-07 / A |
| **M-3.6** | 快打追平异步解析 & 长文档同步增量重解析 | 异步解析滞后期间视口零漂移；长文档常规局部编辑首帧同步 `is_checked == true` 且 `reparse_local == parse` | 已测（`invariant_4/12`） | **极高** | A |

### M-4 输入规则与两段式撤销矩阵

| 编号 | 场景与输入 | 期望结果（标准契约） | 当前覆盖状态 | 风险等级 | 是否可盲改 |
| :--- | :--- | :--- | :---: | :---: | :---: |
| **M-4.1** | `[] ` / `-[] ` / `- [ ` + 空格转任务列表 | 自动转为 `- [ ] `；第 1 次 Undo 退回 `[] `，第 2 次 Undo 撤回空格；IME 组字期间严禁触发 | 已测 | 中 | A |
| **M-4.2** | 行首输入第 3 个 `` ` `` 或 `~` + 开围栏回车闭合 | 自动补齐闭围栏；第 1 次 Undo 移除自动补齐的闭围栏，第 2 次 Undo 撤回第 3 个符号或换行 | 已测 | 中 | A |
| **M-4.3** | 常用 Markdown 块前缀规则（`# ` / `- ` / `1. ` / `> ` / `---`） | 待确认是否统一纳入 [`input_rules.rs`](../crates/plinth-richtext/src/input_rules.rs) 两段式事务，使自动格式化均可单步独立 Undo | **缺口** | 中 | B-06 |
| **M-4.4** | 行内成对符号补全与右符号跳出 | 待确认是否启用；若启用必须支持 IME 不误触及单步 Undo 撤销右半边闭合符 | **缺口** | 低 | B-05 |

### M-5 表格与剪贴板矩阵

| 编号 | 场景与输入 | 期望结果（标准契约） | 当前覆盖状态 | 风险等级 | 是否可盲改 |
| :--- | :--- | :--- | :---: | :---: | :---: |
| **M-5.1** | 表格单元格内 `Tab` / `⇧Tab` / `Enter` | 准确按列序步进、跨表头分隔行；末格/末行自动新增整行空单元格；不在分隔行上崩溃或错位 | 弱覆盖 | 高 | B-03 / A |
| **M-5.2** | 转义竖线 `\|`、无首尾 `|`、不齐列数与 CRLF 表格 | [`cells.rs`](../crates/plinth-preview/src/markdown/cells.rs) 正确切分单元格；CRLF 下行偏移与新增行换行符严格保持 `\r\n` | **缺口** | 高 | A |
| **M-5.3** | 空单元格点击、宽表横向滚动与工具栏行列增删对齐 | 单击即入格；列增删/对齐修改后不丢失非空内容且光标落在合法位置 | 已测 | 中 | A |
| **M-5.4** | 选中含隐藏标记文本的复制/剪切（HTML + 纯文本 + 显式 Markdown） | 复制选区自动补全或剥离半截标记；粘贴 URL 自动套选中文字为链接；粘贴 TSV 自动转 Markdown 表格；HTML 粘贴转干净 Markdown | 已测（基础）/ 弱覆盖（嵌套跨块） | 中 | A |

### M-6 中文、Emoji、IME 与 CRLF 跨平台边界矩阵

| 编号 | 场景与输入 | 期望结果（标准契约） | 当前覆盖状态 | 风险等级 | 是否可盲改 |
| :--- | :--- | :--- | :---: | :---: | :---: |
| **M-6.1** | 4 字节 Emoji / ZWJ 合字（如 `👨‍👩‍👧‍👦`）与中文混排 | 光标左右移动、点击命中、`Backspace` / `Delete` 按 grapheme 还是 scalar 一致且**绝不在多字节中间切裂** | **缺口** | **极高** | A |
| **M-6.2** | 中文 IME preedit 组合态（段落、标题、列表、表格单元格） | 组合态文字原位带下划线排版；组合期间不误触发输入规则、不乱跳滚动条；取消或上屏后偏移与选区无错位 | 弱覆盖 | **极高** | A |
| **M-6.3** | 全量编辑动作在 CRLF（`\r\n`）文档下的表现 | `Enter`、`⇧Enter`、输入规则、表格增行、跨块删除与粘贴均不混入孤立 `\n`，且 `rope` 行尾识别不偏移 | 弱覆盖 | 高 | A |

---

## 3. 当前代码库结构性缺陷与高危缺口清单

以下条目均基于仓库实际源码与测试统计得出（无臆测）：

| ID | 优先级 | 问题摘要与代码证据 | 影响面 | 是否可盲改 |
| :---: | :---: | :--- | :--- | :---: |
| **D1** | **P0** | **字符偏移 vs UTF-8 字节偏移双轨制风险**：`plinth-core` 统一使用字符偏移，而 `plinth-richtext` / `plinth-preview` 混用字节偏移与字符偏移。例如 [`commands.rs`](../crates/plinth-richtext/src/commands.rs#L623-L643) 中 `plan_list_shift` 直接把 `enter::shift` 返回的字节 `Range` 加到字符行首 `start = rope.line_to_char(line)` 上（目前因行首缩进/引用前缀恰好是纯 ASCII 才未暴露崩溃，一旦前缀或逻辑演化接入非 ASCII 即越界）；`EnterPlan` 亦同时混存字节长度（`generated_len`）与字符偏移（`replace` / `caret`）。 | 中文、Emoji、多字节字符编辑与扩展规则 | **A（必改）** |
| **D2** | **P0** | **三层解析态并行过渡窗口**：异步全文解析 + 块级增量 [`reparse_local`](../crates/plinth-preview/src/markdown/incremental.rs#L4) + 实时块内 [`reveal_blocks`](../crates/plinth-preview/src/markdown/reveal.rs#L41)。一旦输入沾到 ```` ``` ````、`$$`、`[^`、`<`、`]:`、`[TOC]` 或跨空行边界，`reparse_local` 会直接 `return None` 回退异步全文解析，在「旧 AST + 新文本 + 临时 `LiveLeaf`」重叠的那几帧最容易冒出偶发跳动或光标异常。 | 快打输入、复杂文档编辑稳定性 | **A（加固验证）** |
| **D3** | **P0** | **`plinth-richtext` 核心无 GUI 单测严重不足**：5,800+ 行内核代码仅 **22 个 `#[test]`**，其中 `layout.rs`（1,472 行）为 **0 个独立单测**、`commands.rs`（1,299 行）仅 5 个、`session.rs`（468 行）仅 2 个、`decorations.rs`（513 行）仅 1 个。大量边界组合缺乏快速反馈。 | 整体回归质量与修改信心 | **A（优先补测）** |
| **D4** | **P1** | **`LiveState` 瞬态字段碎片化 + 宿主胶水偏重**：[`LiveState`](../crates/plinth-richtext/src/session.rs#L27-L44) 维护 8 个彼此耦合的状态位（`layout_caret`、`empty_paragraph`、`goal`、`line_end`、`table_edit_revision`、`followed`、`editing`、`clicked`），分布在 [`plinth-app/src/app/preview/markdown/`](../crates/plinth-app/src/app/preview/markdown/live.rs) 5,647 行代码里分散清理。任何一条新路径漏清其中一个字段，都会表现为诡异的“偶尔某次多跳一行 / 偶尔无法收回空行”。 | 光标跟随、空段收回、表格后滚动稳定性 | **A（状态收口）** |
| **D5** | **P1** | **`visible_position` 存在整数下溢潜在风险**：[`session.rs#L312`](../crates/plinth-richtext/src/session.rs#L312) 写为 `let above = rope.byte_to_line(separator.start) - 1;`，未做 `checked_sub(1)` / `saturating_sub(1)` 防护；若分隔区间起点位于第 0 行将直接 panic。 | 文档首部或异常分隔区间的左移导航 | **A（必改）** |
| **D6** | **P1** | **随机 Fuzz 引擎覆盖深度与动作维度不足**：[`invariant_11_deterministic_random_edit_fuzz`](../crates/plinth-app/src/app/snapshot/preview/invariants.rs#L1009-L1128) 仅覆盖 60 步和 11 个基础动作，**未包含** `Delete`、`Tab`/`⇧Tab`、`⇧Enter`、选区扩选替换、**`Undo`/`Redo` 交错**、IME 组字态、表格/代码围栏/YAML/CRLF/Emoji，也未在每步校验增量解析等价性与连续 Undo 还原初始全文。 | 复合操作与长期隐性状态机 Bug | **A（优先升级）** |
| **D7** | **P2** | **输入规则覆盖率低（仅 3 条）**：[`input_rules.rs`](../crates/plinth-richtext/src/input_rules.rs) 的两段式单步 Undo 架构已验证可用，但尚未承接常用块前缀或更多行内输入规则。 | 即时所见即所得敲击顺滑度 | **B（拍板后扩展）** |
| **D8** | **P2** | **表格与非对称结构边界测试薄弱**：[`cells.rs`](../crates/plinth-preview/src/markdown/cells.rs) 与 `commands.rs` 在无首尾 `|`、转义 `\|`、残缺列数、CRLF 表格下的行为缺少系统化矩阵测试。 | 表格日常连续录入 | **A（补测修复）** |

---

## 4. 分阶段落地执行路线（R1 → R4）

按「**先用纯测试把问题全照出来，再盲改标准答案，最后收口状态与主观手感**」的顺序推进，避免盲目重构导致功能回退：

### 阶段 R1：无 GUI 矩阵测试先行（纯加测试、零改行为）
- **目标**：在 `crates/plinth-richtext` 新增矩阵测试模块，将内核单测从 **22 个拉齐至 150+ 个**，覆盖 M-1 至 M-6 中所有 A 类契约以及 B 类现状锁定。
- **原则**：此阶段**不修改任何产品逻辑**，先把所有潜在失败项和现状边界以红灯/基线形式精确照出来；同步请产品侧拍板 B-01 ~ B-10。
- **验收标准**：`cargo test -p plinth-richtext` 毫秒级跑完，清晰输出通过项与红灯缺陷列表。

### 阶段 R2：升级 `invariants.rs` 随机 Fuzz 引擎（60 步 → 多场景 2,000+ 步）
- **目标**：升级 [`invariants.rs`](../crates/plinth-app/src/app/snapshot/preview/invariants.rs) 的随机 fuzz，加入多套真实种子文档（长中文混排、深层嵌套列表+引用、表格+围栏+公式、CRLF 文档、Emoji 文档），动作集补全 `Delete`、`Tab`/`⇧Tab`、`⇧Enter`、Shift 扩选后输入/删除、**`Undo`/`Redo` 交错**、IME preedit 与异步解析延迟抖动。
- **新增 5 条强不变量断言**：
  1. 永不 panic，光标与选区永远落在合法 UTF-8 字符边界；
  2. 每步编辑后 `hit_test` ↔ `caret_point` 几何往返有效且无 `NaN`/负滚动；
  3. 触发 [`reparse_local`](../crates/plinth-preview/src/markdown/incremental.rs) 时，结果与全文 `parse` 逐字段完全一致；
  4. 任意长随机编辑序列（不含仅移光标外或按完整事务计数）连续 `Undo` 至栈空必须 **100% 还原初始原文**；
  5. 焦点切换与异步追平时不产生异常滚动跳变或幽灵空段。

### 阶段 R3：集中清零 A 类确定性缺陷
- **目标**：一次性修复 R1 矩阵红灯、R2 Fuzz 捕获用例，以及清单中的 **D1（字符/字节混用）**、**D5（`visible_position` 下溢）**、**D8（表格 CRLF/转义边界）**。
- **验收标准**：全量 `plinth-richtext`、`plinth-preview`、`plinth-app` 快照与不变量测试全部绿灯通过，现有体验零退化。

### 阶段 R4：`LiveState` 状态减法与 B 类手感规则补齐
- **目标**：
  1. 对 [`LiveState`](../crates/plinth-richtext/src/session.rs#L27) 做状态机收口（合并/约束互斥瞬态字段，减少跨路径遗漏清理，逐步把 [`plinth-app/src/app/preview/markdown/`](../crates/plinth-app/src/app/preview/markdown/live.rs) 中的纯规则判断下沉回 `plinth-richtext`）；
  2. 按已拍板的 B 类结论，把需要补齐的快捷输入规则接入 [`input_rules.rs`](../crates/plinth-richtext/src/input_rules.rs) 两段式事务模型。
- **补充说明（标杆结果态对照采样）**：仅对 B-01 ~ B-10 等 ~10–15 个存在主观分歧的场景，可通过录制操作后的「最终 `.md` 文本状态」与理想所见即所得行为做结果态对照；中间态渲染节奏与视觉细节仍以手工体感评审为准，不做低性价比的全量 UI 自动化模仿。

---

## 5. R1 + R2 首轮巡检实测报告（零改产品代码）

本轮严格遵循「先照 Bug、不改产品逻辑」原则，已完成无 GUI 矩阵测试（R1）与升级版多场景随机 Fuzz（R2）的首次全量执行。

### 5.1 执行统计与实测结果

| 阶段 | 测试套件 / 入口 | 用例与步数规模 | 实测结果 | 耗时 |
| :--- | :--- | :--- | :--- | :---: |
| **R1** | `cargo test -p plinth-richtext`（含 [`coverage_matrix.rs`](../crates/plinth-richtext/tests/coverage_matrix.rs)） | **196 个 `#[test]`**（原 22 + 新增 174） | **196 passed, 0 failed** | 0.01s |
| **R2** | `cargo test -p plinth-app --lib snapshot::preview::invariants`（含 `invariant_16_extended_multiscenario_fuzz`） | 原 15 条不变量 + **5 场景 × 400 步扩展 Fuzz**（实际停在第 1,066 步捕获违背） | **原 15 条全过；`invariant_16` 捕获 4 处真实缺陷**（已标记 `#[ignore = "R3 defect: ..."]` 保持 CI 绿灯） | 4.77s（`invariant_16` 单跑） |

> 附注：R1 中对文档第 3 节的假设点进行了实测验证：
> - **D5（`visible_position` 首行分隔符下溢）**：在 `"\n\n第一段\n"` 实测未触发 panic（因为首部空行未形成 `collapsed_separator`），但代码 [`session.rs#L312`](../crates/plinth-richtext/src/session.rs#L312) 的裸 `- 1` 仍建议在 R3 加 `checked_sub(1)` 防御性加固；
> - **`nested-lists-quotes` 场景**：在 R2 的 400 步强混合编辑下（含 3 层嵌套列表、嵌套引用、Shift 扩选、IME preedit）**全程 0 违背通过**；
> - **`undo-roundtrip-stress` 第 200 步全量 Undo 排空**：200 步连续混合编辑（含 Shift+Enter、Tab、Emoji、IME 提交、扩选删除）后连续 Undo 至栈空，**100% 无损还原初始全文**。

### 5.2 R2 Fuzz 新捕获的真实产品缺陷（R3 优先修复清单）

1. **[Fuzz-1 / P0] `reparse_local` 局部增量解析与全文 `parse` 出现块数/结构分歧（2 处命中）**
   - **命中场景 1**：`mixed-prose-cn-emoji` 第 211 步（动作 `6`：`Shift+Enter` 硬换行），出现 `inc_blocks = 12` vs `full_blocks = 11`，增量解析已标记 `is_checked(rev) == true` 但结果与 `markdown::parse` 不一致。
   - **命中场景 2**：`undo-roundtrip-stress` 第 259 步（动作 `17`：`Shift` 扩选后替换/退格），文档中含连续 `*` / `**` / 空行交互边界，块数同为 `5` 但 `parsed != full`。
   - **定位方向**：重点核查 [`incremental.rs`](../crates/plinth-preview/src/markdown/incremental.rs) 在多连续空行、未闭合 `*`/`**` 跨越硬换行以及块间 `blank_rows` / `ranges` 拼接时为何没有安全回退或产生了轻微偏移。

2. **[Fuzz-2 / P0] `caret_point` 在连续编辑与导航后返回 `None`（2 处命中，光标几何丢失）**
   - **命中场景 1**：`tables-fences-math-yaml` 第 49 步（动作 `13`：`ArrowUp` 竖直移动），`src = 32` 刚好落在表格或块边界（`---\ntitle: 结构体文档\n---\n\n| 列一 ...` 第 32 字节附近），`live_caret_source()` 有值但 `laid.caret_point(32)` 返回 `None`。
   - **命中场景 2**：`crlf-doc` 第 143 步（动作 `12`：`ArrowRight` 向右移动），`src = 194`（靠近 CRLF 列表/引用混合区 `*  \r\n列表二\r\n\r\n>中`），`laid.caret_point(194)` 返回 `None`。
   - **定位方向**：重点核查 [`visible_position`](../crates/plinth-richtext/src/session.rs#L297) 与 [`vertical_move_target`](../crates/plinth-richtext/src/session.rs#L360) 在「`---\n...\n---` 属性面板边界、空表头/折叠分隔行、以及 CRLF 换行字节 `\r`/`\n`」处是否把光标放进了不可映射位置。

### 5.3 R3 就绪判断

- 脱敏检查：文中及新增测试文件中已彻底清除竞品名称，仅保留中性目标体验描述（正则检索 **0 匹配**）。
- 接下来进入 **R3** 时，已具备**确定性随机种子复现入口**（`invariant_16` 的 5 个固定 seed），可零成本边修边验，彻底消灭上述 4 处增量解析不一致与光标定位丢失缺陷，同时顺手落地 **D1（字符/字节统一）** 与 **D5（下溢防御）**。

### 5.4 R3 修复结果与全量验收

在未改动任何 B 类主观手感约定的前提下，已完成 R1+R2 暴露的全部 A 类确定性缺陷及 D1/D5 加固，并取消 `invariant_16_extended_multiscenario_fuzz` 的忽略标记跑通全部 2,000 步。

#### 修复根因清单

1. **Fuzz-1 根因修复（[`incremental.rs`](../crates/plinth-preview/src/markdown/incremental.rs) & [`source_map.rs`](../crates/plinth-preview/src/markdown/source_map.rs)）**：
   - **CommonMark 宽松列表跨空行合并**：非 `[TOC]` 文档下遇到相邻列表块时，`plan_local` 不再停在单组空行边界；当局部尾块为列表且后继块也是列表或带前导缩进时安全回退全文解析，避免把跨空行宽松列表误拆为两块；
   - **后继前导缩进/跨界检查**：校验 `local_last_end <= next_start` 且 `next_start` 后无局部/全文偏移漂移，并新增 2 个独立回归单测锁定；
   - **`BlankRows` 空区间语义等价**：在 [`BlankRows::eq`](../crates/plinth-preview/src/markdown/source_map.rs#L22) 中将 `is_empty()` 范围（如 `0..0` 与 `s..s`）统一判为等价，消除无空行块槽位在拼接后出现的假差异。
2. **Fuzz-2 根因修复（[`query.rs`](../crates/plinth-richtext/src/layout/query.rs)）**：
   - **`caret_point` 前导边界回退**：当光标落在块起点（例如表格首行开头的 `|`，其字节偏移早于首个文本 `Span` 的起点）时，[`point_in_items`](../crates/plinth-richtext/src/layout/query.rs#L193) 在全块扫描路径回退到块内最早 `Span` 起点（`k = 0`），不再返回 `None`；
   - **`hit_content` 锚点优先级**：在 `span.source_of(text, at)` 为 `None` 时优先使用 `span.source` 而非硬编码 `0`。
3. **D1 字节/字符坐标统一（[`commands.rs`](../crates/plinth-richtext/src/commands.rs#L628)）**：
   - `plan_list_shift` 中显式把 `enter::shift` 返回的 UTF-8 字节范围与缩进长度转为字符数后再与 `rope.line_to_char(line)` 运算，消除多字节字符潜在越界隐患。
4. **D5 整数下溢防御（[`session.rs`](../crates/plinth-richtext/src/session.rs#L311)）**：
   - `visible_position` 中对 `rope.byte_to_line(separator.start)` 改为 `checked_sub(1)`，避免第 0 行分隔符场景下溢。

#### 全量回归实测输出（R3 完成后）

| 测试套件 | 命令 | 实测结果 | 备注 |
| :--- | :--- | :--- | :--- |
| **`plinth-richtext`** | `cargo test -p plinth-richtext` | **196 passed, 0 failed**（0.01s） | 含 174 个 R1 矩阵测试 + 22 个内核单测 |
| **`plinth-preview`** | `cargo test -p plinth-preview` | **215 + 196 passed, 1 pre-existing ignored** | 含 `incremental.rs` 新增 2 个宽松列表/缩进回归测试 |
| **`plinth-app` 不变量套件** | `cargo test -p plinth-app --lib snapshot::preview::invariants` | **16 passed, 0 failed** | 包含 `invariant_16` 全部 **5 场景 × 400 步 = 2,000 步** Fuzz 零违背通过 |
| **`plinth-app` 全量预览快照** | `cargo test -p plinth-app --lib snapshot::preview` | **219 passed, 23 pre-existing ignored, 0 failed**（16.83s） | 原有快照与交互体验零退化 |
| **竞品名脱敏检查** | 正则扫描文档与测试 | **0 匹配** | 无任何竞品名称残留 |

### 5.5 R4 状态减法与回归验收

在保持全部原有交互习惯不变的前提下，已完成 [`LiveState`](../crates/plinth-richtext/src/session.rs) 的状态机收口与纯滚动跟随逻辑下沉：

1. **`LiveState` 8 散列字段 → 3 组显式状态单元（[`session.rs`](../crates/plinth-richtext/src/session.rs)）**：
   - 将原本松散耦合的 8 个 `Option` 字段重组为 `editing` + `followed`/`layout_caret`（`DocCursor`）、`nav`（`NavMemory`，统一管理 `goal`、`upstream_line_end` 与 `pending_click_anchor`）以及互斥枚举 `transient`（`EditTransient::EmptyParagraph | TableEdit | None`）；
   - 严密收口 `reset_doc`、`leave_mode`、`record_click`、`finish_vertical_move`、`finish_line_end_move` 与 `begin_editing` 的清理契约，从类型层消灭空段收回与表格编辑共存及跨文档瞬态残留隐患。
2. **滚动跟随逻辑下沉（[`follow_caret_scroll`](../crates/plinth-richtext/src/session.rs) & [`live_caret.rs`](../crates/plinth-app/src/app/preview/markdown/live_caret.rs)）**：
   - 将打字机居中平滑滚动与常规视口边距跳滚判定从宿主 `App::follow_live_caret` 抽离为无 UI 纯函数 `follow_caret_scroll` + `ScrollFollow` 指令，宿主仅做动作派发。
3. **新增 R4 状态机与滚动跟随单测，全量绿灯**：
   - `cargo test -p plinth-richtext`：**199 passed, 0 failed**（`0.01s`，新增 3 组状态收口/互斥清理/滚动跟随单测）；
   - `cargo test -p plinth-preview`：**215 + 196 passed, 1 pre-existing ignored, 0 failed**；
   - `cargo test -p plinth-app --lib snapshot::preview`：**219 passed, 23 pre-existing ignored, 0 failed**（含全部 16 条不变量与 2,000 步多场景 Fuzz）。

### 5.6 B-01 ~ B-10 落地与验证结果

在保持既有核心习惯无回归的前提下，已将 B-01 ~ B-10 全部实现并写入自动化回归测试：

1. **B-03 表格快捷跳出（[`commands.rs`](../crates/plinth-richtext/src/commands.rs) & [`live.rs`](../crates/plinth-app/src/app/preview/markdown/live.rs)）**：
   - 在保留 `⌘Enter` 表格新增行语义的基础上，新增 `LiveKeyAction::LeaveTable` 与 `plan_leave_table`，由 `⌘⇧Enter` 从当前表格末行下方直接插入空段跳出表格（支持 LF / CRLF）。
2. **B-05 / B-06 输入规则扩展与两段式撤销（[`input_rules.rs`](../crates/plinth-richtext/src/input_rules.rs) & [`live.rs`](../crates/plinth-app/src/app/preview/markdown/live.rs)）**：
   - 扩展 `plan_space_input_rule` 支持中文全角块前缀（`＃`..`＃＃＃＃＃＃`、`＞`..`＞＞＞`、`<数字>、` / `<数字>．`）；
   - 新增 `plan_rule_enter_rule` 并接入 `live_enter`，对独立分隔线行（`---` / `***` / `___`，排除 Setext 标题、YAML Frontmatter 与围栏内误触发及 IME 组字期）末尾回车提供两段式可撤销空段分隔；
   - 提供显式开关控制的 `plan_inline_pair_rule` 与 `plan_inline_pair_skip`，为可选行内成对定界符自动闭合与向右跳过提供纯函数规则与 2 步 Undo 支持。
3. **B-09 空有序列表项退格顺延重编号（[`enter.rs`](../crates/plinth-preview/src/markdown/enter.rs) & [`commands.rs`](../crates/plinth-richtext/src/commands.rs)）**：
   - 在 `enter.rs` 新增 `renumber_after_removal`，并在 `plan_backspace` 中对非任务空有序列表项退格剥离标记时，生成原子替换事务同步重编后续同层有序列表编号（保留非空项及任务项的原有退格边界）。
4. **B-01 / B-02 / B-04 / B-07 / B-08 / B-10 现状锁定与全量回归实测**：
   - 在 [`coverage_matrix.rs`](../crates/plinth-richtext/tests/coverage_matrix.rs) 新增 `b01` ~ `b10` 契约用例，并在 [`snapshot/preview/live.rs`](../crates/plinth-app/src/app/snapshot/preview/live.rs) 新增端到端工作流测试 `b_class_live_workflows_cover_table_escape_input_rules_and_renumber_backspace`；
   - `cargo test -p plinth-preview`：**196 passed, 1 ignored, 0 failed**（2 suites, 2.28s）；
   - `cargo test -p plinth-richtext`：**209 passed, 0 failed**（3 suites, 0.01s）；
   - `cargo test -p plinth-app --lib snapshot::preview`：**220 passed, 23 pre-existing ignored, 904 filtered out, 0 failed**（18.50s）。
