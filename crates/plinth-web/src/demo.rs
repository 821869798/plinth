//! 浏览器 Wasm 演练场内置示例工作区与原生 AI 归属数据种子。

use std::path::Path;

use plinth_config::attribution::AttributionDocument;
use plinth_config::workspace::WorkspaceLayout;
use plinth_core::attribution::{
    AttributionMap, AttributionSpan, Contributor, ContributorKind, TextQuote,
};

/// 在内存虚拟文件系统（`/workspace`）中写入示例笔记本并初始化 `.plinth/` 元数据，
/// 返回 `(workspace_root, initial_file_path)`。
pub fn seed_demo_workspace(locale: &str) -> (&'static str, &'static str) {
    let zh = locale.starts_with("zh");
    let root = "/workspace";
    plinth_backend::vfs::reset();

    for dir in [
        "/workspace",
        "/workspace/Architecture",
        "/workspace/Essays",
        "/workspace/Research",
        "/workspace/.plinth",
        "/workspace/.plinth/attribution",
        "/workspace/.plinth/cache/baselines",
    ] {
        let _ = plinth_backend::vfs::seed_dir(dir);
    }

    let _ = plinth_backend::vfs::seed_file(
        "/workspace/.plinth/config.json",
        br#"{
  "version": 1,
  "attribution": {
    "enabled": true,
    "showHighlights": true
  }
}
"#,
    );

    let (collab_doc, claude_snippet, codex_snippet) = if zh {
        (
            "# 人机协作写作者工作区\n\n\
这一段由人类作者直接撰写，保持正常的前景色与对比度，方便在长文审校时一眼分辨自己的原始思考。\n\n\
## Agent 写入与内容归属\n\n\
当 Claude Code 或 Codex 通过 `plinth-cli write --expect-rev` 更新笔记时，工作区会把正文的 Markdown 保持纯粹，只将字级 AI 归属区间写入 `.plinth/attribution/`。\n\n\
当多个 Agent 协作改写同一份草稿时，由 Claude Code 生成的论证段落和由 Codex 补充的接口摘要都会在编辑区里以柔和褪色墨迹标出；只要你在其中任意位置手动键入或改写，那部分文字会立刻转为人类撰写。\n\n\
## 结构化预览与可编辑源码\n\n\
你可以直接在画布上点击这段文字进行编辑、选中复制，或者在右上角打开「设置 → 连接 Agent」体验 `Agent Connector` 卡片与 Prompt 提示。\n\n\
```bash\n\
plinth-cli ls --tree\n\
plinth-cli read \"Agent Collaboration.md\"\n\
plinth-cli write \"Agent Collaboration.md\" --expect-rev 4 --agent claude-code\n\
```\n",
            "当 Claude Code 或 Codex 通过 `plinth-cli write --expect-rev` 更新笔记时，工作区会把正文的 Markdown 保持纯粹，只将字级 AI 归属区间写入 `.plinth/attribution/`。",
            "由 Claude Code 生成的论证段落和由 Codex 补充的接口摘要都会在编辑区里以柔和褪色墨迹标出",
        )
    } else {
        (
            "# Human-AI Co-Authoring Workspace\n\n\
This opening paragraph was written directly by the human author, keeping full ink contrast so your own voice always stands out during review.\n\n\
## Agent Writes & Character-Level Attribution\n\n\
When Claude Code or Codex updates a note through `plinth-cli write --expect-rev`, your `.md` file remains spotless Markdown while character-level provenance is recorded in `.plinth/attribution/`.\n\n\
Draft sections contributed by Claude Code and interface summaries appended by Codex appear with subtle dimmed authorship ink; the moment you type or edit inside any span, those characters immediately become yours.\n\n\
## Live WYSIWYG & Agent Connector\n\n\
Click directly inside the editor to revise this note, select and copy snippets, or open **Settings → Agent Connector** to inspect the one-line Skill, Prompt, CLI, and Hooks cards.\n\n\
```bash\n\
plinth-cli ls --tree\n\
plinth-cli read \"Agent Collaboration.md\"\n\
plinth-cli write \"Agent Collaboration.md\" --expect-rev 4 --agent claude-code\n\
```\n",
            "When Claude Code or Codex updates a note through `plinth-cli write --expect-rev`, your `.md` file remains spotless Markdown while character-level provenance is recorded in `.plinth/attribution/`.",
            "Draft sections contributed by Claude Code and interface summaries appended by Codex appear with subtle dimmed authorship ink",
        )
    };

    let _ = plinth_backend::vfs::seed_file(
        "/workspace/Agent Collaboration.md",
        collab_doc.as_bytes(),
    );

    let mut spans = Vec::new();
    if let Some(span) = make_span(
        collab_doc,
        claude_snippet,
        "claude-code",
        "claude-sonnet-4-5",
        "anthropic",
        "sess_claude_01",
    ) {
        spans.push(span);
    }
    if let Some(span) = make_span(
        collab_doc,
        codex_snippet,
        "codex",
        "gpt-5-codex",
        "openai",
        "sess_codex_02",
    ) {
        spans.push(span);
    }
    if !spans.is_empty() {
        let layout = WorkspaceLayout::new(Path::new(root));
        let map = AttributionMap::new(spans);
        let _ = AttributionDocument::save_for_file(
            &layout,
            "Agent Collaboration.md",
            collab_doc,
            &map,
        );
    }

    let spec_doc = if zh {
        "# `.plinth/` 工作区目录规范\n\n\
Plinth 坚持「正文零污染」原则：所有 Markdown 文档保持纯文本可读，不向正文注入 HTML 注释或自定义 frontmatter。\n\n\
| 目录路径 | 用途 | 是否进 Git |\n\
| --- | --- | --- |\n\
| `.plinth/config.json` | 共享工作区设置与归属开关 | 是 |\n\
| `.plinth/attribution/<doc-id>.json` | 文档级 Agent Trace 归属区间 | 是 |\n\
| `.plinth/cache/baselines/` | 本机差异重映射基线缓存 | 否 |\n\n\
> [!NOTE]\n\
> 当外部工具脱离 CLI 直接改写 `.md` 时，编辑器会优先比对基线，并在基线缺失时回退到 `TextQuote` 上下文重定位。\n"
    } else {
        "# `.plinth/` Workspace Specification\n\n\
Plinth enforces clean-body provenance: Markdown notes stay 100% portable plain text with zero injected HTML comments or hidden frontmatter.\n\n\
| Path | Purpose | Version Controlled |\n\
| --- | --- | --- |\n\
| `.plinth/config.json` | Workspace settings & attribution toggles | Yes |\n\
| `.plinth/attribution/<doc-id>.json` | Agent Trace provenance spans | Yes |\n\
| `.plinth/cache/baselines/` | Local diff baseline cache | No |\n"
    };
    let _ = plinth_backend::vfs::seed_file(
        "/workspace/Architecture/Workspace Spec.md",
        spec_doc.as_bytes(),
    );

    let essay_doc = if zh {
        "# 为什么我们不用刺眼的背景高亮区分 AI 文本\n\n\
高饱和的背景色块不仅会和 Markdown 的 `==mark==` 语法冲突，还会让长篇写作变成一片花哨的涂鸦。\n\n\
借鉴 **iA Writer** 的 Authorship 理念，Plinth 将 AI 生成内容柔和降低不透明度至正文墨色的延伸层次——阅读时安静不抢戏，审校时结构边界清晰分明。\n"
    } else {
        "# Why Subtle Ink Beats Loud Highlights for AI Provenance\n\n\
Garish background highlights clash with Markdown `==mark==` syntax and turn long-form writing into visual clutter.\n\n\
Inspired by iA Writer Authorship, Plinth softly dims AI-contributed prose while keeping human revisions at full ink contrast.\n"
    };
    let _ = plinth_backend::vfs::seed_file(
        "/workspace/Essays/Human-AI Co-Authoring.md",
        essay_doc.as_bytes(),
    );

    let research_doc = if zh {
        "# SIR 传染病动力学备忘录\n\n\
经典的仓室模型将总人口 $N = S + I + R$ 划分为易感者（Susceptible）、感染者（Infected）与康复者（Recovered）：\n\n\
$$\n\
\\frac{dS}{dt} = -\\frac{\\beta S I}{N}, \\quad \\frac{dI}{dt} = \\frac{\\beta S I}{N} - \\gamma I, \\quad \\frac{dR}{dt} = \\gamma I\n\
$$\n\n\
当基本再生数 $R_0 = \\beta / \\gamma > 1$ 时，早期感染规模呈指数增长。\n"
    } else {
        "# SIR Compartmental Model Notes\n\n\
The classical compartmental model divides a closed population $N = S + I + R$ into Susceptible, Infected, and Recovered groups:\n\n\
$$\n\
\\frac{dS}{dt} = -\\frac{\\beta S I}{N}, \\quad \\frac{dI}{dt} = \\frac{\\beta S I}{N} - \\gamma I, \\quad \\frac{dR}{dt} = \\gamma I\n\
$$\n\n\
Epidemic growth begins whenever the basic reproduction number satisfies $R_0 = \\beta / \\gamma > 1$.\n"
    };
    let _ = plinth_backend::vfs::seed_file(
        "/workspace/Research/SIR Epidemic Modeling.md",
        research_doc.as_bytes(),
    );

    (root, "/workspace/Agent Collaboration.md")
}

fn make_span(
    text: &str,
    needle: &str,
    agent: &str,
    model: &str,
    vendor: &str,
    session: &str,
) -> Option<AttributionSpan> {
    let byte_start = text.find(needle)?;
    let start = text[..byte_start].chars().count();
    let end = start + needle.chars().count();
    Some(AttributionSpan {
        start,
        end,
        contributor: Contributor {
            kind: ContributorKind::Ai,
            agent: Some(agent.to_owned()),
            model: Some(model.to_owned()),
            vendor: Some(vendor.to_owned()),
        },
        quote: TextQuote::capture(text, start..end),
        conversation_id: Some(session.to_owned()),
        updated_at: Some("2026-12-03T00:00:00Z".to_owned()),
    })
}
