//! 编辑会话层：实时编辑状态、可见光标导航与折行归属。
//!
//! 本模块不依赖窗口系统或宿主应用，负责维护光标交互状态（[`LiveState`]）以及基于
//! 排版几何（[`Laid`]）的纯导航查询（跳过隐藏标记、折行归属、行首/行尾与上下行定位）。

use std::ops::Range;

use plinth_core::Selection;
use plinth_preview::markdown::Markdown;
use ropey::Rope;

use crate::layout::Laid;
use crate::mapping::{SourceBridge, line_end};

/// 文档快照与光标偏移的联合键：用于追踪光标跟随位置与单光标排版锚点。
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct DocCursor<D> {
    document: D,
    source: usize,
    revision: u64,
}

/// 导航与点击瞬态记忆：竖直目标横坐标、折行行尾归属与单击锚点抑制。
#[derive(Debug, Default, Clone, Copy)]
struct NavMemory {
    /// ↑↓ 移动的目标横坐标（相对内容左边）与对应字符位置。
    goal: Option<(f32, usize)>,
    /// 折行处光标位于上一显示行末尾的归属标记 `(char_pos, revision)`。
    upstream_line_end: Option<(usize, u64)>,
    /// 最近一次单击落点（原文字节偏移），用于抑制单击当帧的滚动锚定。
    pending_click_anchor: Option<usize>,
}

impl NavMemory {
    fn clear(&mut self) {
        self.goal = None;
        self.upstream_line_end = None;
        self.pending_click_anchor = None;
    }
}

/// 互斥的编辑瞬态：回车/点击文末产生的可收回空段，或表格工具修改后的版本标记。
#[derive(Debug, Default)]
enum EditTransient<D> {
    #[default]
    None,
    /// 回车或文末点击刚创建的空段，按退格时可整段收回。
    EmptyParagraph {
        document: D,
        revision: u64,
        inserted: Range<usize>,
        caret: usize,
    },
    /// 表格工具刚修改的文档版本：后台排版接手时保持页面滚动位置。
    TableEdit { document: D, revision: u64 },
}

/// 可编辑 Markdown 预览的交互与导航状态。
///
/// 收口为三组显式状态单元：
/// - `editing` + `followed` / `layout_caret`（`DocCursor`）：实时编辑态与当前帧光标/排版锚点；
/// - `nav`（`NavMemory`）：行间/折行导航与单击当帧抑制瞬态；
/// - `transient`（`EditTransient`）：互斥的空段收回与表格编辑版本瞬态。
///
/// 类型参数 `D` 为宿主文档标识（如 `plinth_editor::DocumentId`），使内核与宿主文档表解耦。
pub struct LiveState<D> {
    /// 已进入编辑态的文档（光标所在块显示原文）。
    editing: Option<D>,
    /// 上一帧跟踪的文档、光标原文位置与版本号。
    followed: Option<DocCursor<D>>,
    /// 最近一次用于单光标排版的位置，拖选和键盘扩选时继续使用。
    layout_caret: Option<DocCursor<D>>,
    /// 导航与点击瞬态记忆。
    nav: NavMemory,
    /// 互斥的编辑瞬态（空段收回 / 表格工具版本标记）。
    transient: EditTransient<D>,
}

impl<D> Default for LiveState<D> {
    fn default() -> Self {
        Self {
            editing: None,
            followed: None,
            layout_caret: None,
            nav: NavMemory::default(),
            transient: EditTransient::None,
        }
    }
}

impl<D: Copy + Eq> LiveState<D> {
    /// 切换文档时清除仅对当前文档有效的全部瞬态（跨文档零残留）。
    pub fn reset_doc(&mut self) {
        self.layout_caret = None;
        self.nav.clear();
        self.transient = EditTransient::None;
    }

    /// 离开预览模式时清除全部编辑态、跟随记录与瞬态记忆。
    pub fn leave_mode(&mut self) {
        self.editing = None;
        self.followed = None;
        self.layout_caret = None;
        self.nav.clear();
        self.transient = EditTransient::None;
    }

    /// 清除竖直移动目标列、折行行尾归属与单击锚点抑制。
    pub fn clear_navigation(&mut self) {
        self.nav.clear();
    }

    /// 结束一次编辑命令：重置目标列与单击抑制并标记当前文档进入实时编辑态。
    pub fn finish_edit(&mut self, doc: Option<D>, clear_line_end: bool) {
        self.nav.goal = None;
        self.nav.pending_click_anchor = None;
        if clear_line_end {
            self.nav.upstream_line_end = None;
        }
        self.editing = doc;
    }

    /// 记录水平/拖动移动后的折行行尾归属。
    pub fn set_line_end(&mut self, upstream: bool, pos: usize, revision: u64) {
        self.nav.upstream_line_end = upstream.then_some((pos, revision));
    }

    /// 完成行首/行尾跳转：写入折行归属、清空目标列与空段瞬态并进入编辑态。
    pub fn finish_line_end_move(
        &mut self,
        doc: Option<D>,
        wrapped: bool,
        pos: usize,
        revision: u64,
    ) {
        self.nav.upstream_line_end = wrapped.then_some((pos, revision));
        self.nav.goal = None;
        self.nav.pending_click_anchor = None;
        if matches!(self.transient, EditTransient::EmptyParagraph { .. }) {
            self.transient = EditTransient::None;
        }
        self.editing = doc;
    }

    /// 完成竖直方向移动：更新折行归属、目标横坐标、清理空段瞬态并进入编辑态。
    pub fn finish_vertical_move(
        &mut self,
        doc: Option<D>,
        upstream: bool,
        pos: usize,
        revision: u64,
        goal: f32,
    ) {
        self.nav.upstream_line_end = upstream.then_some((pos, revision));
        self.nav.goal = Some((goal, pos));
        self.nav.pending_click_anchor = None;
        if matches!(self.transient, EditTransient::EmptyParagraph { .. }) {
            self.transient = EditTransient::None;
        }
        self.editing = doc;
    }

    /// 记录单击落点与折行行尾归属，清除互斥编辑瞬态，同时标记文档进入实时编辑态。
    pub fn record_click(
        &mut self,
        doc: D,
        source: usize,
        upstream: bool,
        pos: usize,
        revision: u64,
    ) {
        self.nav.upstream_line_end = upstream.then_some((pos, revision));
        self.nav.goal = None;
        self.nav.pending_click_anchor = Some(source);
        self.transient = EditTransient::None;
        self.editing = Some(doc);
    }

    /// 清除单光标排版锚点。
    pub fn clear_layout_caret(&mut self) {
        self.layout_caret = None;
    }

    /// 记录单光标排版锚点。
    pub fn set_layout_caret(&mut self, id: D, revision: u64, at: usize) {
        self.layout_caret = Some(DocCursor {
            document: id,
            source: at,
            revision,
        });
    }

    /// 若单光标排版锚点仍属于当前文档与版本，返回其原文字节偏移。
    pub fn layout_caret_for(&self, id: D, revision: u64) -> Option<usize> {
        self.layout_caret
            .filter(|c| c.document == id && c.revision == revision)
            .map(|c| c.source)
    }

    /// 记录表格工具修改的文档版本（与空段收回瞬态互斥）。
    pub fn record_table_edit(&mut self, id: D, revision: u64) {
        self.transient = EditTransient::TableEdit {
            document: id,
            revision,
        };
    }

    /// 重排前检查是否需要保持该光标在屏幕上的位置不动，同时消费掉单次点击标记。
    pub fn allow_caret_anchor(
        &mut self,
        caret: usize,
        keyed: bool,
        source_changed: bool,
        doc: Option<(D, u64)>,
    ) -> bool {
        let clicked = self.nav.pending_click_anchor.take();
        if clicked == Some(caret) && !keyed {
            return false;
        }
        if !source_changed {
            return true;
        }
        let Some((id, revision)) = doc else {
            return false;
        };
        let is_table_edit = matches!(
            self.transient,
            EditTransient::TableEdit { document, revision: rev }
                if document == id && rev == revision
        );
        !is_table_edit
            && self.followed
                == Some(DocCursor {
                    document: id,
                    source: caret,
                    revision,
                })
    }

    /// 判断当前光标位置是否命中上一显示行末尾归属。
    pub fn is_upstream(&self, head: usize, revision: u64) -> bool {
        self.nav.upstream_line_end == Some((head, revision))
    }

    /// 计算本次竖直移动应沿用的目标横坐标。
    pub fn goal_x_for(&self, head: usize, fallback_x: f32) -> f32 {
        match self.nav.goal {
            Some((goal, at)) if at == head => goal,
            _ => fallback_x,
        }
    }

    /// 当前活动文档是否应显示实时编辑光标。
    pub fn caret_shown_for(&self, doc: Option<D>) -> bool {
        doc.is_some() && self.editing == doc
    }

    /// 显式将文档置入实时编辑态；切换文档时同步清理过期瞬态与导航记忆。
    pub fn begin_editing(&mut self, doc: Option<D>) {
        if self.editing != doc {
            self.transient = EditTransient::None;
            self.nav.clear();
        }
        self.editing = doc;
    }

    /// 排版前同步编辑态：若光标或文档版本相对上一帧发生变化，则自动进入实时编辑态。
    pub fn sync_editing(&mut self, id: D, source: usize, revision: u64) -> bool {
        let now = DocCursor {
            document: id,
            source,
            revision,
        };
        if self.followed.is_some_and(|f| f.document == id && f != now) {
            self.editing = Some(id);
        }
        self.editing == Some(id)
    }

    /// 排版后更新光标跟随记录，返回本帧是否发生了需要滚动跟随的光标移动。
    pub fn advance_followed(&mut self, current: Option<(D, usize, u64)>) -> bool {
        let Some((document, source, revision)) = current else {
            self.followed = None;
            return false;
        };
        let now = DocCursor {
            document,
            source,
            revision,
        };
        let moved = self
            .followed
            .is_some_and(|f| f.document == document && f != now);
        self.followed = Some(now);
        moved && self.editing == Some(document)
    }

    /// 编程改写源码（任务框勾选、图片缩放）后保持原有编辑态并同步光标跟踪。
    pub fn sync_after_programmatic_edit(
        &mut self,
        was_editing: bool,
        clear_editing: bool,
        current: Option<(D, usize, u64)>,
    ) {
        if !was_editing {
            if clear_editing {
                self.editing = None;
            }
            if let Some((document, source, revision)) = current {
                self.followed = Some(DocCursor {
                    document,
                    source,
                    revision,
                });
            } else if clear_editing {
                self.followed = None;
            }
        }
    }

    /// 记录刚刚由回车或文末点击创建的可编辑空段（与表格编辑瞬态互斥）。
    pub fn remember_empty(
        &mut self,
        document: D,
        revision: u64,
        inserted: Range<usize>,
        caret: usize,
    ) {
        self.transient = EditTransient::EmptyParagraph {
            document,
            revision,
            inserted,
            caret,
        };
    }

    /// 清除可编辑空段记录（输入未产生新版本时调用）。
    pub fn clear_empty(&mut self) {
        if matches!(self.transient, EditTransient::EmptyParagraph { .. }) {
            self.transient = EditTransient::None;
        }
    }

    /// 检查当前光标是否仍停留在刚插入的可编辑空段上，是则返回 `(start, end, caret)`。
    pub fn matching_empty_paragraph(
        &self,
        id: D,
        revision: u64,
        selection: Selection,
        has_cursors: bool,
    ) -> Option<(usize, usize, usize)> {
        let EditTransient::EmptyParagraph {
            document,
            revision: rev,
            inserted,
            caret,
        } = &self.transient
        else {
            return None;
        };
        if id != *document
            || revision != *rev
            || selection != Selection::point(*caret)
            || has_cursors
        {
            return None;
        }
        Some((inserted.start, inserted.end, *caret))
    }

    /// 收回空段后清除记录、重置目标列并维持编辑态。
    pub fn finish_empty_paragraph_backspace(&mut self, doc: Option<D>) {
        self.transient = EditTransient::None;
        self.nav.goal = None;
        self.editing = doc;
    }
}

/// 光标跟随时需要执行的纵向滚动指令。
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ScrollFollow {
    /// 平滑滚动到目标纵向偏移（打字机模式）。
    Glide(f32),
    /// 立即滚动到目标纵向偏移（常规视口边界跟随）。
    Jump(f32),
}

/// 计算光标位置 `(y, h)` 在当前视口 `(scroll, view)` 下的纵向跟随目标。
pub fn follow_caret_scroll(
    y: f32,
    h: f32,
    scroll: f32,
    view: f32,
    typewriter: bool,
    keyed: bool,
) -> Option<ScrollFollow> {
    if typewriter && keyed {
        let to = (y + h / 2.0 - view / 2.0).max(0.0);
        return ((to - scroll).abs() >= 1.0).then_some(ScrollFollow::Glide(to));
    }
    let margin = if keyed { h.min(view / 4.0) } else { 0.0 };
    if y - margin < scroll {
        Some(ScrollFollow::Jump(y - margin))
    } else if y + h + margin > scroll + view {
        Some(ScrollFollow::Jump(y + h + margin - view))
    } else {
        None
    }
}

/// 光标落在不显示的块标记或块间分隔行时，返回移动方向上最近的可见位置（字符偏移）。
///
/// 向后（`forward`）时取该行内容的开头；向前时优先停在上方可编辑的空行，否则取上一行文字的末尾。
pub fn visible_position(
    rope: &Rope,
    parsed: Option<&Markdown>,
    laid: Option<&Laid>,
    fresh: bool,
    pos: usize,
    forward: bool,
    body_start: usize,
) -> usize {
    let mut pos = pos.max(body_start).min(rope.len_chars());
    if fresh
        && let Some(separator) =
            parsed.and_then(|md| md.collapsed_separator_at(rope.char_to_byte(pos)))
    {
        if !forward {
            return match rope.byte_to_line(separator.start).checked_sub(1) {
                Some(above) => line_end(rope, above).max(body_start),
                None => body_start,
            };
        }
        pos = rope.byte_to_char(separator.end);
    }
    // Skip table delimiter lines (`| --- | --- |`) during horizontal navigation.
    if fresh
        && let Some(md) = parsed
        && let line = rope.char_to_line(pos)
        && let Some(leaf) = SourceBridge::new(rope, md, 0, Some(0)).leaf_at(rope.char_to_byte(pos))
        && leaf.table
        && plinth_preview::markdown::cells::is_delimiter(&crate::mapping::line_text(rope, line))
    {
        if forward {
            if line + 1 < rope.len_lines() {
                let next_line = crate::mapping::line_text(rope, line + 1);
                if let Some(first) = plinth_preview::markdown::cells::cells(&next_line).first() {
                    return rope.line_to_char(line + 1)
                        + next_line[..first.content.start].chars().count();
                }
            }
        } else if let Some(prev) = line.checked_sub(1) {
            let prev_line = crate::mapping::line_text(rope, prev);
            if let Some(last) = plinth_preview::markdown::cells::cells(&prev_line).last() {
                return rope.line_to_char(prev)
                    + prev_line[..last.content.end].chars().count();
            }
        }
    }
    let line = rope.char_to_line(pos);
    let mapped = |line| {
        fresh && laid.is_some_and(|laid| laid.blank_point(rope.line_to_byte(line)).is_some())
    };
    if mapped(line) {
        return pos;
    }
    let start = rope.line_to_char(line);
    let hidden = parsed.map_or(0, |md| {
        SourceBridge::new(rope, md, 0, fresh.then_some(0)).hidden_prefix_chars(line)
    });
    if pos - start >= hidden
        || (fresh && laid.is_some_and(|laid| laid.shows_source(rope.char_to_byte(pos))))
    {
        return pos;
    }
    if !forward {
        let visible = |l| mapped(l) || !rope.line(l).chars().all(char::is_whitespace);
        if let Some(above) = (0..line).rev().find(|&l| visible(l)) {
            return line_end(rope, above).max(body_start);
        }
    }
    start + hidden
}

/// 原文位置 `source` 位于折行处时，判断内容纵坐标 `content_y` 是否更接近上一显示行。
///
/// 折行处的位置同时是上一行的末尾和下一行的开头：在上一行的右端点击、从上方按 ↓ 移到
/// 行尾时，光标应留在上一行。
pub fn row_affinity(laid: &Laid, source: usize, content_y: f32) -> bool {
    let far = |p: Option<(f32, f32, f32)>| p.map(|(_, top, h)| (top + h / 2.0 - content_y).abs());
    let below = laid.caret_point_with_affinity(source, false);
    let above = laid.caret_point_with_affinity(source, true);
    match (far(above), far(below)) {
        (Some(a), Some(b)) => a + 0.5 < b,
        _ => false,
    }
}

/// 计算竖直方向（↑/↓ 或翻页）移动后的目标原文位置（字节偏移）与折行行尾归属。
///
/// 找不到更远的行（已在第一行或最后一行）时返回 `None`，由调用方回退到文档首尾或追加新段。
#[allow(clippy::too_many_arguments)]
pub fn vertical_move_target(
    laid: &Laid,
    area_y: f32,
    scroll: f32,
    y: f32,
    h: f32,
    goal_x: f32,
    down: bool,
    by: Option<f32>,
) -> Option<(usize, bool)> {
    let step = by.unwrap_or(h);
    let sign = if down { 1.0 } else { -1.0 };
    let height = laid.height();
    let screen_x = laid.column_bounds().0 + goal_x;
    let screen_top = area_y - scroll;
    let center = y + h / 2.0;
    let mut prev = center;
    let mut target = center + sign * step;
    loop {
        let probe = if by.is_none() {
            laid.limit_blank_step(prev, target)
        } else {
            target
        };
        if !(0.0..=height).contains(&probe) {
            return None;
        }
        let screen_y = screen_top + probe;
        let found = laid
            .source_at(area_y, scroll, screen_x, screen_y)
            .and_then(|source| {
                let upstream = row_affinity(laid, source, probe);
                let point = laid.caret_point_with_affinity(source, upstream);
                point
                    .is_none_or(|(_, row_y, _)| (row_y - y).abs() >= 0.5)
                    .then_some((source, upstream))
            });
        if found.is_some() || by.is_some() {
            return found;
        }
        if (probe - target).abs() > 0.5 && (probe - prev) * sign > 0.0 {
            prev = probe + sign * 1.0;
            continue;
        }
        if !(0.0..=height).contains(&target) {
            return None;
        }
        prev = target;
        target += sign * h / 2.0;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use plinth_preview::markdown;

    #[test]
    fn live_state_tracks_editing_empty_paragraph_and_caret_anchor() {
        let mut state: LiveState<u64> = LiveState::default();
        assert!(!state.caret_shown_for(Some(1)));

        // 首次同步不自动进入编辑态；光标或版本变化后进入编辑态。
        assert!(!state.sync_editing(1, 0, 1));
        assert!(!state.advance_followed(Some((1, 0, 1))));
        assert!(state.sync_editing(1, 5, 2));
        assert!(state.caret_shown_for(Some(1)));
        assert!(state.advance_followed(Some((1, 5, 2))));

        // 记录空段并在精确匹配时可收回。
        state.remember_empty(1, 2, 10..12, 12);
        assert_eq!(
            state.matching_empty_paragraph(1, 2, Selection::point(12), false),
            Some((10, 12, 12))
        );
        assert_eq!(
            state.matching_empty_paragraph(1, 2, Selection::point(11), false),
            None
        );
        state.finish_empty_paragraph_backspace(Some(1));
        assert_eq!(
            state.matching_empty_paragraph(1, 2, Selection::point(12), false),
            None
        );

        // 单击落点首次不锚定，随后键入移动时恢复锚定。
        state.record_click(1, 5, true, 5, 2);
        assert!(state.is_upstream(5, 2));
        assert!(!state.allow_caret_anchor(5, false, false, Some((1, 2))));
        assert!(state.allow_caret_anchor(5, false, false, Some((1, 2))));
    }

    #[test]
    fn visible_position_skips_hidden_list_marker_and_collapsed_separator() {
        let text = "第一段\n\n- 第二项\n";
        let rope = Rope::from_str(text);
        let parsed = markdown::parse(text);

        // 落在第二块 `- ` 标记内部向后移动时跳到正文开头「第」。
        let list_marker = rope.line_to_char(2) + 1;
        let second_text = rope.line_to_char(2) + 2;
        assert_eq!(
            visible_position(&rope, Some(&parsed), None, true, list_marker, true, 0),
            second_text
        );
        // 落在两块之间的折叠分隔空行上向后移动时跳到下一块正文开头。
        let sep_char = rope.line_to_char(1);
        assert_eq!(
            visible_position(&rope, Some(&parsed), None, true, sep_char, true, 0),
            second_text
        );
        // 落在两块之间的折叠分隔空行上向前移动时回到第一段行尾。
        assert_eq!(
            visible_position(&rope, Some(&parsed), None, true, sep_char, false, 0),
            line_end(&rope, 0)
        );
    }

    #[test]
    fn live_state_reset_doc_and_leave_mode_clear_all_transients() {
        let mut state: LiveState<u64> = LiveState::default();
        state.set_layout_caret(1, 3, 25);
        state.finish_vertical_move(Some(1), true, 12, 3, 160.0);
        state.remember_empty(1, 3, 10..12, 12);
        state.advance_followed(Some((1, 12, 3)));

        // reset_doc 清除跨文档一切瞬态（不漏掉 goal / upstream / layout_caret / transient）
        state.reset_doc();
        assert_eq!(state.layout_caret_for(1, 3), None);
        assert!(!state.is_upstream(12, 3));
        assert_eq!(state.goal_x_for(12, 10.0), 10.0);
        assert_eq!(
            state.matching_empty_paragraph(1, 3, Selection::point(12), false),
            None
        );

        // leave_mode 额外清除 editing 与 followed
        state.record_click(2, 8, true, 8, 4);
        state.advance_followed(Some((2, 8, 4)));
        state.leave_mode();
        assert!(!state.caret_shown_for(Some(2)));
        assert!(!state.is_upstream(8, 4));
        assert!(!state.sync_editing(2, 9, 5));
    }

    #[test]
    fn live_state_transient_mutual_exclusion_and_navigation_cleanup() {
        let mut state: LiveState<u64> = LiveState::default();
        state.remember_empty(1, 2, 10..12, 12);
        assert!(
            state
                .matching_empty_paragraph(1, 2, Selection::point(12), false)
                .is_some()
        );

        // 表格工具编辑与空段收回互斥
        state.record_table_edit(1, 2);
        assert_eq!(
            state.matching_empty_paragraph(1, 2, Selection::point(12), false),
            None
        );

        // 垂直移动或行首尾跳转自动清理过期空段
        state.remember_empty(1, 3, 14..16, 16);
        state.finish_vertical_move(Some(1), false, 20, 3, 90.0);
        assert_eq!(
            state.matching_empty_paragraph(1, 3, Selection::point(16), false),
            None
        );

        state.remember_empty(1, 4, 18..20, 20);
        state.finish_line_end_move(Some(1), true, 22, 4);
        assert_eq!(
            state.matching_empty_paragraph(1, 4, Selection::point(20), false),
            None
        );

        // 切换文档置入编辑态自动清理旧文档导航与瞬态
        state.remember_empty(1, 5, 22..24, 24);
        state.begin_editing(Some(2));
        assert_eq!(
            state.matching_empty_paragraph(1, 5, Selection::point(24), false),
            None
        );
        assert!(!state.is_upstream(22, 4));
    }

    #[test]
    fn follow_caret_scroll_handles_typewriter_and_edge_margins() {
        // 打字机模式 + 键盘移动：居中平滑滚动；已在中心 1px 内则不滚
        assert_eq!(
            follow_caret_scroll(200.0, 20.0, 0.0, 400.0, true, true),
            Some(ScrollFollow::Glide(10.0))
        );
        assert_eq!(
            follow_caret_scroll(200.0, 20.0, 10.5, 400.0, true, true),
            None
        );
        // 打字机模式 + 鼠标点击（keyed = false）：不强制居中，只做遮挡检查
        assert_eq!(
            follow_caret_scroll(200.0, 20.0, 0.0, 400.0, true, false),
            None
        );

        // 常规键盘模式：上下边缘各留一行余量（h.min(view/4)）
        assert_eq!(
            follow_caret_scroll(10.0, 20.0, 20.0, 400.0, false, true),
            Some(ScrollFollow::Jump(-10.0))
        );
        assert_eq!(
            follow_caret_scroll(390.0, 20.0, 0.0, 400.0, false, true),
            Some(ScrollFollow::Jump(30.0))
        );

        // 常规点击：余量为 0，完全在视口内返回 None，被下边缘遮挡才跳
        assert_eq!(
            follow_caret_scroll(380.0, 20.0, 0.0, 400.0, false, false),
            None
        );
        assert_eq!(
            follow_caret_scroll(390.0, 20.0, 0.0, 400.0, false, false),
            Some(ScrollFollow::Jump(10.0))
        );
    }
}
