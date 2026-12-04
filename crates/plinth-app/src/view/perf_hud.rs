//! 右下角内置性能悬浮监控绘制：紧凑单行胶囊 + 点击展开 60 帧耗时柱状图与四阶段拆分。

use web_time::Instant;

use super::*;
use crate::app::perf_hud::PERF_HUD_CAP;
use crate::view::controls::over;

const MARGIN: f32 = 12.0;
const PILL_H: f32 = 28.0;
const CARD_W: f32 = 264.0;
const CARD_H: f32 = 108.0;

/// 在设置开启且当前未打开模态/设置浮层时绘制性能悬浮监控，返回其点击区域。
pub(super) fn draw(app: &App, frame: &mut Frame<'_>) -> Option<Rect> {
    if !app.perf_hud_enabled() {
        return None;
    }
    let win = app.layout.window;
    let bottom_y = if app.layout.status.h > 0.0 {
        app.layout.status.y
    } else {
        win.bottom()
    };
    if win.w < 180.0 || bottom_y - win.y < CARD_H + 24.0 {
        return None;
    }

    let p = &app.palette;
    let small = app.fonts.ui_small;
    let summary = app.frame.perf_hud.summary(Instant::now());
    let last_ms = summary.last.total.as_secs_f32() * 1000.0;
    let hovered = app.pointer.hover == Hover::PerfHud;
    let status_color = budget_color(p, last_ms, summary.budget_ms);

    if !app.frame.perf_hud.expanded {
        let fps_text = summary.fps.map_or_else(
            || "Idle".to_owned(),
            |fps| format!("{} fps", fps.round() as u32),
        );
        let rss_text = summary
            .rss_mb
            .map(|mb| format!(" · {} MB", mb.round() as u64))
            .unwrap_or_default();
        let text = format!("{fps_text} · {last_ms:.1} ms{rss_text}");
        let text_w = frame.measure(FontKind::Ui, small, &text);
        let width = (10.0 + 12.0 + text_w + 10.0)
            .ceil()
            .min(win.w - MARGIN * 2.0);
        let rect = Rect::new(
            win.right() - MARGIN - width,
            bottom_y - MARGIN - PILL_H,
            width,
            PILL_H,
        );

        draw_card_frame(frame, p, rect, RADIUS_BAR);
        let bg = if hovered {
            over(p.popup_bg, p.hover)
        } else {
            p.popup_bg
        };
        frame.rect_clipped(rect, bg, RADIUS_BAR, win);
        if hovered {
            frame.stroke(
                &icons::rounded_outline(
                    rect.x + 0.5,
                    rect.y + 0.5,
                    rect.w - 1.0,
                    rect.h - 1.0,
                    RADIUS_BAR,
                ),
                1.0,
                p.accent.alpha(p.accent.a * 0.55),
                win,
            );
        }
        let dot = Rect::new(rect.x + 10.0, center(rect).1 - 3.0, 6.0, 6.0);
        frame.rect_clipped(dot, status_color, 3.0, rect);
        let text_room = (rect.right() - 10.0 - (rect.x + 22.0)).max(0.0);
        let text = ellipsize(frame, &text, small, text_room);
        ui_text_small(frame, app, rect.x + 22.0, rect, &text, p.text, rect);
        return Some(rect);
    }

    let width = CARD_W.min(win.w - MARGIN * 2.0);
    let rect = Rect::new(
        win.right() - MARGIN - width,
        bottom_y - MARGIN - CARD_H,
        width,
        CARD_H,
    );
    draw_card_frame(frame, p, rect, RADIUS_CARD);
    frame.rect_clipped(rect, p.popup_bg, RADIUS_CARD, win);
    if hovered {
        frame.stroke(
            &icons::rounded_outline(
                rect.x + 0.5,
                rect.y + 0.5,
                rect.w - 1.0,
                rect.h - 1.0,
                RADIUS_CARD,
            ),
            1.0,
            p.accent.alpha(p.accent.a * 0.55),
            win,
        );
    }

    // 顶行：状态点 + 实时/目标帧率 + 最新/P95 耗时 + 内存占用。
    let header = Rect::new(rect.x + 10.0, rect.y + 8.0, (rect.w - 20.0).max(0.0), 16.0);
    let dot = Rect::new(header.x, center(header).1 - 3.0, 6.0, 6.0);
    frame.rect_clipped(dot, status_color, 3.0, rect);

    let hz = summary.target_hz.round() as u32;
    let left_label = summary.fps.map_or_else(
        || format!("Idle / {hz}Hz"),
        |fps| format!("{}/{} fps", fps.round() as u32, hz),
    );
    let rss_short = summary
        .rss_mb
        .map(|mb| format!(" · {}M", mb.round() as u64))
        .unwrap_or_default();
    let right_label = format!("{last_ms:.1} · p95 {:.1}ms{rss_short}", summary.p95_ms);
    let right_w = frame.measure(FontKind::Ui, small, &right_label);
    let left_room = (header.w - 12.0 - right_w - 8.0).max(0.0);
    let left_label = ellipsize(frame, &left_label, small, left_room);
    ui_text_small(
        frame,
        app,
        header.x + 12.0,
        header,
        &left_label,
        p.text,
        rect,
    );
    ui_text_small(
        frame,
        app,
        (header.right() - right_w).max(header.x + 12.0),
        header,
        &right_label,
        p.text_muted,
        rect,
    );

    // 中部：最近 60 帧耗时柱状图，含帧时间预算参考线。
    let chart = Rect::new(rect.x + 10.0, rect.y + 30.0, (rect.w - 20.0).max(0.0), 42.0);
    frame.rect_clipped(chart, p.hover.alpha(p.hover.a * 0.45), 4.0, rect);

    let max_ms = app
        .frame
        .perf_hud
        .samples
        .iter()
        .map(|s| s.phases.total.as_secs_f32() * 1000.0)
        .fold(0.0_f32, f32::max);
    let scale_max = (summary.budget_ms * 2.0).max(max_ms).max(1.0);
    let inner_h = (chart.h - 6.0).max(4.0);
    let budget_h = (summary.budget_ms / scale_max * inner_h).clamp(1.0, inner_h);
    let budget_y = chart.bottom() - 3.0 - budget_h;
    frame.rect_clipped(
        Rect::new(chart.x + 3.0, budget_y, (chart.w - 6.0).max(0.0), 1.0),
        p.separator,
        0.0,
        chart,
    );

    let plot_w = (chart.w - 6.0).max(0.0);
    let step = plot_w / PERF_HUD_CAP as f32;
    let bar_w = (step - 1.0).max(1.5);
    let count = app.frame.perf_hud.samples.len();
    let start_slot = PERF_HUD_CAP.saturating_sub(count);
    for (idx, sample) in app.frame.perf_hud.samples.iter().enumerate() {
        let ms = sample.phases.total.as_secs_f32() * 1000.0;
        let bar_h = (ms / scale_max * inner_h).clamp(2.0, inner_h);
        let x = chart.x + 3.0 + (start_slot + idx) as f32 * step;
        let bar = Rect::new(x, chart.bottom() - 3.0 - bar_h, bar_w, bar_h);
        let color = budget_color(p, ms, summary.budget_ms);
        frame.rect_clipped(bar, color, 1.0, chart);
    }

    // 底部：四阶段占比条与分阶段耗时图例。
    let bar_rect = Rect::new(rect.x + 10.0, rect.y + 78.0, (rect.w - 20.0).max(0.0), 5.0);
    frame.rect_clipped(bar_rect, p.hover.alpha(p.hover.a * 0.45), 2.5, rect);
    let parse_ms = summary.last.parse.as_secs_f32() * 1000.0;
    let layout_ms = summary.last.layout.as_secs_f32() * 1000.0;
    let draw_ms = summary.last.draw.as_secs_f32() * 1000.0;
    let present_ms = summary.last.present.as_secs_f32() * 1000.0;
    let phase_sum = (parse_ms + layout_ms + draw_ms + present_ms).max(0.001);
    let mut px = bar_rect.x;
    for (ms, color) in [
        (parse_ms, p.accent),
        (layout_ms, p.warning),
        (draw_ms, p.git_added),
        (present_ms, p.text_dim),
    ] {
        let seg_w = (ms / phase_sum) * bar_rect.w;
        if seg_w >= 0.5 {
            let seg = Rect::new(px, bar_rect.y, seg_w.min(bar_rect.right() - px), bar_rect.h);
            frame.rect_clipped(seg, color, 0.0, bar_rect);
            px += seg_w;
        }
    }

    let legend = Rect::new(rect.x + 10.0, rect.y + 87.0, (rect.w - 20.0).max(0.0), 14.0);
    let skip_part = if summary.skipped > 0 {
        format!(" · skip {}", summary.skipped)
    } else {
        String::new()
    };
    let legend_text = format!(
        "P {parse_ms:.1}  L {layout_ms:.1}  D {draw_ms:.1}  Pr {present_ms:.1} ms{skip_part}"
    );
    let legend_text = ellipsize(frame, &legend_text, small, legend.w);
    ui_text_small(frame, app, legend.x, legend, &legend_text, p.text_dim, rect);

    Some(rect)
}

fn budget_color(p: &Palette, ms: f32, budget_ms: f32) -> Color {
    if ms <= budget_ms {
        p.git_added
    } else if ms <= budget_ms * 1.5 {
        p.warning
    } else {
        p.error
    }
}
