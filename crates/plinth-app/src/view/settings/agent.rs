//! 设置中的「连接 Agent」页：参考 Quiet.md 的卡片式排版，按卡片展示 Skill 安装、
//! Agent 自助配置提示词、`plinth-cli` 示例命令以及 AI 内容归属开关与 Hook 命令。

use web_time::Instant;

use plinth_i18n::t;
use plinth_render::{Faux, FontKind, Frame, Rect};

use super::*;
use crate::layout::{Setting, SettingsPage, SettingsPart, settings_thumb};

const CARD_GAP: f32 = 16.0;
const CARD_PAD_X: f32 = 20.0;
const CARD_PAD_Y: f32 = 16.0;
const CARD_RADIUS: f32 = 10.0;
const SNIPPET_RADIUS: f32 = 8.0;
const SNIPPET_PAD_X: f32 = 14.0;
const SNIPPET_PAD_Y: f32 = 10.0;
const SNIPPET_LINE_H: f32 = 19.0;
const COPY_BTN: f32 = 26.0;
const COPY_SLOT_W: f32 = 34.0;
const PILL_H: f32 = 20.0;
const ACTION_BTN_H: f32 = 26.0;
const TOGGLE_ROW_H: f32 = 40.0;

const BOLD: Faux = Faux {
    bold: true,
    italic: false,
};

const SKILL_COMMAND: &str = "npx skills add Loosand/plinth";
const AGENT_PROMPT: &str = "Install the Plinth skill and CLI by following https://github.com/Loosand/plinth/blob/main/docs/AGENT_INSTALL.md";
const CLI_EXAMPLES: [&str; 4] = [
    "plinth-cli ls",
    "plinth-cli outline notes/draft.md",
    "plinth-cli read notes/draft.md --json",
    "plinth-cli guide",
];
const HOOK_COMMAND: &str = "plinth-cli attr hook --workspace . --harness claude --event post --json";

struct SnippetBox {
    rect: Rect,
    copy_btn: Rect,
    lines: Vec<String>,
    font: FontKind,
    setting: Setting,
}

struct ToggleItem {
    row: Rect,
    track: Rect,
    setting: Setting,
    label: &'static str,
}

struct HeaderAction {
    rect: Rect,
    label: &'static str,
    part: Option<SettingsPart>,
    installed_badge: bool,
    is_link: bool,
}

struct CardGeom {
    rect: Rect,
    title: &'static str,
    badge: Option<(&'static str, Rect)>,
    action: Option<HeaderAction>,
    desc_lines: Vec<String>,
    desc_top: f32,
    toggles: Vec<ToggleItem>,
    toggle_group: Option<Rect>,
    snippet: SnippetBox,
}

/// 「连接 Agent」页的完整几何，供绘制、滚动范围与鼠标点击共用。
pub(crate) struct AgentLayout {
    cards: Vec<CardGeom>,
    pub(crate) content_h: f32,
    pub(crate) body: Rect,
    pub(crate) parts: Vec<(Rect, SettingsPart)>,
}

impl AgentLayout {
    /// 返回正文的最大滚动量（逻辑像素）。
    pub(crate) fn max_scroll(&self) -> f32 {
        (self.content_h - self.body.h).max(0.0)
    }

    /// 返回窗口坐标 `(x, y)` 处的可交互部件。
    pub(crate) fn part_at(&self, x: f32, y: f32) -> Option<SettingsPart> {
        if !self.body.contains(x, y) {
            return None;
        }
        self.parts
            .iter()
            .find(|(rect, _)| rect.contains(x, y))
            .map(|&(_, part)| part)
    }
}

/// 用给定测量函数计算「连接 Agent」页的几何。
pub(crate) fn compute(
    app: &App,
    body: Rect,
    measure: &mut dyn FnMut(FontKind, f32, &str) -> f32,
) -> AgentLayout {
    let x = body.x + SETTINGS_PAD;
    let card_w = (body.w - SETTINGS_PAD * 2.0).max(0.0);
    let inner_w = (card_w - CARD_PAD_X * 2.0).max(0.0);
    let ui_size = app.fonts.ui;
    let small_size = app.fonts.ui_small;

    let scroll = crate::layout::drawn_scroll(app.settings.scroll).max(0.0);
    let start_y = body.y + 4.0 - scroll;

    let cli_installed = crate::shell_command::agent_cli_installed();
    let cli_bundled = crate::shell_command::bundled_agent_cli().is_some();

    let mut y = start_y;
    let mut cards = Vec::with_capacity(4);
    let mut parts = Vec::new();

    // 1. 安装 Skill（推荐）
    let skill_card = build_snippet_card(
        CardBuildArgs {
            x,
            y,
            card_w,
            inner_w,
            ui_size,
            small_size,
            title: t!("settings-agent-card-skill-title"),
            badge: Some(t!("settings-agent-card-recommended")),
            header_link: None,
            header_button: None,
            desc: t!("settings-agent-card-skill-desc"),
            snippet_lines: &[SKILL_COMMAND],
            snippet_font: FontKind::Mono,
            setting: Setting::AgentInstallSkill,
        },
        measure,
    );
    collect_card_parts(&skill_card, &mut parts);
    y = skill_card.rect.bottom() + CARD_GAP;
    cards.push(skill_card);

    // 2. 让 Agent 自己配置
    let prompt_card = build_snippet_card(
        CardBuildArgs {
            x,
            y,
            card_w,
            inner_w,
            ui_size,
            small_size,
            title: t!("settings-agent-card-prompt-title"),
            badge: None,
            header_link: Some((
                t!("settings-agent-card-guide-link"),
                Setting::AgentInstallGuide,
            )),
            header_button: None,
            desc: t!("settings-agent-card-prompt-desc"),
            snippet_lines: &[AGENT_PROMPT],
            snippet_font: FontKind::Ui,
            setting: Setting::AgentSetupPrompt,
        },
        measure,
    );
    collect_card_parts(&prompt_card, &mut parts);
    y = prompt_card.rect.bottom() + CARD_GAP;
    cards.push(prompt_card);

    // 3. CLI (`plinth-cli`)
    let cli_action = if cli_installed {
        Some((t!("settings-agent-card-cli-done"), None, true))
    } else if cli_bundled {
        Some((
            t!("settings-agent-card-cli-install"),
            Some(SettingsPart::Action(Setting::AgentInstallCli)),
            false,
        ))
    } else {
        None
    };
    let cli_card = build_snippet_card(
        CardBuildArgs {
            x,
            y,
            card_w,
            inner_w,
            ui_size,
            small_size,
            title: t!("settings-agent-card-cli-title"),
            badge: None,
            header_link: None,
            header_button: cli_action,
            desc: t!("settings-agent-card-cli-desc"),
            snippet_lines: &CLI_EXAMPLES,
            snippet_font: FontKind::Mono,
            setting: Setting::AgentCliExamples,
        },
        measure,
    );
    collect_card_parts(&cli_card, &mut parts);
    y = cli_card.rect.bottom() + CARD_GAP;
    cards.push(cli_card);

    // 4. AI 内容归属与 Hooks
    let attr_card = build_attribution_card(x, y, card_w, inner_w, ui_size, small_size, measure);
    collect_card_parts(&attr_card, &mut parts);
    y = attr_card.rect.bottom();
    cards.push(attr_card);

    let content_h = (y - start_y) + 4.0 + SETTINGS_BOTTOM;
    AgentLayout {
        cards,
        content_h,
        body,
        parts,
    }
}

struct CardBuildArgs<'a> {
    x: f32,
    y: f32,
    card_w: f32,
    inner_w: f32,
    ui_size: f32,
    small_size: f32,
    title: &'static str,
    badge: Option<&'static str>,
    header_link: Option<(&'static str, Setting)>,
    header_button: Option<(&'static str, Option<SettingsPart>, bool)>,
    desc: &'static str,
    snippet_lines: &'a [&'static str],
    snippet_font: FontKind,
    setting: Setting,
}

fn build_header(
    args: &CardBuildArgs<'_>,
    measure: &mut dyn FnMut(FontKind, f32, &str) -> f32,
) -> (Option<(&'static str, Rect)>, Option<HeaderAction>, f32) {
    let header_y = args.y + CARD_PAD_Y;
    let title_w = measure(FontKind::Ui, args.ui_size, args.title);
    let mut header_h: f32 = 22.0;

    let badge = args.badge.map(|label| {
        let pill_w = measure(FontKind::Ui, args.small_size, label) + 16.0;
        let rect = Rect::new(
            args.x + CARD_PAD_X + title_w + 10.0,
            header_y + (header_h - PILL_H) / 2.0,
            pill_w,
            PILL_H,
        );
        (label, rect)
    });

    let action = if let Some((label, link_setting)) = args.header_link {
        let w = measure(FontKind::Ui, args.small_size, label) + crate::layout::LINK_ICON_W + 12.0;
        header_h = header_h.max(ACTION_BTN_H);
        let rect = Rect::new(
            args.x + args.card_w - CARD_PAD_X - w,
            header_y + (header_h - ACTION_BTN_H) / 2.0,
            w,
            ACTION_BTN_H,
        );
        Some(HeaderAction {
            rect,
            label,
            part: Some(SettingsPart::Link(link_setting)),
            installed_badge: false,
            is_link: true,
        })
    } else if let Some((label, part, installed)) = args.header_button {
        let w = measure(FontKind::Ui, args.small_size, label) + 20.0;
        header_h = header_h.max(ACTION_BTN_H);
        let rect = Rect::new(
            args.x + args.card_w - CARD_PAD_X - w,
            header_y + (header_h - ACTION_BTN_H) / 2.0,
            w,
            ACTION_BTN_H,
        );
        Some(HeaderAction {
            rect,
            label,
            part,
            installed_badge: installed,
            is_link: false,
        })
    } else {
        None
    };

    (badge, action, header_y + header_h)
}

fn build_snippet_box(
    (x, top, inner_w): (f32, f32, f32),
    small_size: f32,
    raw_lines: &[&str],
    font: FontKind,
    setting: Setting,
    measure: &mut dyn FnMut(FontKind, f32, &str) -> f32,
) -> SnippetBox {
    let text_room = (inner_w - SNIPPET_PAD_X - 8.0 - COPY_SLOT_W).max(40.0);
    let mut wrapped = Vec::new();
    for &raw in raw_lines {
        let lines = crate::layout::wrap_text(raw, text_room, |s| measure(font, small_size, s));
        if lines.is_empty() {
            wrapped.push(String::new());
        } else {
            for line in lines {
                wrapped.push(line.to_owned());
            }
        }
    }
    let text_h = (wrapped.len().max(1) as f32) * SNIPPET_LINE_H;
    let box_h = (text_h + SNIPPET_PAD_Y * 2.0).max(COPY_BTN + 12.0);
    let rect = Rect::new(x + CARD_PAD_X, top, inner_w, box_h);
    let copy_btn = Rect::new(
        rect.right() - 8.0 - COPY_BTN,
        rect.y + ((SNIPPET_LINE_H + SNIPPET_PAD_Y * 2.0 - COPY_BTN) / 2.0).max(6.0),
        COPY_BTN,
        COPY_BTN,
    );
    SnippetBox {
        rect,
        copy_btn,
        lines: wrapped,
        font,
        setting,
    }
}

fn build_snippet_card(
    args: CardBuildArgs<'_>,
    measure: &mut dyn FnMut(FontKind, f32, &str) -> f32,
) -> CardGeom {
    let (badge, action, header_bottom) = build_header(&args, measure);
    let desc_top = header_bottom + 6.0;
    let desc_lines: Vec<String> =
        crate::layout::wrap_text(args.desc, args.inner_w, |s| {
            measure(FontKind::Ui, args.small_size, s)
        })
        .into_iter()
        .map(str::to_owned)
        .collect();
    let desc_h = (desc_lines.len().max(1) as f32) * SETTINGS_DESC_LINE;
    let snippet_top = desc_top + desc_h + 12.0;
    let snippet = build_snippet_box(
        (args.x, snippet_top, args.inner_w),
        args.small_size,
        args.snippet_lines,
        args.snippet_font,
        args.setting,
        measure,
    );
    let card_h = (snippet.rect.bottom() - args.y) + CARD_PAD_Y;

    CardGeom {
        rect: Rect::new(args.x, args.y, args.card_w, card_h),
        title: args.title,
        badge,
        action,
        desc_lines,
        desc_top,
        toggles: Vec::new(),
        toggle_group: None,
        snippet,
    }
}

fn build_attribution_card(
    x: f32,
    y: f32,
    card_w: f32,
    inner_w: f32,
    ui_size: f32,
    small_size: f32,
    measure: &mut dyn FnMut(FontKind, f32, &str) -> f32,
) -> CardGeom {
    let header_args = CardBuildArgs {
        x,
        y,
        card_w,
        inner_w,
        ui_size,
        small_size,
        title: t!("settings-agent-card-attr-title"),
        badge: None,
        header_link: None,
        header_button: None,
        desc: t!("settings-agent-card-attr-desc"),
        snippet_lines: &[HOOK_COMMAND],
        snippet_font: FontKind::Mono,
        setting: Setting::AgentHookCommand,
    };
    let (badge, action, header_bottom) = build_header(&header_args, measure);
    let desc_top = header_bottom + 6.0;
    let desc_lines: Vec<String> =
        crate::layout::wrap_text(header_args.desc, inner_w, |s| {
            measure(FontKind::Ui, small_size, s)
        })
        .into_iter()
        .map(str::to_owned)
        .collect();
    let desc_h = (desc_lines.len().max(1) as f32) * SETTINGS_DESC_LINE;

    let group_x = x + CARD_PAD_X;
    let group_top = desc_top + desc_h + 12.0;
    let mut toggles = Vec::with_capacity(2);
    for (idx, (setting, label)) in [
        (Setting::AttributionEnabled, t!("settings-attribution-enabled")),
        (
            Setting::AttributionShowHighlights,
            t!("settings-attribution-highlights"),
        ),
    ]
    .into_iter()
    .enumerate()
    {
        let row_y = group_top + idx as f32 * TOGGLE_ROW_H;
        let row = Rect::new(group_x, row_y, inner_w, TOGGLE_ROW_H);
        let track = Rect::new(
            row.right() - SETTINGS_INSET - SETTINGS_SWITCH_W,
            row.y + (TOGGLE_ROW_H - SETTINGS_SWITCH_H) / 2.0,
            SETTINGS_SWITCH_W,
            SETTINGS_SWITCH_H,
        );
        toggles.push(ToggleItem {
            row,
            track,
            setting,
            label,
        });
    }
    let toggle_group = Rect::new(group_x, group_top, inner_w, TOGGLE_ROW_H * 2.0);
    let snippet_top = toggle_group.bottom() + 12.0;
    let snippet = build_snippet_box(
        (x, snippet_top, inner_w),
        small_size,
        &[HOOK_COMMAND],
        FontKind::Mono,
        Setting::AgentHookCommand,
        measure,
    );
    let card_h = (snippet.rect.bottom() - y) + CARD_PAD_Y;

    CardGeom {
        rect: Rect::new(x, y, card_w, card_h),
        title: header_args.title,
        badge,
        action,
        desc_lines,
        desc_top,
        toggles,
        toggle_group: Some(toggle_group),
        snippet,
    }
}

fn collect_card_parts(card: &CardGeom, parts: &mut Vec<(Rect, SettingsPart)>) {
    if let Some(action) = &card.action
        && let Some(part) = action.part
    {
        parts.push((action.rect, part));
    }
    for toggle in &card.toggles {
        parts.push((toggle.track, SettingsPart::Switch(toggle.setting)));
    }
    // 复制图标按钮和整个代码框均可点击复制，命中顺序优先匹配更具体的按钮。
    let part = SettingsPart::Action(card.snippet.setting);
    parts.push((card.snippet.copy_btn, part));
    parts.push((card.snippet.rect, part));
}

/// 绘制「连接 Agent」卡片页，并记录当前帧全部可点击区域。
pub(super) fn draw(app: &mut App, frame: &mut Frame<'_>, body: Rect) -> Option<Rect> {
    let layout = compute(app, body, &mut |font, size, text| {
        frame.measure(font, size, text)
    });
    let max_scroll = layout.max_scroll();
    app.settings.agent_content_h = layout.content_h;

    let now = Instant::now();
    let copied_setting = app
        .settings
        .copied
        .and_then(|(s, until)| (now < until).then_some(s));

    for card in &layout.cards {
        draw_card(app, frame, card, body, copied_setting);
    }

    let page = SettingsPage::Agent as u64;
    let thumb = settings_thumb(body, app.settings.scroll, max_scroll);
    let look = app.scrollbar_look(
        ScrollArea::Settings,
        page,
        app.settings.scroll,
        thumb.map(|_| body),
    );
    if let Some(thumb) = thumb {
        let color = look.color(app.palette.scrollbar, app.palette.scrollbar_active);
        frame.rounded(thumb, color, 2.0);
    }

    app.hits.agent_parts = layout.parts;
    None
}

fn draw_card(
    app: &App,
    frame: &mut Frame<'_>,
    card: &CardGeom,
    clip: Rect,
    copied_setting: Option<Setting>,
) {
    if card.rect.bottom() < clip.y || card.rect.y > clip.bottom() {
        return;
    }
    let p = app.palette;
    frame.rect_clipped(card.rect, p.editor_bg, CARD_RADIUS, clip);
    let outline = icons::rounded_outline(
        card.rect.x,
        card.rect.y,
        card.rect.w,
        card.rect.h,
        CARD_RADIUS,
    );
    frame.stroke(&outline, 1.0, p.border, clip);

    let title_y = card.rect.y + CARD_PAD_Y;
    let title_row = Rect::new(card.rect.x + CARD_PAD_X, title_y, card.rect.w, 22.0);
    let metrics = frame.metrics(FontKind::Ui, app.fonts.ui);
    let title_baseline = baseline_in(title_row, metrics.ascent, metrics.descent);
    frame.text_faux(
        FontKind::Ui,
        BOLD,
        app.fonts.ui,
        title_row.x,
        title_baseline,
        card.title,
        p.text,
        clip,
    );

    if let Some((badge, rect)) = card.badge {
        frame.rect_clipped(rect, p.group_bg, rect.h / 2.0, clip);
        let pill_outline = icons::rounded_outline(rect.x, rect.y, rect.w, rect.h, rect.h / 2.0);
        frame.stroke(&pill_outline, 1.0, p.border, clip);
        let w = frame.measure(FontKind::Ui, app.fonts.ui_small, badge);
        let x = rect.x + (rect.w - w) / 2.0;
        ui_text_small(frame, app, x, rect, badge, p.text_muted, clip);
    }

    if let Some(action) = &card.action {
        draw_header_action(app, frame, action, clip);
    }

    for (i, line) in card.desc_lines.iter().enumerate() {
        let row = Rect::new(
            card.rect.x + CARD_PAD_X,
            card.desc_top + i as f32 * SETTINGS_DESC_LINE,
            card.rect.w - CARD_PAD_X * 2.0,
            SETTINGS_DESC_LINE,
        );
        ui_text_small(frame, app, row.x, row, line, p.text_muted, clip);
    }

    if let Some(group) = card.toggle_group {
        frame.rect_clipped(group, p.group_bg, SNIPPET_RADIUS, clip);
        let sep_y = group.y + TOGGLE_ROW_H;
        frame.rect_clipped(
            Rect::new(
                group.x + SETTINGS_INSET,
                sep_y,
                (group.w - SETTINGS_INSET * 2.0).max(0.0),
                1.0,
            ),
            p.separator,
            0.0,
            clip,
        );
        for toggle in &card.toggles {
            ui_text(
                frame,
                app,
                toggle.row.x + SETTINGS_INSET,
                toggle.row,
                toggle.label,
                p.text,
                clip,
            );
            let on = if app.switch_on(toggle.setting) {
                1.0
            } else {
                0.0
            };
            let t = match app.settings.switch_slide {
                Some((setting, clock)) if setting == toggle.setting => clock.between(1.0 - on, on),
                _ => on,
            };
            super::controls::switch(frame, p, toggle.track, t, clip);
        }
    }

    draw_snippet(
        app,
        frame,
        &card.snippet,
        clip,
        copied_setting == Some(card.snippet.setting),
    );
}

fn draw_header_action(app: &App, frame: &mut Frame<'_>, action: &HeaderAction, clip: Rect) {
    let p = app.palette;
    let hovered = action
        .part
        .is_some_and(|part| app.settings.hover == Some(part));

    if action.is_link {
        if hovered {
            frame.rect_clipped(action.rect, p.hover, RADIUS_ROW, clip);
        }
        let icon_center = (
            action.rect.right() - 10.0,
            action.rect.y + action.rect.h / 2.0,
        );
        let color = if hovered { p.accent } else { p.text_muted };
        icons::external(frame, icon_center, color, clip);
        let text_w = frame.measure(FontKind::Ui, app.fonts.ui_small, action.label);
        ui_text_small(
            frame,
            app,
            icon_center.0 - 8.0 - text_w,
            action.rect,
            action.label,
            color,
            clip,
        );
        return;
    }

    if action.installed_badge {
        frame.rect_clipped(
            action.rect,
            p.git_added.alpha(0.12),
            action.rect.h / 2.0,
            clip,
        );
        let w = frame.measure(FontKind::Ui, app.fonts.ui_small, action.label);
        let x = action.rect.x + (action.rect.w - w) / 2.0;
        ui_text_small(frame, app, x, action.rect, action.label, p.git_added, clip);
        return;
    }

    if hovered {
        frame.rect_clipped(action.rect, p.hover, RADIUS_ROW, clip);
    } else {
        frame.rect_clipped(action.rect, p.editor_bg, RADIUS_ROW, clip);
    }
    let border = icons::rounded_outline(
        action.rect.x,
        action.rect.y,
        action.rect.w,
        action.rect.h,
        RADIUS_ROW,
    );
    frame.stroke(&border, 1.0, p.border, clip);
    let w = frame.measure(FontKind::Ui, app.fonts.ui_small, action.label);
    let x = action.rect.x + (action.rect.w - w) / 2.0;
    ui_text_small(frame, app, x, action.rect, action.label, p.text, clip);
}

fn draw_snippet(
    app: &App,
    frame: &mut Frame<'_>,
    snippet: &SnippetBox,
    clip: Rect,
    copied: bool,
) {
    let p = app.palette;
    let hovered = app.settings.hover == Some(SettingsPart::Action(snippet.setting));
    frame.rect_clipped(snippet.rect, p.group_bg, SNIPPET_RADIUS, clip);
    if hovered {
        frame.rect_clipped(
            snippet.rect,
            p.hover.alpha(p.hover.a * 0.45),
            SNIPPET_RADIUS,
            clip,
        );
    }

    let size = app.fonts.ui_small;
    let metrics = frame.metrics(snippet.font, size);
    let text_x = snippet.rect.x + SNIPPET_PAD_X;
    for (i, line) in snippet.lines.iter().enumerate() {
        let row = Rect::new(
            text_x,
            snippet.rect.y + SNIPPET_PAD_Y + i as f32 * SNIPPET_LINE_H,
            (snippet.copy_btn.x - 8.0 - text_x).max(0.0),
            SNIPPET_LINE_H,
        );
        let baseline = baseline_in(row, metrics.ascent, metrics.descent);
        frame.text(snippet.font, size, text_x, baseline, line, p.text, clip);
    }

    if hovered {
        frame.rect_clipped(snippet.copy_btn, p.hover, RADIUS_ROW, clip);
    }
    let icon_center = center(snippet.copy_btn);
    if copied {
        icons::done(frame, icon_center, p.git_added, clip);
    } else {
        let color = if hovered { p.text } else { p.text_muted };
        icons::copy(frame, icon_center, color, clip);
    }
}
