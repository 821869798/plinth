# 富文本编辑器架构收敛实施计划（R6 → R8）

> 类型：实施计划（进行中）
>
> 上位蓝图：[`docs/architecture/richtext-editor.md`](../architecture/richtext-editor.md)｜行为契约与回归矩阵：[`docs/specs/richtext-matrix.md`](../specs/richtext-matrix.md)｜前期已完成归档（R1 ~ R5）：[`docs/plans/archive/richtext-r1-r5.md`](./archive/richtext-r1-r5.md)

本文档基于 [`docs/architecture/richtext-editor.md`](../architecture/richtext-editor.md) 第 5 节指定的 **8 组开源参考项目**，记录当前 `plinth-richtext`、`plinth-preview` 与 `plinth-app` 实时预览层的架构体检差距、`pulldown-cmark` 系统性隐患分析，以及正在推进的 **R6 → R8** 演进路线。

> 阶段结束约定：当 R6 ~ R8 全部完成后，需将新确立的契约状态同步回 [`docs/specs/richtext-matrix.md`](../specs/richtext-matrix.md)，并将本文档移入 `docs/plans/archive/`。

---

## 1. 对照蓝图 8 组参考项目的架构体检

| 参考项目 | 蓝图关注领域 | 当前 Plinth 现状（基于实际源码） | 主要差距 | 收敛落点 |
| :--- | :--- | :--- | :--- | :--- |
| **CodeMirror 6** (`state` / `view`) | 状态模型、事务、位置映射与装饰层 | `plinth-core` 已有 `Transaction` 与撤销栈；[`decorations.rs`](../../crates/plinth-richtext/src/decorations.rs) 提供基础高亮装饰；[`mapping.rs`](../../crates/plinth-richtext/src/mapping.rs) 承担映射 | `EnterPlan`（[`commands.rs`](../../crates/plinth-richtext/src/commands.rs)）仍混存字节/字符偏移；[`live.rs`](../../crates/plinth-app/src/app/preview/markdown/live.rs) 在部分路径仍有宿主拼装事务（R5 已先收敛表格步进） | [`plinth-richtext/src/commands.rs`](../../crates/plinth-richtext/src/commands.rs)、[`decorations.rs`](../../crates/plinth-richtext/src/decorations.rs)、[`mapping.rs`](../../crates/plinth-richtext/src/mapping.rs) |
| **Lezer Markdown** | 增量 Markdown 解析 | [`markdown.rs`](../../crates/plinth-preview/src/markdown.rs) 基于 `pulldown-cmark` 静态解析；[`incremental.rs`](../../crates/plinth-preview/src/markdown/incremental.rs) 遇围栏/公式/脚注/HTML/链接定义/`[TOC]`/列表即回退全文 | 无容错增量 CST；「旧 AST + `reparse_local` + `reveal_blocks` 临时块」三层解析态并行带来竞态窗口 | [`plinth-preview/src/markdown/incremental.rs`](../../crates/plinth-preview/src/markdown/incremental.rs)、[`source_map.rs`](../../crates/plinth-preview/src/markdown/source_map.rs) 及轻量结构索引层 |
| **Zettlr / MarkText** | 以 Markdown 为数据源的实时预览写作体验 | [`reveal.rs`](../../crates/plinth-preview/src/markdown/reveal.rs) 实现行内标记显隐；R5 已收敛 [`enter.rs`](../../crates/plinth-preview/src/markdown/enter.rs) 与 [`cells.rs`](../../crates/plinth-preview/src/markdown/cells.rs) 核心列表/表格状态机 | 仍缺少针对未闭合围栏/块公式等编辑中间态的容错隔离层 | [`plinth-preview/src/markdown/reveal.rs`](../../crates/plinth-preview/src/markdown/reveal.rs)、[`markdown.rs`](../../crates/plinth-preview/src/markdown.rs) |
| **ProseMirror / Milkdown** | 输入规则与编辑命令组织 | [`input_rules.rs`](../../crates/plinth-richtext/src/input_rules.rs) 已建立两段式单步 Undo 规则引擎（含 R5 快捷建表） | 按键与命令派发仍散落在 [`live.rs`](../../crates/plinth-app/src/app/preview/markdown/live.rs) 的多层条件分支中，缺少可组合的声明式命令链与统一输入规则注册表 | [`plinth-richtext/src/commands.rs`](../../crates/plinth-richtext/src/commands.rs)、[`input_rules.rs`](../../crates/plinth-richtext/src/input_rules.rs)、[`live.rs`](../../crates/plinth-app/src/app/preview/markdown/live.rs) |
| **SuperEditor** | 脱离浏览器的文档模型、布局与命令分层 | `plinth-richtext` 内核约 6,800+ 行，无 GUI 单测已可秒级跑通 | 宿主胶水 [`plinth-app/src/app/preview/markdown/`](../../crates/plinth-app/src/app/preview/markdown/live.rs) 仍达 5,600+ 行，部分围栏补全、选区修补等事务拼装仍滞留宿主层 | [`plinth-app/src/app/preview/markdown/live.rs`](../../crates/plinth-app/src/app/preview/markdown/live.rs) 下沉至 `plinth-richtext` |
| **Parley / cosmic-text** | 富文本排版、字形成形与光标几何 | [`layout.rs`](../../crates/plinth-richtext/src/layout.rs) 与 [`layout/query.rs`](../../crates/plinth-richtext/src/layout/query.rs) 已完成基础排版与 `caret_point` ↔ `hit_test` 闭环 | 4 字节 Emoji / ZWJ 合字（如 `👨‍👩‍👧‍👦`，见 M-6.1 / M-7.5）的光标移动与删除边界尚未统一按 grapheme cluster 收口 | [`plinth-richtext/src/layout/`](../../crates/plinth-richtext/src/layout.rs)、[`commands.rs`](../../crates/plinth-richtext/src/commands.rs) |
| **Zed Editor** | 文本之上的显示映射与虚拟区块 | `mapping.rs`、`layout/query.rs` 与 `session.rs` 共同承担源码 ↔ 显示坐标映射 | 缺少显式分层的 `DisplayMap` 抽象，折叠空行、隐藏标记、软折行与 CRLF 交界易出现单点漏判 | [`plinth-richtext/src/mapping.rs`](../../crates/plinth-richtext/src/mapping.rs)、[`layout/`](../../crates/plinth-richtext/src/layout.rs)、[`session.rs`](../../crates/plinth-richtext/src/session.rs) |
| **Typst** | 增量排版与数学排版 | [`markdown.rs`](../../crates/plinth-preview/src/markdown.rs) 顶层块带内容哈希可复用未变更排版结果 | 增量解析回退偏频繁，且数学公式与 Mermaid 块的重排缓存粒度仍偏粗 | [`plinth-preview/src/markdown/incremental.rs`](../../crates/plinth-preview/src/markdown/incremental.rs)、[`math.rs`](../../crates/plinth-preview/src/markdown/math.rs)、`plinth-typeset` |

---

## 2. `pulldown-cmark` 静态解析带来的 4 类系统性隐患

1. **P1 · 编辑中间态语法畸变**：`pulldown-cmark` 面向「静态完整文档」而非「实时输入过程中的半成品文本」。实时键入时常见的中间态会触发块类型剧烈跳变：
   - （**R5 已收敛 Setext 跳变**）列表下输入空子项 `- ` 或独立行临时键入 `-` / `=` 导致瞬间变成 Setext H2 / H1；
   - （**R6 待治**）刚敲出开围栏 ```` ``` ````、块公式 `$$` 或未闭合 `**` 时，后文整片区域被临时吞入代码块或强调流；
   - 列表项之间的临时空行触发松散/紧凑列表整块重排，或者 4 空格缩进意外命中「缩进代码块」。
2. **P2 · 双解析器语义漂移（手写行扫描 vs `pulldown-cmark`）**：[`enter.rs`](../../crates/plinth-preview/src/markdown/enter.rs)、[`cells.rs`](../../crates/plinth-preview/src/markdown/cells.rs) 与 [`input_rules.rs`](../../crates/plinth-richtext/src/input_rules.rs) 采用各自独立的字节扫描器（R5 已统一表格行内代码管线切分、列表 Tab Stop 与内嵌围栏感知；跨模块仍缺共享轻量结构索引）。
3. **P3 · `reparse_local` 高频回退与三层解析态竞态**：[`incremental::has_global_or_fence_syntax()`](../../crates/plinth-preview/src/markdown/incremental.rs#L14-L29) 与 [`plan_local()`](../../crates/plinth-preview/src/markdown/incremental.rs#L136-L173) 遇到围栏、公式、脚注、HTML、链接定义、`[TOC]` 或相邻列表即保守回退全文异步解析，延长了「旧 AST + 局部块解析 + `reveal_blocks()` 临时重构」三层并行窗口。
4. **P4 · 缺乏 CST 定界符位置导致重复解析**：`pulldown-cmark` 不保留每行引用 `>`、列表记号、表格竖线、Callout `[!TIP]` 等精确语法字节区间；[`reveal::elements()`](../../crates/plinth-preview/src/markdown/reveal.rs#L63-L101) 被迫对当前段落再次实例化 `pulldown_cmark::Parser`。

---

## 3. R6 → R8 分阶段实施方案

| 阶段 | 优先级 | 状态 | 目标与范围 | 主要收益与涉及模块 | 验收标准 |
| :--- | :---: | :---: | :--- | :--- | :--- |
| **R6** | **P0/P1** | **待启动** | **`pulldown-cmark` 实时编辑容错隔离层 + 共享轻量结构索引** | 进一步隔离未闭合围栏/块公式（```` ``` ```` / `$$`）的实时编辑吞噬窗口；用轻量前缀/边界索引统一 `reveal.rs` 与 `enter.rs`/`cells.rs` 认知并降低 `reparse_local` 列表/围栏回退；补齐 M-7.3 围栏/公式中间态与 M-7.4 跨块选区粘贴覆盖 | `reparse_local` 在常规列表/表格编辑场景显著减少回退；`reveal.rs` 不再出现重复解析与语义分叉；M-7.3 / M-7.4 全绿 |
| **R7** | **P1** | **规划中** | **命令链与事务模型统一 + `plinth-app` 实时预览胶水瘦身** | 把 [`commands.rs`](../../crates/plinth-richtext/src/commands.rs) 的 `EnterPlan` 等计划结构进一步收口为纯字符偏移 `Transaction` + `MapPos`；将 [`live.rs`](../../crates/plinth-app/src/app/preview/markdown/live.rs) 的多分支命令分发下沉到内核命令链 | 宿主层纯编辑规则清零，所有实时按键入口统一走单一 `Transaction` 提交路径 |
| **R8** | **P2** | **规划中** | **`DisplayMap` 显式分层 + Grapheme/Emoji 收口 + 增量排版缓存** | 显式收口折叠行/隐藏标记/软折行的 `DisplayMap` 坐标层，补齐 M-6.1 / M-7.5 ZWJ 字素边界与 `plinth-typeset` 增量块排版缓存 | M-6.1 / M-7.5 全绿，长文档复杂混排连续输入帧时稳定 |

### 已拍板的核心设计约束（指导 R6 → R8）

1. **执行顺序**：R5 已完成，后续按 **R6 → R7 → R8** 依次收敛，每阶段先以红灯契约测试锚定目标，再合入内核重构。
2. **编辑器原则**：继续遵守 [`docs/architecture/richtext-editor.md`](../architecture/richtext-editor.md) 的「Markdown 单一数据源」与「编辑优先于解析」。
3. **表格与 Setext 既定契约**：R5 拍板并落地的 `Shift+Enter` 插入 `<br>` 与实时编辑态 Setext 抗抖动规则不得在 R6 ~ R8 重构中回退。
