# AI 内容标注与创作归属设计方案

> 状态：**M1 → M4 已全部实现；工作区规范见 [`docs/workspace-spec.md`](./workspace-spec.md)**。

## 1. 背景与约束

随着用户越来越频繁地在外部 AI Agent、Chat 对话窗口与本地 Markdown 编辑器之间协作写作，一个常见需求是：在不破坏纯文本文件便携性的前提下，区分文档中哪些段落是人工撰写的、哪些内容由 AI 生成或改写。

本方案受 [`PRODUCT.md`](../PRODUCT.md) 的核心原则约束：

1. **`.md` 文件零污染**：用户的 Markdown 源文件必须始终保持标准、干净、可读的纯文本。不得向 `.md` 正文或末尾注入私有元信息、HTML 注释或标注块。
2. **本地工作区可移植**：归属记录应跟随本地目录工作区保存，不依赖云端数据库，也不绑定专有格式。
3. **不绑定内置 AI 聊天**：Plinth 的定位是轻量本地 Markdown 创作空间，与外部 CLI/Agent 协同工作，而非把聊天客户端塞进编辑器。

---

## 2. 业界参考对比：为什么不采用 iA Writer 7 的方案

我们在选型调研阶段对比了 [iA Writer 7 的创作溯源方案](https://ia.net/topics/ia-writer-7)（Markdown Annotations），识别出三个关键限制与问题：

1. **系统剪贴板没有 OS 级“AI 来源”标记**
   - 操作系统剪贴板并不会为从外部网页或聊天应用复制的普通文本附带“来自 AI”的系统标志。
   - iA Writer 7 实际依赖两类途径：**手动显式标注**（快捷键/菜单/右键“Paste from… / 标记为 AI”），以及仅针对 ChatGPT / LM Studio Mac 客户端复制**完整对话**时的文本模式启发式识别（问题前带 `You`、回答前带 `ChatGPT`）。绝大多数散落复制的文本仍然需要用户主动确认。
2. **直接写入 `.md` 末尾会污染源文件**
   - iA Writer 7 将归属元数据作为一个名为 *Markdown Annotations* 的数据块追加到 `.md` 文件末尾。这违背了我们对 `.md` 纯净度与零污染的定位。
3. **外部编辑会导致偏移错乱**
   - iA Writer 7 自身也指出：一旦用户用外部编辑器（或外部 CLI Agent）直接修改带有归属信息的 `.md` 文件，原先记录的字符/行位置就会错位甚至失效。

---

## 3. 核心架构决策

基于上述对比，Plinth 确定采用如下架构（目录布局、Schema 与安全边界详见 [`docs/workspace-spec.md`](./workspace-spec.md)）：

### 3.1 存储位置：本地 `.plinth/` 工作区三层隔离
- **配置、伴生元数据、本机缓存三层分离**，保证 `.md` 本身 100% 干净，可无损交由 Git、Typora、Quiet MD、Pandoc 或任意工具读写：
  - `.plinth/.gitignore`：首次初始化工作区时一次性生成，仅忽略 `cache/`、临时/备份文件与 `.DS_Store`，不覆盖用户的自定义规则；
  - `.plinth/config.json`：声明式项目配置（支持 `format` 与 `attribution` 节）；
  - `.plinth/attribution/<doc-id>.json`：按文档相对路径分片的 sidecar（字段语义对齐开放规范 [Agent Trace](https://agent-trace.dev) v0.1.0，默认不写 `human` 区间）；
  - `.plinth/cache/baselines/<doc-id>.txt`：纯本机基线快照，随时可删。
- **本机写锁外置**：并发写锁放在本机用户状态目录 `locks/<workspace-id>.lock`，不放进 `.plinth/`，避免随云盘或 Git 同步造成跨设备死锁。

### 3.2 外部修改后的双保险重映射（`diff.rs` + TextQuote 锚点）
- **精确层**：复用 [`crates/plinth-core/src/diff.rs`](../crates/plinth-core/src/diff.rs)，结合 `.plinth/cache/baselines/` 中的最近基线文本与当前文本计算行级/区间级映射，将归属区间平滑重映射到最新字符偏移上。
- **降级层**：每条 AI 区间同时附带极短的 TextQuote 上下文锚点（`exact`/`prefix`/`suffix`），当跨设备同步或缓存被清理导致本机基线缺失时，仍可重新对齐而不至于轻易丢标。

### 3.3 显式开关与「手改即洗白」交互
- AI 标注必须是**可选能力**：通过全局与项目级 `attribution.enabled` / `attribution.showHighlights` 控制，默认关闭或随时可切换。
- 吸收 iA Writer 7 最核心的写作交互：**AI 文本以克制的淡灰样式呈现；用户在编辑区手动修改 AI 段落时，新输入文字即时转为人类归属（区间自动拆分或收敛）**，直观体现人类思考主权。

### 3.4 外部粘贴的默认行为与交互边界
- 系统剪贴板（尤其是网页端按钮复制调用 `navigator.clipboard.writeText()`）不存在通用 AI 来源标志；**不做后台剪贴板轮询，也不引入黑箱统计学 AI 文本检测器**。
- 采用「显式主路径 + 被动弱提示」策略：
  - **显式路径**：提供 `Paste as AI`、`Paste Edits From AI`（复用 `diff::inline_changes` 进行词级归属粘贴）以及正常粘贴后的「即时切换为 AI / 摘录」快捷动作；
  - **被动弱提示（可选）**：仅在粘贴瞬间读取剪贴板附带的来源线索（如 macOS `org.nspasteboard.source`、HTML `SourceURL` 或高置信度完整对话结构），以不打断心流的轻提示供用户确认。

### 3.5 配套轻量 CLI 与外部 Agent Hooks 接入
- 参考 Quiet MD CLI 与 `git-ai` / Agent Trace 的工程实践，为 Plinth 补充独立的无 GUI 轻量 CLI（`plinth-cli`）：
  - 提供工作区文档读写（`--expect-rev` 乐观锁 + 本机写锁、`--dry-run`、`--json`、分类退出码）以及 `attr` 归属子命令；
  - 支持 **4 级 Agent 身份识别优先级**（显式参数 > 原生 Hook `stdin` JSON > 环境变量嗅探 `CLAUDECODE` / `CODEX_*` / `CURSOR_*` / `PLINTH_*` > `external-cli` 兜底），并提供 Claude Code、Codex、Cursor 原生 Hook 接入模板，让外部 Agent 使用自身内置写工具时也能零摩擦同步 `.plinth/attribution/`。

---

## 4. 实施节奏

1. **Wave 1 / 2A / 2B（已完成）**：完成非核心 IDE 组件减法，保留 `plinth-core/src/diff.rs`、文件对比及内置终端面板。
2. **M1 — `.plinth/` 工作区基础设施（已完成）**：落地工作区规范文档、`plinth-config::workspace`（目录布局、`.plinth/.gitignore` 一次性生成、安全相对路径与分片、本机写锁）及 `attribution` 配置节。
3. **M2 — 轻量无 GUI CLI 骨架（已完成）**：实现独立 `plinth-cli` 与安全读写契约（`ls`/`outline`/`read`/`write`/`--expect-rev`/`--dry-run`/`--json`）及配套 [`skills/plinth/SKILL.md`](../skills/plinth/SKILL.md) / `guide`。
4. **M3 — AI 归属核心引擎与 Agent Hooks（已完成）**：在 `plinth-core` 落地归属区间模型、实时编辑平移、`diff.rs` 重映射与 TextQuote 降级，并在 `plinth-config::attribution` 与 CLI 接入 `attr` 与 Claude Code / Codex / Cursor Hooks。
5. **M4 — 编辑器 UI 闭环（已完成）**：接通设置开关、源码/实时预览双视图克制高亮、手改即转人类、`Paste as AI` / `Paste Edits From AI`、选区标记、右键子菜单与剪贴板被动弱提示。
