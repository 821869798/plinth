//! 主题菜单旁的阅读样张。候选字体只进入独立的离屏渲染器。

use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use plinth_preview::image::Pixels;
use plinth_render::{FontKind, FontSet, Frame, Rect, Renderer};
use plinth_theme::{Theme, ThemeVariant};
use plinth_typeset::{Colors, Cx, Env, Memo, themed_margins};

use super::{App, RADIUS_POPUP};
use crate::app::MenuEntry;
use crate::app::{MenuCommand, PopupLevel, PopupRow};

const WIDTH: u32 = 240;
const HEIGHT: u32 = 250;
const INSET: f32 = 14.0;
const SAMPLE: &str = "# 一页手记\n\n**Read at your pace.** *缓慢阅读*，让正文留出呼吸的空间。\n\n## 字与行间\n\n> A quiet margin makes room for the next idea.\n\n`let next = page + 1;`";

pub(super) fn candidate(
    app: &App,
    level: &PopupLevel,
    entries: Option<&[MenuEntry]>,
    slot_dark: bool,
) -> (Arc<Theme>, bool) {
    let hovered = level
        .hover
        .and_then(|i| level.rows.get(i))
        .and_then(|row| match row {
            PopupRow::Item { tag, .. } => MenuEntry::command_at(entries?, *tag),
            _ => None,
        });
    let (id, dark) = match hovered {
        Some(MenuCommand::NamedTheme {
            dark,
            custom,
            index,
        }) => (
            app.theme_option(dark, custom, index).map(|(id, _)| id),
            dark,
        ),
        Some(MenuCommand::ThemeDefault) => (None, slot_dark),
        Some(MenuCommand::ThemeFollowLight) => (app.config.light_theme.as_deref(), true),
        _ => (app.configured_theme(slot_dark), slot_dark),
    };
    (app.themes.select(id, dark), dark)
}

pub(super) fn draw(
    app: &App,
    frame: &mut Frame<'_>,
    at: (f32, f32),
    (theme, dark): (Arc<Theme>, bool),
    cache: &mut Option<(Arc<Theme>, bool, Pixels)>,
) {
    if cache
        .as_ref()
        .is_none_or(|(old, night, _)| !Arc::ptr_eq(old, &theme) || *night != dark)
    {
        *cache = theme
            .variant(dark)
            .and_then(|variant| render(app, &theme, variant))
            .map(|image| (theme.clone(), dark, image));
    }
    let Some((_, _, image)) = cache else { return };
    let window = frame.bounds();
    let height = (HEIGHT as f32 + 34.0).min(window.h - 16.0);
    let y = at.1.min(window.bottom() - height - 8.0);
    let card = Rect::new(at.0, y, WIDTH as f32 + 4.0, height);
    frame.rect_clipped(card, app.palette.popup_bg, RADIUS_POPUP, window);
    let title = plinth_i18n::t!("settings-theme-preview");
    frame.text(
        FontKind::Ui,
        app.fonts.ui_small,
        card.x + 10.0,
        card.y + 19.0,
        title,
        app.palette.text_muted,
        card,
    );
    let sample = Rect::new(card.x + 2.0, card.y + 27.0, WIDTH as f32, HEIGHT as f32);
    frame.pixels_scaled(
        sample,
        image.width,
        image.height,
        &image.rgba,
        card.inset(2.0, 2.0),
    );
}

fn render(app: &App, theme: &Theme, variant: &ThemeVariant) -> Option<Pixels> {
    let p = &variant.palette;
    let style = &variant.style;
    let mut renderer =
        Renderer::offscreen(WIDTH as f32, HEIGHT as f32, 2.0, p.editor_bg, None, None).ok()?;
    let [mono, ui, body, terminal, heading, emphasis] = app.font_specs_for_theme(theme);
    renderer
        .set_fonts(
            FontSet {
                mono: &mono,
                ui: &ui,
                body: &body,
                terminal: &terminal,
                heading: &heading,
                emphasis: &emphasis,
            },
            400,
        )
        .ok()?;
    let parsed = plinth_preview::markdown::parse(SAMPLE);
    let palette = crate::theme::Palette(*p);
    let base = if app.custom_markdown_size() {
        app.config
            .markdown_font_size
            .or(style.font_size)
            .unwrap_or(plinth_config::Config::MARKDOWN_FONT_SIZE)
    } else {
        style.font_size.unwrap_or(16.0)
    };
    renderer.draw(|frame| {
        let clip = frame.bounds();
        let mut cx = Cx {
            frame,
            style,
            base,
            line_height: app.config.markdown_line_height.unwrap_or(style.line_height),
            paragraph_gap: app
                .config
                .markdown_paragraph_spacing
                .unwrap_or(style.paragraph_gap),
            letter_spacing: app.config.markdown_letter_spacing.unwrap_or_default(),
            token: &|kind| palette.token(kind),
            surface: p.editor_bg,
            accent: p.accent,
            colors: Colors::from_theme(variant),
            dark: p.dark,
            images: &HashMap::new(),
            image_path: &|_| None,
            missing_image: None,
            wanted: Vec::new(),
            memo: &mut Memo::default(),
            toggled: &HashSet::new(),
            text: String::new(),
            chars: 0,
            raw: None,
            cell: None,
            preedit: false,
            line_numbers: false,
            tall: clip.h,
            repeat: 0,
            toggles: HashMap::new(),
        };
        let mut y = INSET;
        let mut previous: Option<f32> = None;
        for block in &parsed.blocks {
            let (before, after) = themed_margins(block, cx.base, cx.paragraph_gap, false, style);
            y += previous.map_or(0.0, |margin| margin.max(before));
            let laid = cx.layout_block(
                block,
                clip.w - INSET * 2.0,
                Env {
                    color: p.text,
                    depth: 0,
                },
                None,
            );
            super::preview::markdown::draw_items(cx.frame, laid.items(), (INSET, y), clip);
            y += laid.height;
            previous = Some(after);
        }
    });
    let image = renderer.image()?;
    let rgba = image
        .pixels
        .iter()
        .flat_map(|&pixel| [(pixel >> 16) as u8, (pixel >> 8) as u8, pixel as u8, 255])
        .collect();
    Some(Pixels {
        width: image.width,
        height: image.height,
        rgba,
    })
}
