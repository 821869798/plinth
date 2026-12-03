# `.plinth/` 工作区与 AI 归属系统实施归档（M1 → M4）

> 类型：实施归档（已完结，冻结）
>
> 架构设计见 [`docs/architecture/ai-attribution.md`](../../architecture/ai-attribution.md)；现行工作区与 Schema 规范见 [`docs/specs/workspace-spec.md`](../../specs/workspace-spec.md)。

本文档归档记录 `.plinth/` 工作区基础设施、独立命令行 `plinth-cli`、AI 归属核心引擎与编辑器 UI 闭环的四阶段实施历程（已全部完成）。

---

## 阶段总览（Wave 1/2 + M1 → M4）

| 阶段 | 状态与主要交付物 | 依赖关系 |
| :--- | :--- | :--- |
| **前置减法（Wave 1 / 2A / 2B）** | **已完成**：完成非核心 IDE 组件减法，保留 `plinth-core/src/diff.rs`、文件对比及内置终端面板。 | — |
| **M1 — `.plinth/` 工作区基础设施** | **已完成**：在 `plinth-config` 新增 `workspace` 模块（目录布局、`.plinth/.gitignore` 一次性生成、安全路径归一化、FNV-1a 分片定位、本机写锁）；扩展 `.plinth/config.json` 与全局配置支持 `attribution` 节。 | 无前置依赖 |
| **M2 — 轻量无 GUI CLI 骨架** | **已完成**：新增 `crates/plinth-cli`（独立二进制 `plinth-cli`），提供工作区文档读写（`ls`、`outline`、`read`、`write`）、`--expect-rev` 与本机写锁并发保护、`--dry-run` 差分预览、`--json` 输出、分类退出码（`0/1/2/3/4`）、内建 `guide` 与通用 [`skills/plinth/SKILL.md`](../../../skills/plinth/SKILL.md)。 | 依赖 M1 |
| **M3 — AI 归属核心引擎与 Agent Hooks** | **已完成**：在 `plinth-core` 实现归属区间模型、随编辑实时平移拆分、基于 `diff.rs` 的外部重映射与 TextQuote 降级对齐；在 `plinth-config::attribution` 实现 sidecar 读写；在 CLI 补齐 `attr record/mark/status/clear` 与 `attr hook --harness claude\|codex\|cursor`。 | 依赖 M1、M2 |
| **M4 — 编辑器 UI 闭环** | **已完成**：接通全局与工作区 `attribution` 开关（设置页 + 快捷键/命令面板 + 右键子菜单）、源码/实时预览双视图 AI 文本淡色高亮、「手改即转人类」实时区间拆分、选区标记、`Paste as AI` / `Paste Edits From AI` / 粘贴后即时确认与剪贴板被动来源弱提示。 | 依赖 M1、M3 |
