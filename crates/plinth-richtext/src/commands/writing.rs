//! 写作命令与行内/块级格式化编辑方案。

use std::ops::Range;

use plinth_core::Selection;
use plinth_preview::markdown::{
    cells, format,
    paragraph::{self, Kind as ParagraphKind},
};
use ropey::Rope;

use super::EditPlan;
use crate::mapping::{LiveLeaf, is_url, line_end, line_text};

/// 统一的 Markdown 写作命令，覆盖块级样式切换、插入块结构与链接/图片生成。
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WritingCommand<'a> {
    /// 切换选中各行的段落/标题/列表/引用类型。
    Paragraph(ParagraphKind),
    /// 将选中行包裹进围栏代码块或数学公式块。
    Fenced(&'a str),
    /// 插入两列 Markdown 表格。
    Table,
    /// 将单行选区做成链接或图片；可选带入剪贴板中的网址。
    Link {
        /// 剪贴板当前文本（有效网址时自动填入）。
        clipboard_url: Option<&'a str>,
        /// 是否插入图片语法。
        image: bool,
    },
    /// 替换第 `first..=last` 行并按字节偏移设定新选区。
    ReplaceLines {
        /// 起始行号（含）。
        first: usize,
        /// 结束行号（含）。
        last: usize,
        /// 替换后的文本。
        text: &'a str,
        /// 替换后选中的字节范围（相对 `text`）。
        select: Range<usize>,
    },
    /// 在第 `line` 行下方空一行插入块，光标落于 `caret_byte`。
    InsertBelow {
        /// 基准行号。
        line: usize,
        /// 插入的块文本。
        block: &'a str,
        /// 光标相对 `block` 起点的字节偏移。
        caret_byte: usize,
    },
}

/// 按统一入口规划写作命令，产出原子 [`EditPlan`]。
pub fn plan_writing(
    rope: &Rope,
    selection: Selection,
    command: WritingCommand<'_>,
    crlf: bool,
) -> Option<EditPlan> {
    match command {
        WritingCommand::Paragraph(kind) => Some(plan_paragraph_kind(rope, selection, kind, crlf)),
        WritingCommand::Fenced(fence) => Some(plan_insert_fenced(rope, selection, fence, crlf)),
        WritingCommand::Table => Some(plan_insert_table(rope, selection, crlf)),
        WritingCommand::Link {
            clipboard_url,
            image,
        } => plan_insert_link(rope, selection, clipboard_url, image, crlf),
        WritingCommand::ReplaceLines {
            first,
            last,
            text,
            select,
        } => Some(plan_replace_lines(
            rope,
            first,
            last,
            text.to_owned(),
            select,
            crlf,
        )),
        WritingCommand::InsertBelow {
            line,
            block,
            caret_byte,
        } => Some(plan_insert_below(rope, line, block, caret_byte, crlf)),
    }
}

/// 判断当前选区是否允许执行行内格式切换（仅限单行正文或表格单个单元格内）。
pub fn inline_format_available(
    rope: &Rope,
    selection: Selection,
    live_leaf: Option<&LiveLeaf>,
) -> bool {
    let chars = rope.len_chars();
    let (a, b) = (selection.from().min(chars), selection.to().min(chars));
    let line = rope.char_to_line(a);
    if rope.char_to_line(b) != line {
        return false;
    }
    match live_leaf {
        Some(leaf) if leaf.table => {
            let start = rope.line_to_byte(line);
            let (a, b) = (rope.char_to_byte(a) - start, rope.char_to_byte(b) - start);
            let text = line_text(rope, line);
            !cells::is_delimiter(&text)
                && cells::cells(&text)
                    .into_iter()
                    .any(|c| c.segment.start <= a && b <= c.segment.end)
        }
        Some(leaf) => leaf.prose,
        None => true,
    }
}

/// 规划行内格式切换（`**`、`*`、`` ` ``、`~~`、`==`）。
pub fn plan_inline_format(
    rope: &Rope,
    selection: Selection,
    live_leaf: Option<&LiveLeaf>,
    mark: &str,
) -> Option<EditPlan> {
    if !inline_format_available(rope, selection, live_leaf) {
        return None;
    }
    let chars = rope.len_chars();
    let (from, to) = (selection.from().min(chars), selection.to().min(chars));
    let line = rope.char_to_line(from);
    if rope.char_to_line(to) != line {
        return None;
    }
    let start = rope.line_to_byte(line);
    let text = line_text(rope, line);
    let local = |c: usize| (rope.char_to_byte(c) - start).min(text.len());
    let toggled = format::toggle(&text, local(from)..local(to), mark);
    let first = rope.line_to_char(line);
    let chars_to = |s: &str, byte: usize| first + s[..byte].chars().count();
    let (a, b) = (
        chars_to(&text, toggled.range.start),
        chars_to(&text, toggled.range.end),
    );
    let edited = format!(
        "{}{}{}",
        &text[..toggled.range.start],
        toggled.text,
        &text[toggled.range.end..]
    );
    let select = Selection::new(
        chars_to(&edited, toggled.select.start),
        chars_to(&edited, toggled.select.end),
    );
    Some(EditPlan {
        replace: a..b,
        insert: toggled.text,
        selection: select,
        paste: true,
        slide: false,
    })
}

/// 计算单选区覆盖的起止行号；无选区时另返回光标在行中的字节偏移。
pub fn selected_lines(rope: &Rope, selection: Selection) -> (usize, usize, Option<usize>) {
    let chars = rope.len_chars();
    let (from, to) = (selection.from().min(chars), selection.to().min(chars));
    let first = rope.char_to_line(from);
    let mut last = rope.char_to_line(to);
    if last > first && to == rope.line_to_char(last) {
        last -= 1;
    }
    let caret = (from == to).then(|| rope.char_to_byte(from) - rope.line_to_byte(first));
    (first, last, caret)
}

/// `text` 前 `byte` 个字节在文档里占的字符数（CRLF 下每个换行多占 1 个字符）。
fn chars_in(text: &str, byte: usize, crlf: bool) -> usize {
    let head = &text[..byte];
    head.chars().count() + if crlf { head.matches('\n').count() } else { 0 }
}

/// 构造替换第 `first..=last` 行（不含末行换行符）的 [`EditPlan`]。
pub fn plan_replace_lines(
    rope: &Rope,
    first: usize,
    last: usize,
    text: String,
    select_bytes: Range<usize>,
    crlf: bool,
) -> EditPlan {
    let start = rope.line_to_char(first);
    let end = line_end(rope, last);
    let at = |byte: usize| start + chars_in(&text, byte, crlf);
    let selection = Selection::new(at(select_bytes.start), at(select_bytes.end));
    EditPlan {
        replace: start..end,
        insert: text,
        selection,
        paste: true,
        slide: false,
    }
}

/// 构造在第 `line` 行下方空一行插入块 `block` 的 [`EditPlan`]。
pub fn plan_insert_below(
    rope: &Rope,
    line: usize,
    block: &str,
    caret_byte: usize,
    crlf: bool,
) -> EditPlan {
    let text = format!("{}\n\n{block}", line_text(rope, line));
    let head = text.len() - block.len();
    plan_replace_lines(
        rope,
        line,
        line,
        text,
        head + caret_byte..head + caret_byte,
        crlf,
    )
}

/// 规划段落类型切换（标题、引用、无序/有序/任务列表、普通段落）。
pub fn plan_paragraph_kind(
    rope: &Rope,
    selection: Selection,
    kind: ParagraphKind,
    crlf: bool,
) -> EditPlan {
    let (first, last, caret) = selected_lines(rope, selection);
    let lines: Vec<String> = (first..=last).map(|l| line_text(rope, l)).collect();
    let refs: Vec<&str> = lines.iter().map(String::as_str).collect();
    let changed = paragraph::change(&refs, kind);
    let text = changed
        .iter()
        .map(|l| l.text.as_str())
        .collect::<Vec<_>>()
        .join("\n");
    let select = match caret {
        Some(at) => {
            let line = &changed[0];
            let at = if at >= line.old_start {
                at - line.old_start + line.new_start
            } else {
                line.new_start
            };
            let at = at.min(line.text.len());
            at..at
        }
        None => 0..text.len(),
    };
    plan_replace_lines(rope, first, last, text, select, crlf)
}

/// 规划插入代码块或数学公式块。
pub fn plan_insert_fenced(rope: &Rope, selection: Selection, fence: &str, crlf: bool) -> EditPlan {
    let (first, last, caret) = selected_lines(rope, selection);
    let content = (first..=last)
        .map(|l| line_text(rope, l))
        .collect::<Vec<_>>()
        .join("\n");
    if caret.is_some() && !content.trim().is_empty() {
        let (block, at) = paragraph::fenced(fence, "");
        return plan_insert_below(rope, first, &block, at, crlf);
    }
    let body = if content.trim().is_empty() {
        ""
    } else {
        &content
    };
    let (text, at) = paragraph::fenced(fence, body);
    plan_replace_lines(rope, first, last, text, at..at, crlf)
}

/// 规划插入两列 Markdown 表格。
pub fn plan_insert_table(rope: &Rope, selection: Selection, crlf: bool) -> EditPlan {
    let (first, _, _) = selected_lines(rope, selection);
    let (table, at) = paragraph::table();
    if line_text(rope, first).trim().is_empty() {
        plan_replace_lines(rope, first, first, table, at..at, crlf)
    } else {
        plan_insert_below(rope, first, &table, at, crlf)
    }
}

/// 规划插入链接或图片标记（若 `clipboard_url` 是有效网址则自动填入）。
pub fn plan_insert_link(
    rope: &Rope,
    selection: Selection,
    clipboard_url: Option<&str>,
    image: bool,
    crlf: bool,
) -> Option<EditPlan> {
    let chars = rope.len_chars();
    let (from, to) = (selection.from().min(chars), selection.to().min(chars));
    let text = rope.slice(from..to).to_string();
    if text.contains('\n') {
        return None;
    }
    let url = clipboard_url.map(str::trim).filter(|u| is_url(u));
    let (link, select) = paragraph::link(&text, url, image);
    let at = |byte: usize| from + chars_in(&link, byte, crlf);
    let selection = Selection::new(at(select.start), at(select.end));
    Some(EditPlan {
        replace: from..to,
        insert: link,
        selection,
        paste: true,
        slide: false,
    })
}
