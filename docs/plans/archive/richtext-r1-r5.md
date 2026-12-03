# 富文本编辑覆盖体系 R1 → R5 实施归档

> 类型：实施归档（已完结，冻结）
>
> 现行行为契约见 [`docs/specs/richtext-matrix.md`](../../specs/richtext-matrix.md)；后续演进计划（R6 → R8）见 [`docs/plans/richtext-r6-r8.md`](../richtext-r6-r8.md)。

本文档归档保留富文本编辑器从 R1 摸底建测到 R5 列表/表格状态机初步收敛的完整实施过程、实测基线与历史验收记录。

---

## 1. 初始摸底基线（R1 启动前）

| 层级 / 模块 | 代码路径 | 初始代码规模 | 初始测试覆盖 | 核心观察 |
| :--- | :--- | :--- | :--- | :--- |
| **富文本内核** | [`crates/plinth-richtext/src/`](../../../crates/plinth-richtext/src/lib.rs) | ~5,800+ 行 | 仅 **22 个 `#[test]`**（`layout.rs` **0** 个单测） | 内核单测严重稀疏；过度依赖顶层集成测试兜底。 |
| **增量解析与行内显隐** | [`crates/plinth-preview/src/markdown/`](../../../crates/plinth-preview/src/markdown/reveal.rs) | `reveal.rs` 607 行、`incremental.rs` 525 行、`enter.rs` 577 行、`cells.rs` 390 行 | 中等，缺随机每步对齐校验 | `reparse_local` 遇围栏/公式/脚注/HTML/链接定义/`[TOC]`/YAML 即 `return None` 回退全文解析。 |
| **应用层实时预览胶水** | [`crates/plinth-app/src/app/preview/markdown/`](../../../crates/plinth-app/src/app/preview/markdown/live.rs) | **5,647 行** | 与内核状态耦合紧密 | 宿主层逻辑偏重，`LiveState` 瞬态字段分散在多条交互路径中。 |
| **端到端快照与不变量** | [`crates/plinth-app/src/app/snapshot/preview/`](../../../crates/plinth-app/src/app/snapshot/preview/invariants.rs) | ~110+ 个快照测试 | `invariant_11` 仅跑 **60 步 / 11 个基础动作** | 缺少 `Delete`、`Tab`/`⇧Tab`、`⇧Enter`、选区替换、`Undo`/`Redo` 交错等覆盖。 |

### 1.1 启动阶段识别的 8 项结构性缺陷（D1 ~ D8）

- **D1 [P0]**：字符偏移 vs UTF-8 字节偏移双轨制混用风险（`commands.rs` `plan_list_shift` / `EnterPlan`）。
- **D2 [P0]**：异步全文解析 + 块级增量 `reparse_local` + `reveal_blocks` 三层并行过渡窗口。
- **D3 [P0]**：`plinth-richtext` 核心无 GUI 单测严重不足（22 个）。
- **D4 [P1]**：`LiveState` 8 个瞬态字段碎片化 + 宿主胶水清理分散。
- **D5 [P1]**：`visible_position` 第 0 行 `- 1` 整数下溢风险。
- **D6 [P1]**：随机 Fuzz 引擎仅 60 步、缺多场景和 Undo/Redo 交错验证。
- **D7 [P2]**：`input_rules.rs` 仅覆盖 3 条输入规则。
- **D8 [P2]**：表格与非对称结构边界测试薄弱。

---

## 2. R1 + R2：无 GUI 矩阵先行 + 2,000 步随机 Fuzz

- **R1**：在 `crates/plinth-richtext` 新增 [`coverage_matrix.rs`](../../../crates/plinth-richtext/tests/coverage_matrix.rs)，内核单测从 22 个扩充至 **196 passed, 0 failed**（`0.01s`）。
- **R2**：在 [`invariants.rs`](../../../crates/plinth-app/src/app/snapshot/preview/invariants.rs) 新增 5 场景 × 400 步 `invariant_16_extended_multiscenario_fuzz`，零改动产品代码的情况下精准捕获 **4 处 P0 真实缺陷**：
  1. **Fuzz-1（2 处）**：`reparse_local` 与全文 `parse` 在跨空行宽松列表、未闭合 `*`/`**` 跨硬换行场景下不一致；
  2. **Fuzz-2（2 处）**：`caret_point` 在表格/YAML 属性/CRLF 混排边界返回 `None` 导致光标几何丢失。

---

## 3. R3：A 类确定性缺陷集中清零

1. **Fuzz-1 修复（[`incremental.rs`](../../../crates/plinth-preview/src/markdown/incremental.rs) & [`source_map.rs`](../../../crates/plinth-preview/src/markdown/source_map.rs)）**：相邻列表安全回退全文解析、后继偏移校验、`BlankRows::eq` 空范围等价。
2. **Fuzz-2 修复（[`query.rs`](../../../crates/plinth-richtext/src/layout/query.rs)）**：`caret_point` 在块首前导边界回退到块内最早 `Span` 起点；`hit_content` 锚点优先取 `span.source`。
3. **D1 坐标统一 & D5 下溢防御**：`plan_list_shift` 显式转为字符数运算；`visible_position` 改用 `checked_sub(1)`。
4. **R3 验收结果**：`plinth-richtext` 196 passed，`plinth-app` 不变量套件 16 passed（含 `invariant_16` 全部 2,000 步 Fuzz 零违背），全量预览快照 219 passed。

---

## 4. R4：`LiveState` 状态收口 & B-01 ~ B-10 契约锁定

1. **`LiveState` 收口（[`session.rs`](../../../crates/plinth-richtext/src/session.rs)）**：将 8 个松散 `Option` 字段重组为 `DocCursor` + `NavMemory` + 互斥枚举 `EditTransient`，并将滚动跟随判定抽离为无 UI 纯函数 `follow_caret_scroll`。
2. **B-01 ~ B-10 落地**：
   - 新增 `⌘⇧Enter`（`LeaveTable`）跳出表格段落；
   - 扩展中文全角块前缀输入规则、`---`/`***`/`___` 回车分隔线规则与可选行内成对闭合 `plan_inline_pair_rule`；
   - 实现 `renumber_after_removal` 空有序列表项退格顺延重编号，并全部写入 `coverage_matrix.rs` 与端到端快照用例。
3. **R4 + B 类验收结果**：`plinth-richtext` **209 passed**、`plinth-preview` **196 passed**、`snapshot::preview` **220 passed**。

---

## 5. R5：表格与列表编辑状态机收敛 & M-7.1 ~ M-7.3 回归

针对手工自测暴露的列表多级回车/退格畸变与表格边界问题，参照 [`docs/architecture/richtext-editor.md`](../../architecture/richtext-editor.md) 第 5 节实施完成 R5：

1. **表格状态机（[`cells.rs`](../../../crates/plinth-preview/src/markdown/cells.rs)、[`commands.rs`](../../../crates/plinth-richtext/src/commands.rs)、[`input_rules.rs`](../../../crates/plinth-richtext/src/input_rules.rs)、[`live.rs`](../../../crates/plinth-app/src/app/preview/markdown/live.rs)）**：
   - 重构 `cells()` 感知 CommonMark 行内代码反引号（忽略 `` `a | b` `` 内竖线）并修复 `append()` 在 CRLF 下的换行插入偏移；
   - 新增 `TableStepPlan::into_transaction` 取代宿主 `Command::Insert` 字节差值拼装；
   - 新增 `plan_table_backspace` / `plan_table_delete` 保护竖线、规范单空格与分隔行不被删穿；
   - 新增 `Shift+Enter` 插入 `<br>`（`plan_table_line_break`）与 `| 列1 | 列2 |` + `Enter` 两段式快捷建表（`plan_table_header_enter_rule`）。
2. **列表状态机与 Setext 抗抖动（[`enter.rs`](../../../crates/plinth-preview/src/markdown/enter.rs)、[`markdown.rs`](../../../crates/plinth-preview/src/markdown.rs)）**：
   - 新增 `indent_columns` / `margin_columns`（4 列 Tab Stop 等价）与围栏感知回溯 `active_above_items`，修复制表符缩进、嵌套围栏误判与有序列重编号；
   - 推广 `split_transient_setext_heading` 屏蔽实时编辑态 `-` / `--` / `=` / `==` 与列表内 `---` / `===` 导致的 Setext H1/H2 畸变。
3. **M-7.1 ~ M-7.3 测试与全量验收结果**：
   - `cargo clippy -p plinth-preview -p plinth-typeset -p plinth-richtext -p plinth-app --all-targets -- -D warnings`：0 警告通过；
   - `cargo test -p plinth-preview -p plinth-typeset -p plinth-richtext -p plinth-app`：全量绿灯（`plinth-app` 1,044 passed、`plinth-preview` 208 passed、`plinth-richtext` 26 + 187 passed、`plinth-typeset` 22 passed）。
