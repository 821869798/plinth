# Plinth 声明式主题体系实施计划（T1 → T4）

> 状态：T1–T4 已实施
>
> [现行主题规范](../../specs/theme-spec.md) · [文档维护规范](../../README.md)
>
> 下文保留实施前的决策、源码锚点和验收清单。12 套内置配色的语法高亮样张与两张明暗 Markdown 样张均通过改造前后的像素对比。Han 和 Ash 通过 CLI 检查并生成离线样张。

---

## 1. 目标、非目标与核心原则

### 目标

1. **配色与排版统一抽象**：将当前硬编码在 [`crates/plinth-app/src/theme/`](../../../crates/plinth-app/src/theme.rs) 的配色与硬编码在 [`crates/plinth-typeset/`](../../../crates/plinth-typeset/src/lib.rs) 的 Markdown 排版样式，抽象为渲染器无关的声明式 `theme.toml` v1 体系。
2. **抽出零 GUI 依赖纯数据 Crate**：新建 `crates/plinth-theme`，统一向 `plinth-typeset`、`plinth-app`、`plinth-web`（`wasm32`）与 `plinth-cli` 提供主题模型、Token 推导、TOML 解析与对比度校验。
3. **开放目录与完整覆盖链**：支持「内置主题 + 用户开放配置目录 + 热重载 + 随包字体 + 标题/中文斜体字族」，并保证用户显式配置永远覆盖主题默认值。
4. **建立 Agent-Native 创作闭环**：通过 `plinth-cli theme check`（Schema + WCAG 2.1 对比度 + 字体安全校验）、`docs/schemas/theme-v1.schema.json` 与 `skills/plinth-theme-author/SKILL.md`，让用户可直接驱动自己的 AI Agent 一次产出合规、高水准的自制主题，同时复用同一校验逻辑作为未来社区仓库 CI 门禁。

### 非目标

- **不引入 CSS / WebView / JS 运行时**：不走 `theme.css` 路线，不破坏纯 Rust 自绘管线与启动速度。
- **不污染 Markdown 正文**：主题配置与外部字体全部留在开放配置目录与应用设置层，不往 `.md` 文件写入样式元数据。
- **T1 零视觉变化**：现有 12 套内置主题（`plinth-night` / `plinth-slate` / `plinth-day` / `plinth-paper`、`ink` / `ember` / `midnight` / `dusk`、`sky` / `paper` / `vermilion` / `mist`）在 T1 重构完成后默认视觉必须与现状逐像素一致。
- **v1 不内置 WOFF2 解码器**：随包字体仅支持 `.ttf` / `.otf` / `.ttc`，直接复用 `plinth-render` 现有的 `swash` 引擎与 `FontSpec::Path` 按需 `mmap` 加载。

---

## 2. 已拍板的架构决策（D1–D6）

以下 6 项设计已在方案评审中拍板，执行 Agent 直接遵循即可，无需重新讨论方案：

- **D1 · 明暗模式建模（支持 `light` / `dark` / `auto`）**：
  - `color_scheme` 取值为 `"light" | "dark" | "auto"`。
  - `light` / `dark` 主题分别出现在设置页对应的浅色/深色主题列表中（完全兼容 `config.light_theme` / `config.dark_theme`）。
  - `auto` 主题在同一份 `theme.toml` 内通过 `[light]` 与 `[dark]` 子表分别提供浅色与深色配色（共享 `[typography]`、`[elements]`、`[[fonts]]`），在设置页浅色列表与深色列表中均可选择，按同一 `id` 绑定。
- **D2 · 三层覆盖优先级链**：
  - 严格遵守：`引擎内置兜底 < 当前主题 theme.toml 默认值 < 用户 config.json 显式覆盖`。
  - 直接衔接 [`crates/plinth-app/src/app/lifecycle/appearance.rs`](../../../crates/plinth-app/src/app/lifecycle/appearance.rs#L84-L123) 现有的 `Option<...>` 配置字段（`markdown_font_size`、`markdown_line_height`、`markdown_content_width`、`markdown_paragraph_spacing`、`markdown_body_font`、`editor_font`）。当用户设置为 `None`（跟随主题）时读取主题声明；用户显式设置非 `None` 时优先使用用户值，切主题不丢失用户偏好。
- **D3 · 纯数据叶子 Crate `crates/plinth-theme`（严禁依赖 `plinth-render`）**：
  - [`crates/plinth-render/Cargo.toml`](../../../crates/plinth-render/Cargo.toml) 依赖了 `winit`、`softbuffer`、macOS `objc2-*` 与 Windows `windows-sys`。因此 `plinth-theme` **绝不能依赖 `plinth-render`**，以保证 `plinth-cli` 零 GUI 依赖并兼容 `plinth-web` 的 `wasm32-unknown-unknown` 编译。
  - `plinth-theme` 自带轻量的 `pub struct Rgba { pub r: f32, pub g: f32, pub b: f32, pub a: f32 }`（提供 `hex`、`alpha`、`mix`、`luminance`、`contrast`、`readable`），由 `plinth-typeset` 与 `plinth-app` 提供到 `plinth_render::Color` 的零成本转换（`From<Rgba>` 或内联转换函数）。
  - **依赖预算**：将 [`crates/plinth-app/Cargo.toml`](../../../crates/plinth-app/Cargo.toml) 中的 `serde = { version = "1", features = ["derive", "rc"] }` 与 `serde_json = "1"` 提升至根 [`Cargo.toml`](../../../Cargo.toml) 的 `[workspace.dependencies]`；新增纯 Rust 解析依赖 `toml = { version = "0.8", default-features = false, features = ["parse"] }`（无重型宏或平台原生依赖，`wasm32` 友好）。
- **D4 · 跨平台开放主题目录**：
  - 在 [`crates/plinth-config/src/files.rs`](../../../crates/plinth-config/src/files.rs#L86-L122) 暴露 `pub fn themes_dir() -> Option<PathBuf>`，基于 `config_dir().map(|d| d.join("themes"))`，各平台路径自动对齐既有配置体系：
    - macOS：`~/Library/Application Support/plinth/themes/`
    - Windows：`%APPDATA%\plinth\themes\`（便携版为 `<exe_dir>\data\themes\`）
    - Linux：`$XDG_CONFIG_HOME/plinth/themes/` 或 `~/.config/plinth/themes/`
- **D5 · 排版缓存失效**：
  - [`crates/plinth-richtext/src/layout/types.rs`](../../../crates/plinth-richtext/src/layout/types.rs#L101-L120) 的 `Key` 新增 `pub theme_rev: u64`（切换主题或热重载 `theme.toml` 时递增）。
  - 切换主题与热重载时同步清空或使 `plinth_typeset::Memo` 失效，防止仅改标题装饰线、引用缩进、代码块圆角或表格样式时命中旧行级/块级缓存而不重排。
- **D6 · 字体槽位扩展与路径安全**：
  - [`crates/plinth-render/src/text/font.rs`](../../../crates/plinth-render/src/text/font.rs#L19-L49) 的 `FontKind` 新增 `Heading`（标题字族，未配置时回退 `Body`）与 `BodyEmphasis`（强调/斜体字族，未配置时回退 `Body` + 斜切，用于中文斜体切换宋体/楷体）。
  - 随包字体通过 `[[fonts]]` 声明相对路径，解析为绝对 `FontSpec::Path` 注册；严格拦截符号链接与 `..` 路径逃逸。

---

## 3. 现有代码锚点地图

| 现状文件与核心符号 | 当前职责 / 耦合点 | 重构后目标归属 |
| :--- | :--- | :--- |
| [`crates/plinth-app/src/theme.rs`](../../../crates/plinth-app/src/theme.rs#L27-L450) (`Palette`, `Tokens`, `Palette::build`, `DiffShade`, `luminance`, `contrast`, `readable`) | 配色模型、Token 推导与 WCAG 计算全部耦合在 `plinth-app` 内 | 颜色模型、Token 推导、WCAG 计算迁入 `plinth-theme`；UI 尺寸常量、`ViewFonts`、[`kinds.rs`](../../../crates/plinth-app/src/theme/kinds.rs) 保留在 `plinth-app/src/theme.rs` |
| [`crates/plinth-app/src/theme/plinth.rs`](../../../crates/plinth-theme/src/plinth.rs) & [`palettes.rs`](../../../crates/plinth-theme/src/palettes.rs) (`ThemeEntry`, `LIGHT_THEMES`, `DARK_THEMES`) | 12 套内置主题以编译期定长数组 `[ThemeEntry; 6]` 和 `&'static Palette` 存在 | 迁入 `plinth-theme::builtin`，保留全部 12 个 ID 与颜色像素级一致 |
| [`crates/plinth-app/src/theme/tests.rs`](../../../crates/plinth-app/src/theme/tests.rs#L216-L354) (WCAG 对比度与 `readable` 单测) | 校验函数仅作为测试存在 | 对比度与 `readable` 单测随迁移进 `plinth-theme`，并抽为可复用校验规则供 `plinth-cli theme check` 调用；`file_kind` 与 `project_badge` 测试保留在 `plinth-app` |
| [`crates/plinth-app/src/app.rs`](../../../crates/plinth-app/src/app.rs#L695) (`App.palette: &'static Palette`)、[`view/suggest.rs`](../../../crates/plinth-app/src/view/suggest.rs#L16)、[`view/terminal/grid.rs`](../../../crates/plinth-app/src/view/terminal/grid.rs#L30)、[`appearance.rs`](../../../crates/plinth-app/src/app/lifecycle/appearance.rs#L176-L202)、[`settings.rs`](../../../crates/plinth-app/src/app/settings.rs#L1335-L1360) | 全局以 `&'static Palette` 与数组下标 `theme_slot` 引用主题 | `App` 改为持有 `Arc<Theme>`（视图层按 `&Palette` / `Arc<Theme>` 消费），接入动态 `ThemeRegistry`、字体切换与热重载 |
| [`crates/plinth-typeset/src/lib.rs`](../../../crates/plinth-typeset/src/lib.rs#L642-L740) (`Colors`, `Cx`, `BODY_LINE`, `PARAGRAPH_GAP`, `TABLE_RADIUS`, `TABLE_TEXT`, `margins_with`)、[`block.rs`](../../../crates/plinth-typeset/src/block.rs#L37-L172) (`heading_with_spaces`, `quote`)、[`code.rs`](../../../crates/plinth-typeset/src/code.rs#L17-L77)、[`table.rs`](../../../crates/plinth-typeset/src/table.rs#L20-L120) | 标题比例 `[2.0, 1.5, ...]`, H1/H2 强制底线、引用竖条、代码块圆角、表格网格样式、Alert 色值全部硬编码 | `Cx` 接收 `style: &'a TypesetStyle`（及扩展的 `Colors` / `DocColors`），默认值等价现有行为 |
| [`crates/plinth-app/src/view/preview/markdown.rs`](../../../crates/plinth-app/src/view/preview/markdown.rs#L162)（含 L268、L353）& [`viewer.rs`](../../../crates/plinth-app/src/view/preview/markdown/viewer.rs#L168) | 构造排版上下文时直接调用 `Colors::new(p.text, p.text_muted, p.accent, p.dark)` | 传入当前主题解析并合并用户覆盖后的 `TypesetStyle` 与 `DocColors` |
| [`crates/plinth-richtext/src/layout/types.rs`](../../../crates/plinth-richtext/src/layout/types.rs#L101-L120) (`Key`) | 缓存键仅含 `text`、`background` 与字号行高，不含主题修订号 | 新增 `theme_rev: u64` 并透传 `TypesetStyle` 引用至 `plinth-typeset` |
| [`crates/plinth-render/src/text/font.rs`](../../../crates/plinth-render/src/text/font.rs#L19-L100) (`FontKind`, `COUNT`, 槽位常量) | 仅 7 个字体槽位，标题与正文字体共用 `Body`，缺中文强调字族槽位 | T3 新增 `Heading` 与 `BodyEmphasis` 槽位，`COUNT` 扩为 9 |
| [`crates/plinth-config/src/files.rs`](../../../crates/plinth-config/src/files.rs#L86-L122) | 提供 `config_dir()`，尚未对外暴露 `themes_dir()` | T2 新增 `pub fn themes_dir() -> Option<PathBuf>` |
| [`crates/plinth-cli/src/main.rs`](../../../crates/plinth-cli/src/main.rs) & `commands.rs` | 当前覆盖工作区读写与 AI 归属记录 | T4 新增 `theme check` / `theme init` / `theme list`（保持零 GUI 依赖） |

---

## 4. `theme.toml` v1 完整规范草案

### 4.1 目录结构与 ID 规则

```text
<themes_dir>/
  <id>/
    theme.toml        # 必需：主题清单
    fonts/            # 可选：随包分发的 .ttf / .otf / .ttc 字体
    cover.webp        # 可选：5:4 预览图（供未来设置卡片或商店展示）
    README.md         # 可选：字体来源、许可证与作者说明
```

- **ID 规范**：匹配正则 `^[a-z0-9][a-z0-9-]*(\.[a-z0-9][a-z0-9-]*)+$`（总长不超过 64 字符），且目录名必须严格等于 `theme.toml` 中的 `id`。
- **命名空间保留**：`plinth.*` 保留给官方内置主题。旧版 `config.json` 中无前缀的内置主题 ID（如 `"plinth-night"`、`"plinth-day"`、`"ink"`、`"sky"` 等 12 个）需通过向后兼容别名映射表无缝解析，不破坏老用户配置。

### 4.2 颜色格式与语义变量

- **颜色字面量**：支持 `#RRGGBB`、`#RRGGBBAA`（不区分大小写）以及 `rgba(r, g, b, a)`（`r/g/b` 为 `0..=255`，`a` 为 `0.0..=1.0`）。
- **单层语义变量**：`[chrome]`、`[syntax]`、`[elements.*]` 的颜色字段支持引用本变体已解析的基础 Token：
  - `$frame`、`$card`、`$popup`、`$text`、`$text_muted`、`$text_dim`、`$accent`、`$accent_fill`、`$border`
- **禁止复杂表达式**：不支持嵌套变量链、CSS `calc()` 或颜色混合函数，保证解析器简单且静态可校验。

### 4.3 字段清单

#### 顶层元信息（必填项标 `*`）

| 字段 | 类型 | 说明 |
| :--- | :--- | :--- |
| `schema_version`* | `u32` | 固定为 `1`（用于版本演进与不兼容阻断） |
| `id`* | `string` | 唯一标识，格式 `author.name`，须与所在文件夹名一致 |
| `name`* | `string` | 显示名称 |
| `version`* | `string` | SemVer 语义化版本号（如 `"1.0.0"`） |
| `author` | `string` | 作者名 |
| `description` | `string` | 一句话简介 |
| `color_scheme`* | `string` | `"light"` \| `"dark"` \| `"auto"` |

#### `[palette]`（单模式使用）或 `[light.palette]` / `[dark.palette]`（`auto` 模式使用）

极简主题**只需填写前 5 个必填核心色**，其余全部由 `Palette::build` 按 `dark` 规则自动推导或使用默认安全值：

| 字段 | 必填 | 默认推导策略 |
| :--- | :---: | :--- |
| `frame` | 是 | 窗口外框与状态栏底色 |
| `card` | 是 | 侧栏与编辑区卡片默认底色 |
| `text` | 是 | 主正文文字色 |
| `text_muted` | 是 | 次要文字色 |
| `accent` | 是 | 细线、图标、链接与开关强调色 |
| `popup` | 否 | 默认等于 `card`（浅色建议略亮、深色略亮一档） |
| `text_dim` | 否 | 按 `text` 与 `card` 混合推导 |
| `accent_fill` | 否 | 默认基于 `accent` 推导并保障白字对比度 ≥ 4.5 |
| `selection` | 否 | 默认 `accent` 叠低不透明度 |
| `error` / `warning` | 否 | 沿用对应深/浅默认提示色 |
| `tinted_tab` | 否 | 默认 `true` |
| `gutter` | 否 | `[Color; 2]`，默认基于 `text_dim` 与 `text_muted` |
| `git` | 否 | `[Color; 4]`（修改/新增/删除/冲突），未填继承默认 |

#### `[chrome]`（可选精细覆盖，单模式或 `[light.chrome]` / `[dark.chrome]`）

允许在不推翻 Token 推导的前提下，覆盖单个壳子区域色值：`sidebar_bg`、`editor_bg`、`tab_fill`、`border`、`hover`、`selected`、`caret`、`scrollbar`。

#### `[syntax]` 与 `[ansi]`（可选）

- `[syntax]`：`text`、`keyword`、`builtin`、`string`、`number`、`comment`、`function`、`decorator`、`property`。未填写的字段继承对应明暗的 Plinth 默认语法色，并在必要时对卡片底色做可读性提示。
- `[ansi]`：`[string; 16]`（黑、红、绿、黄、蓝、品红、青、白 + 8 个亮色）。未填时继承对应明暗默认 Plinth ANSI 16 色。

#### `[typography]`（全局与 `auto` 模式共享，均可选）

| 字段 | 类型 | 合法范围 / 默认（引擎兜底） |
| :--- | :--- | :--- |
| `body_font` | `string \| string[]` | 按顺序作为正文优先候选字族 |
| `heading_font` | `string \| string[]` | 标题专用字族（未填回退 `body_font`） |
| `mono_font` | `string \| string[]` | 等宽代码字族 |
| `emphasis_font` | `string \| string[]` | 斜体/强调字族（用于中文斜体换字族） |
| `font_size` | `f32` | `12.0 ..= 28.0`（引擎默认 `16.0`） |
| `line_height` | `f32` | `1.1 ..= 2.4`（引擎默认 `1.5`） |
| `paragraph_gap` | `f32` | `0.3 ..= 2.5`（em，引擎默认 `1.0`） |
| `content_width` | `u16` | `480 ..= 1600`（逻辑像素，引擎默认 `720`） |

#### `[elements]`（Markdown 排版样式，均可选，对应 `TypesetStyle`）

- `[elements.headings]`：`weight`（`100..=900`）、`line_height`（`1.0..=2.0`）、`color`、`margin_top`（em）、`margin_bottom`（em）
- `[elements.h1]` .. `[elements.h6]`：`scale`（`0.7..=4.0`）、`weight`、`color`、`rule`（`"none"` \| `"below"` \| `"double"`）、`rule_color`、`margin_top`、`margin_bottom`
- `[elements.blockquote]`：`style`（`"bar"` \| `"plain"` \| `"tinted"`）、`bar_width`（px）、`bar_color`、`bg`、`color`、`indent`（px）
- `[elements.inline_code]`：`color`、`bg`、`border`、`radius`（px）
- `[elements.code_block]`：`style`（`"flat"` \| `"outline"`）、`scale`（`0.6..=1.2`）、`line_height`（`1.0..=2.2`）、`bg`、`border`、`radius`
- `[elements.table]`：`style`（`"grid"` \| `"horizontal"` \| `"striped"`）、`scale`（`0.6..=1.2`）、`radius`、`header_bg`、`border`、`line`
- `[elements.hr]`：`height`（px）、`color`、`margin`（em）
- `[elements.link]`：`color`、`underline`（`"always"` \| `"hover"` \| `"none"`）
- `[elements.strong]`：`color`、`weight`
- `[elements.em]`：`style`（`"italic"` \| `"font"`）、`color`
- `[elements.mark]`：`bg`、`color`
- `[elements.alerts]`：`note`、`tip`、`important`、`warning`、`caution`

> **配色覆盖说明**：`color_scheme = "auto"` 时，允许 `[light.elements.*]` / `[dark.elements.*]` 仅对受明暗影响的颜色字段（如 `rule_color`、`bar_color`、`bg`、`inline_code.color`、`alerts`）做深浅微调，推荐优先使用 `$accent` / `$border` 等语义变量共享结构配置。

#### `[[fonts]]`（随包字体声明，可选数组）

| 字段 | 必填 | 说明 |
| :--- | :---: | :--- |
| `family` | 是 | 字体族名称（需与 `[typography]` 中引用名称匹配） |
| `src` | 是 | 包内相对路径，仅允许 `.ttf` / `.otf` / `.ttc` |
| `weight` | 否 | 默认 `400` |
| `style` | 否 | `"normal"` \| `"italic"`，默认 `"normal"` |
| `license` | 否 | SPDX 标识（如 `"OFL-1.1"`）或同目录许可证相对路径；缺失时校验器报 Warning |

### 4.4 示例 `theme.toml`（单模式中文书卷风范例）

```toml
schema_version = 1
id = "plinth.han"
name = "Han"
version = "1.0.0"
author = "Plinth"
description = "暖白底配松绿强调色，面向中文长文阅读。"
color_scheme = "light"

[palette]
frame = "#f2f0eb"
card = "#fcfbf8"
popup = "#ffffff"
text = "#2e2c29"
text_muted = "#6e6961"
accent = "#1b8a74"

[chrome]
sidebar_bg = "#f5f3ee"

[typography]
body_font = ["PingFang SC", "Noto Sans CJK SC"]
heading_font = ["Songti SC", "Noto Serif CJK SC"]
emphasis_font = ["Kaiti SC", "Songti SC"]
font_size = 16
line_height = 1.8
paragraph_gap = 1.2
content_width = 760

[elements.headings]
weight = 600
line_height = 1.35

[elements.h1]
scale = 2.2
rule = "double"
rule_color = "$border"

[elements.h2]
scale = 1.6
rule = "none"

[elements.blockquote]
style = "bar"
bar_width = 2
bar_color = "$accent"
color = "$text_muted"
indent = 24

[elements.inline_code]
color = "#b83b3b"
radius = 4

[elements.code_block]
style = "outline"
radius = 4

[elements.table]
style = "horizontal"
header_bg = "#f2f0eb"

[elements.em]
style = "font"
```

### 4.5 内置校验规则（Error vs Warning）

以下规则实现在 `plinth-theme::validate`，同时驱动 `plinth-cli theme check` 与未来社区仓库 PR CI：

- **Errors（硬拦截，退出码非 0）**：
  1. `schema_version != 1`，或缺少必填字段（`id` / `name` / `version` / `color_scheme` / 必填基础色）。
  2. **拒绝未知字段**（使用 `#[serde(deny_unknown_fields)]` 或等效校验），防止 Agent 幻觉写出无效配置并自以为生效。
  3. 非法 `id`（不匹配正则、长度超限、与目录名不一致）、非法 SemVer、非法色值/未知 `$变量`、非法枚举值、数值越界。
  4. **路径与包体安全**：发现任何符号链接、`..` 路径穿越、绝对路径；`[[fonts]]` 扩展名非 `.ttf`/`.otf`/`.ttc`、字体文件缺失、单字体文件 > 8 MB、主题目录总大小 > 20 MB。
  5. **WCAG 2.1 最低可读性底线**：
     - `text` vs `editor_bg` < 4.5
     - `text_muted` vs `editor_bg` < 4.5
     - `link` vs `editor_bg` < 4.5
     - `text_on_accent` vs `accent_fill` < 4.5
     - `text` vs `selection` < 3.0
     - 侧栏 `text` vs `sidebar_bg` < 4.5
     - `syntax` 非注释色 vs `editor_bg` < 4.5；`syntax_comment` vs `editor_bg` < 3.5
     - `ansi` 16 色（跳过深色主题 `ansi[0]` 与浅色主题 `ansi[15]`）vs `editor_bg` < 3.0
- **Warnings（提示改进，不阻断加载与退出码）**：
  1. 正文 `text` vs `editor_bg` 对比度落在 `4.5 .. 7.0` 之间（提示 Plinth 推荐长文阅读达到 WCAG AAA ≥ 7.0）。
  2. `editor_bg` 接近纯黑或纯白（相对亮度 `luminance <= 0.005 || >= 0.97`）。
  3. `[[fonts]]` 未声明 `license`。
  4. 缺少 `cover.webp` 或 `description`（仅提示，不影响本地使用）。

---

## 5. 四阶段实施路线（T1 → T4）

### T1 · 核心抽象重构（纯重构，零视觉变化）

- **目标**：解耦 `&'static Palette` 与 `plinth-typeset` 硬编码样式，使全部 12 套内置主题经由 `plinth-theme` 管线渲染且零视觉差异。
- **任务清单**：
  1. **Workspace 依赖整理**：在根 [`Cargo.toml`](../../../Cargo.toml) 的 `[workspace.dependencies]` 中加入 `plinth-theme = { path = "crates/plinth-theme" }`，并将 `serde`、`serde_json` 提升为 workspace 依赖。
  2. **新建 `crates/plinth-theme`**：
     - 定义 `Rgba`、`Tokens`、`Palette`、`DiffShade`、WCAG `luminance` / `contrast` / `readable`；
     - 定义 `ThemeMeta`、`TypesetStyle`、`DocColors`、`ThemeFonts`、`ThemeVariant`、`Theme`（实现 `Default` 使 `TypesetStyle::default()` 精准复现当前硬编码参数）；
     - 迁入 12 套内置主题并导出按 ID（含旧版无前缀别名）与明暗检索函数，保留全部 WCAG 单测。
  3. **改造 `crates/plinth-typeset`**：
     - 依赖 `plinth-theme`；
     - 扩展 [`Colors`](../../../crates/plinth-typeset/src/lib.rs#L642) 与 [`Cx`](../../../crates/plinth-typeset/src/lib.rs#L694) 接收 `style: &'a TypesetStyle`；
     - 收拢 [`block.rs`](../../../crates/plinth-typeset/src/block.rs#L49-L167)、[`code.rs`](../../../crates/plinth-typeset/src/code.rs#L18-L76)、[`table.rs`](../../../crates/plinth-typeset/src/table.rs#L20-L120)、`inline.rs` 与 `margins_with` 中直接使用的硬编码常量为从 `Cx.style` 读取；
     - **注意**：`memo.rs` 中的块/行缓存键须把 `style` 指纹（或 `theme_rev`）纳入，避免命中旧样式缓存。
  4. **改造 `crates/plinth-richtext`**：
     - [`layout/types.rs`](../../../crates/plinth-richtext/src/layout/types.rs#L101-L120) 的 `Key` 新增 `pub theme_rev: u64`；
     - `LayoutInput` 与调用链透传 `&TypesetStyle`。
  5. **改造 `crates/plinth-app`**：
     - 在 [`crates/plinth-app/src/theme.rs`](../../../crates/plinth-app/src/theme.rs) 中重导出 `plinth-theme` 核心类型，保留 UI 布局常量、`ViewFonts` 与 `kinds.rs`；
     - 将 `App.palette`、`view/suggest.rs`、`view/terminal/grid.rs`、`view/preview/markdown/` 等处的 `&'static Palette` 替换为 `Arc<Theme>` / `&Palette`；
     - 在 [`appearance.rs`](../../../crates/plinth-app/src/app/lifecycle/appearance.rs#L84-L123) 按 D2 优先级将 `Theme` 的排版默认值与 `Config` 的 `Option<...>` 合并传入渲染。
- **验收标准**：
  - 全量既有测试（含 WCAG 对比度测试与预览快照测试）零回归全绿；
  - `cargo clippy --workspace --all-targets --locked -- -D warnings` 无警告；
  - 若环境装有 `wasm32-unknown-unknown` target，`cargo check -p plinth-web --target wasm32-unknown-unknown` 通过。

---

### T2 · `theme.toml` 解析、开放目录加载、热重载与设置页接入

- **目标**：打通外部 `theme.toml` 读取、校验、目录扫描、修改即热重载与设置页选主题体验。
- **任务清单**：
  1. **完善 `crates/plinth-theme`**：
     - 引入 `toml` crate，实现 `parse_manifest`、`resolve_theme`（含 `$token` 展开、`auto` 双变体展开、默认值推导与路径逃逸检查）、`load_dir` 与 `validate`（输出结构化 `Diagnostics { errors, warnings, contrast_report }`）。
  2. **暴露目录接口**：
     - 在 [`crates/plinth-config/src/files.rs`](../../../crates/plinth-config/src/files.rs#L86-L122) 新增 `pub fn themes_dir() -> Option<PathBuf>`，供 `plinth-app` 与 `plinth-cli` 共用。
  3. **实现 `ThemeRegistry`（`crates/plinth-app`）**：
     - 维护内置主题 + 外部目录主题列表；
     - 非 `wasm32` 平台启动时扫描 `themes_dir()`；单个外部主题损坏时只记录错误诊断，绝不阻塞应用启动；若 `config.light_theme` / `config.dark_theme` 指向不存在的 ID，自动安全回退默认内置主题（且不粗暴覆写用户配置中可能暂时不可用的自定义 ID）。
  4. **实时热重载**：
     - 复用 Workspace 已有 `notify` 依赖监听 `themes_dir()`（150ms 去抖，仅非 `wasm32`）；
     - 监听到 `theme.toml` 变化时重新加载，若当前激活主题受影响：
       - 解析与基础校验通过 → 递增 `theme_rev`、更新 `App.theme`、同步 `renderer.set_background`、`terminal_theme_changed()`、清空 `Memo`、刷新字体（若涉及）、重绘窗口；
       - 解析失败 → **保留上一个有效 `Arc<Theme>` 不闪烁不崩溃**，并在状态栏闪现错误提示（含具体字段/行号原因）。
  5. **设置页接入**：
     - 外观设置页（[`settings.rs`](../../../crates/plinth-app/src/app/settings.rs)、`layout/settings.rs`、`plinth-i18n`）将浅色/深色主题下拉菜单分为「内置主题」与「自定义主题」，并增加「打开主题目录」按钮（不存在时先创建目录再调用系统文件管理器打开）。
- **验收标准**：
  - 新增单测覆盖：极简 5 色 `theme.toml` 解析、完整字段解析、`auto` 双变体解析、未知字段拦截、`$变量` 展开、路径穿越/符号链接拦截、配置覆盖链优先级、热重载成功与出错保底回退。

---

### T3 · 排版表达力落地与随包字体

- **目标**：把 `TypesetStyle` 与 `[[fonts]]` 的视觉定制能力在排版引擎和字体子系统真实落地。
- **任务清单**：
  1. **扩展字体槽位（`crates/plinth-render`）**：
     - 在 [`crates/plinth-render/src/text/font.rs`](../../../crates/plinth-render/src/text/font.rs#L19-L100) 为 `FontKind` 增加 `Heading` 与 `BodyEmphasis`（`COUNT` 增为 9，对应槽位按需延迟 `mmap`，未配置时 `Heading` 回退 `Body`，`BodyEmphasis` 回退 `Body` 并保留斜切行为）；
     - 为 `Renderer::set_fonts` 引入结构体参数（如 `FontSet<'a>`）接收各槽位 `FontSpec` 列表，避免超过 Clippy 参数个数上限。
  2. **随包字体加载与优先级合并（`crates/plinth-app`）**：
     - 按 D2 合并规则组装 `FontSet`：主题 `[[fonts]]` 声明的本地 `.ttf`/`.otf`/`.ttc` 解析为绝对 `FontSpec::Path` 并排在对应槽位候选前；用户设置中的 `markdown_body_font` / `editor_font` 优先于主题字体；
     - 加载非法字体文件时捕获 `FontError` 并安全回退系统字体，不崩溃。
  3. **排版器风格落地（`crates/plinth-typeset`）**：
     - 标题：支持独立 `scale`、`weight`、`line_height`、`color`、`margin_top/bottom`、`FontKind::Heading`，以及 `rule = "none" | "below" | "double"`；
     - 引用块：落地 `"bar"` / `"plain"` / `"tinted"` 三样式及自定义 `bar_width` / `indent` / `color` / `bg`；
     - 代码块：落地 `"flat"` / `"outline"` 样式与可配圆角/行高/缩放/边框；
     - 表格：落地 `"grid"` / `"horizontal"`（仅保留横线，类似书籍三线表） / `"striped"`（斑马纹行底色）三样式；
     - 行内元素：落地 `inline_code` 前景色与圆角、`mark` 背景/前景色、`link` 下划线模式、`em.style = "font"` 切换 `FontKind::BodyEmphasis`（实现中文正文用无衬线、斜体自动切宋体/楷体且不斜切）。
  4. **提供黄金示例主题**：
     - 在仓库增加 2 套可直接参考的完整范例（如 `examples/themes/plinth.han/` 与 `examples/themes/plinth.ash/`），覆盖单明暗与 `auto`、中文排版风格，供单测和 Agent 模仿。
- **验收标准**：
  - `plinth-render` / `plinth-typeset` / `plinth-app` 新增单测验证：中文 `em` 切换 `BodyEmphasis` 字体且非斜切、`h1` 双线与无底线、引用三样式、`outline` 代码块、`horizontal`/`striped` 表格、`[[fonts]]` 本地 `.ttf` 加载。

---

### T4 · CLI 校验闭环、JSON Schema 与 Agent Authoring Skill

- **目标**：跑通「AI 写主题 → CLI 自动体检 + 对比度打分 → 离线出图自检 → 修好即用」的完整闭环。
- **任务清单**：
  1. **扩展 `crates/plinth-cli`（保持零 GUI 依赖）**：
     - 在 `crates/plinth-cli/Cargo.toml` 添加 `plinth-theme.workspace = true`（**严禁引入 `plinth-render` 或 `plinth-app`**）；
     - 新增命令组（均支持 `--json` 输出以配合 Agent 解析）：
       - `plinth-cli theme check <DIR> [--json]`：执行完整 Schema、安全与 WCAG 2.1 对比度体检，返回结构化 `errors`、`warnings`、各项 `contrast_ratios` 与规范退出码（通过返回 0，含 Error 返回非 0）；
       - `plinth-cli theme init <DIR> --id <ID> --name <NAME> [--scheme light|dark|auto]`：生成合规脚手架 `theme.toml`；
       - `plinth-cli theme list [--json]`：列出所有内置主题与 `themes_dir()` 发现的主题及其校验状态。
  2. **离线样张出图（放在 `xtask`，不进 `plinth-cli`）**：
     - 在 `xtask` 新增 `cargo xtask theme-preview <DIR> --out <PNG>`（及可选 `--sample <MD>`），复用 `plinth-render` + `plinth-typeset` 在无窗口环境下把标准中英文测试文档排成 PNG 截图，供多模态 Agent 自检排版、间距与视觉观感，同时守住 `plinth-cli` 轻量化边界。
  3. **发布 JSON Schema**：
     - 新增 `docs/schemas/theme-v1.schema.json`，与 `plinth-theme` 的 TOML/JSON 数据模型保持 1:1 同步，并在测试中校验所有字段、枚举值与数值范围与 Rust 类型一致。
  4. **编写官方创作 Skill**：
     - 新增 `skills/plinth-theme-author/SKILL.md`，内容涵盖：
       - Plinth 视觉审美约束（避免纯黑纯白、保证正文 WCAG AAA ≥ 7:1 建议值、`OKLCH` 等明度/彩度分散语法色相、中文字体回退策略、深浅配对原则）；
       - `theme.toml` v1 字段速查与黄金范例指引；
       - 强制执行工作流：`plinth-cli theme init` → 编辑 `theme.toml` → `plinth-cli theme check --json` 修清全部 Error/Warning →（如在源码仓环境）跑 `cargo xtask theme-preview` 看图调优 → 安装到 `themes_dir()` 验证。
  5. **文档收口（遵循 [`docs/README.md`](../../README.md) 规范）**：
     - 将稳定下来的 `theme.toml` v1 契约沉淀至 `docs/specs/theme-spec.md`；
     - 更新 [`docs/README.md`](../../README.md) 索引，并将本实施计划移入 `docs/plans/archive/theme-system.md` 冻结归档。
- **验收标准**：
  - `plinth-cli theme check examples/themes/plinth.han --json` 与 `plinth.ash` 返回 `0` 且无 Error；
  - 故意构造低对比度、未知字段、`..` 路径逃逸与符号链接用例均能被 `theme check` 精准拦截并返回非 0；
  - `cargo xtask theme-preview` 可在无显示器/CI 环境下稳定生成包含文字、标题、表格、代码块与中文斜体的 PNG。

---

## 6. 工程红线与避坑清单（执行 Agent 必读）

1. **Workspace 严苛 Lint 策略（`Cargo.toml` L87–L105）**：
   - 启用了 `unsafe_code = "deny"`、`missing_docs = "warn"`、`missing_errors_doc = "warn"`、`missing_panics_doc = "warn"`、`doc_markdown = "warn"`、`broken_intra_doc_links = "warn"`、`private_intra_doc_links = "warn"`。
   - CI 执行 Clippy 时带 `-D warnings`，**所有 `pub` 结构体、枚举、字段、函数、常量都必须补齐中文 doc 注释**（含 `# Errors` / `# Panics` 小节），doc 链接必须准确指向可见条目，注释与文档换行宽保持在 **100 列以内**。
2. **Commit Subject 与 PR 标题规范（`.github/workflows/commits.yml`）**：
   - 严格匹配 `^(build|chore|ci|docs|feat|fix|perf|refactor|revert|style|test): [[:graph:]][[:print:]]*$`：只能使用可打印 ASCII 字符，**禁止出现 scope 括号（如 `feat(theme):`）、禁止出现中文和 Emoji**。
3. **依赖边界与体积守恒**：
   - `plinth-theme` 与 `plinth-cli` **绝对禁止引入 `plinth-render`、`winit` 或系统窗口库**；
   - 新增任何 crate 依赖时关闭默认特性（`default-features = false`）并确认支持 `wasm32`。
4. **`wasm32` 编译兼容红线**：
   - `plinth-web` 会把 `plinth-app` 编译为 `wasm32-unknown-unknown`。所有涉及 `std::fs` 扫主题目录、`notify` 文件监听、调系统文件管理器打开目录的代码，**必须严格包裹在 `#[cfg(not(target_arch = "wasm32"))]` 内**。
5. **切换与热重载同步清单（防漏刷新）**：
   - 每次切换主题或热重载生效时，务必完整联动以下 5 步，缺一不可：
     1. `renderer.set_background(theme.palette.frame_bg)`；
     2. `self.terminal_theme_changed()`（同步 PTY/终端 ANSI 与背景色）；
     3. 若主题字体或 `[[fonts]]` 发生变更，调用 `self.apply_fonts()`；
     4. 递增 `theme_rev` 并失效 `plinth_typeset::Memo`，确保 Markdown 排版块重算；
     5. `self.place_traffic_lights()` 与 `self.request_redraw()`。
6. **安全与容错底线**：
   - 外部 `theme.toml` 与字体目录**永远按不可信输入处理**，解析路径严禁 `.unwrap()` / `.expect()`；
   - 遇到损坏 TOML、越界数值、符号链接、不可用字体文件时，必须优雅降级并保持应用当前可用界面与编辑会话不中断。

---

## 7. 统一验证命令清单

每个阶段（T1–T4）提交 PR 前必须完整跑通以下检查并确认全部退出码为 0：

```sh
# 1. 格式检查
cargo fmt --all --check

# 2. 全工作区静态检查（将警告视为错误）
cargo clippy --workspace --all-targets --locked -- -D warnings

# 3. 核心无 GUI crate 测试（按已完成阶段包含对应包）
cargo test -p plinth-theme -p plinth-config -p plinth-typeset -p plinth-richtext -p plinth-cli --locked

# 4. 桌面主程序测试（含外观、设置与 Markdown 快照回归）
cargo test -p plinth-app --locked

# 5. wasm32 构建检查（如本机已安装 wasm32-unknown-unknown target）
cargo check -p plinth-web --target wasm32-unknown-unknown --locked

# 6. T4 完成后额外校验范例主题与离线出图
plinth-cli theme check examples/themes/plinth.han --json
plinth-cli theme check examples/themes/plinth.ash --json
cargo xtask theme-preview examples/themes/plinth.han --out /tmp/plinth-han-preview.png
```
