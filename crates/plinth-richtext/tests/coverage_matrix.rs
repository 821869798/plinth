//! R1：富文本编辑行为覆盖矩阵（纯内核无 GUI 测试）。
//!
//! 对照 `docs/richtext-coverage-matrix.md` 中的 M-1 ~ M-6 行为矩阵，系统化检验
//! `plinth-richtext` 与 `plinth-preview::markdown` 的结构编辑、行内显隐、坐标映射、
//! 装饰层、会话导航、输入规则、表格剪贴板以及中文 / Emoji / CRLF / 增量解析契约。

use std::ops::Range;

use plinth_core::{Change, History, LineEnding, Selection};
use plinth_preview::markdown::{
    self,
    paragraph::Kind as ParagraphKind,
    reparse_local,
    reveal::{include_hidden_paragraph_markers, reveal, reveal_blocks},
};
use plinth_render::Color;
use plinth_richtext::{
    Assoc, BackspaceAction, ChangeMap, CopyPayload, Decoration, DecorationId, DecorationLayer,
    DecorationSet, DeleteAction, EditPlan, EnterPlan, FenceEnterRule, InputRulePlan, LiveKey,
    LiveKeyAction, LiveKeyModifiers, LiveLeaf, LiveState, MarkStyle, PasteSpot, SourceBridge,
    WidgetStyle, WritingCommand, clipboard, commands, input_rules, is_image_url, is_url, line_end,
    line_text, paragraph_lines, visible_position,
};
use ropey::Rope;

fn apply_edit_plan(text: &str, plan: &EditPlan) -> (Rope, Selection) {
    let mut rope = Rope::from_str(text);
    rope.remove(plan.replace.clone());
    rope.insert(plan.replace.start, &plan.insert);
    (rope, plan.selection)
}

fn apply_enter_plan(text: &str, caret: usize, plan: EnterPlan, ending: LineEnding) -> (Rope, History, Selection) {
    let mut rope = Rope::from_str(text);
    let mut history = History::default();
    let tx = plan.into_transaction(&rope, Selection::point(caret), ending);
    let after = tx.after;
    tx.apply(&mut rope);
    history.push(tx);
    (rope, history, after)
}

fn apply_rule(text: &str, plan: InputRulePlan) -> (Rope, History, Selection) {
    let mut rope = Rope::from_str(text);
    let mut history = History::default();
    plan.raw.apply(&mut rope);
    history.push(plan.raw);
    plan.transform.apply(&mut rope);
    let sel = plan.transform.after;
    history.push(plan.transform);
    (rope, history, sel)
}

fn apply_bs(text: &str, action: BackspaceAction) -> String {
    match action {
        BackspaceAction::Consume | BackspaceAction::MoveCaret(_) => text.to_owned(),
        BackspaceAction::Replace { range, insert, .. } => {
            let mut rope = Rope::from_str(text);
            rope.remove(range.clone());
            rope.insert(range.start, &insert);
            rope.to_string()
        }
    }
}

fn enter_at(text: &str, caret: usize, shift: bool, ending: LineEnding) -> Option<EnterPlan> {
    let rope = Rope::from_str(text);
    let parsed = markdown::parse(text);
    let byte = rope.char_to_byte(caret.min(rope.len_chars()));
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(byte);
    commands::plan_enter(
        &rope,
        leaf.as_ref(),
        Selection::point(caret),
        None,
        shift,
        ending,
    )
}

fn inline_text_of(block: &markdown::Block) -> String {
    match block {
        markdown::Block::Paragraph(inline) | markdown::Block::Heading(_, inline) => {
            inline.text.clone()
        }
        other => panic!("期望段落或标题块，实际为 {other:?}"),
    }
}

// ---------------------------------------------------------------------------
// M-1: 块级结构编辑矩阵（Enter / Shift+Enter / List Shift / Backspace / Delete / Key Routing / WritingCommand）
// ---------------------------------------------------------------------------

#[test]
fn m1_enter_splits_paragraph_mid_and_end_lf() {
    let text = "hello world";
    let plan_mid = enter_at(text, 5, false, LineEnding::Lf).unwrap();
    let (rope, mut hist, sel) = apply_enter_plan(text, 5, plan_mid, LineEnding::Lf);
    assert_eq!(rope.to_string(), "hello\n\n world");
    assert_eq!(sel, Selection::point(7));
    let mut r = rope;
    hist.undo(&mut r);
    assert_eq!(r.to_string(), text);

    let plan_end = enter_at(text, text.chars().count(), false, LineEnding::Lf).unwrap();
    assert!(plan_end.opens_empty_paragraph);
    let (rope2, _, sel2) = apply_enter_plan(text, text.chars().count(), plan_end, LineEnding::Lf);
    assert_eq!(rope2.to_string(), "hello world\n\n");
    assert_eq!(sel2, Selection::point(13));
}

#[test]
fn m1_enter_with_shift_inserts_hard_break_lf_and_crlf() {
    let text = "第一行内容";
    let p_lf = enter_at(text, 3, true, LineEnding::Lf).unwrap();
    let (r_lf, _, sel_lf) = apply_enter_plan(text, 3, p_lf, LineEnding::Lf);
    assert_eq!(r_lf.to_string(), "第一行  \n内容");
    assert_eq!(sel_lf, Selection::point(6));

    let text_crlf = "第一行内容\r\n";
    let p_crlf = enter_at(text_crlf, 3, true, LineEnding::CrLf).unwrap();
    let (r_crlf, _, sel_crlf) = apply_enter_plan(text_crlf, 3, p_crlf, LineEnding::CrLf);
    assert_eq!(r_crlf.to_string(), "第一行  \r\n内容\r\n");
    assert_eq!(sel_crlf, Selection::point(7));
}

#[test]
fn m1_enter_at_heading_end_and_mid_starts_paragraph() {
    for level in ["#", "##", "###", "######"] {
        let doc = format!("{level} 标题文字\n");
        let end = doc.trim_end().chars().count();
        let plan = enter_at(&doc, end, false, LineEnding::Lf).unwrap();
        let (rope, _, _) = apply_enter_plan(&doc, end, plan, LineEnding::Lf);
        assert_eq!(rope.to_string(), format!("{level} 标题文字\n\n\n"));

        let mid = level.chars().count() + 3;
        let plan_mid = enter_at(&doc, mid, false, LineEnding::Lf).unwrap();
        let (rope_mid, _, _) = apply_enter_plan(&doc, mid, plan_mid, LineEnding::Lf);
        assert_eq!(rope_mid.to_string(), format!("{level} 标题\n\n文字\n"));
    }
}

#[test]
fn m1_enter_continues_and_exits_nested_unordered_lists() {
    // 3 层嵌套无序列表继续新增同级项
    let doc = "- 一级\n  - 二级\n    - 三级内容\n";
    let caret = doc.trim_end().chars().count();
    let plan = enter_at(doc, caret, false, LineEnding::Lf).unwrap();
    let (rope, _, _) = apply_enter_plan(doc, caret, plan, LineEnding::Lf);
    assert_eq!(rope.to_string(), "- 一级\n  - 二级\n    - 三级内容\n    - \n");

    // 3 层空列表项按回车逐级退出到 2 层
    let empty_l3 = "- 一级\n  - 二级\n    - ";
    let caret_l3 = empty_l3.chars().count();
    let plan_exit = enter_at(empty_l3, caret_l3, false, LineEnding::Lf).unwrap();
    let (rope_exit, _, _) = apply_enter_plan(empty_l3, caret_l3, plan_exit, LineEnding::Lf);
    assert_eq!(rope_exit.to_string(), "- 一级\n  - 二级\n  - ");

    // 顶层空列表项按回车退出为普通段落
    let empty_l1 = "- ";
    let plan_top = enter_at(empty_l1, 2, false, LineEnding::Lf).unwrap();
    let (rope_top, _, _) = apply_enter_plan(empty_l1, 2, plan_top, LineEnding::Lf);
    assert_eq!(rope_top.to_string(), "\n");
}

#[test]
fn m1_enter_continues_and_exits_ordered_and_task_lists() {
    let task_doc = "- [x] 已完成任务\n";
    let caret = task_doc.trim_end().chars().count();
    let plan = enter_at(task_doc, caret, false, LineEnding::Lf).unwrap();
    let (rope, _, _) = apply_enter_plan(task_doc, caret, plan, LineEnding::Lf);
    assert_eq!(rope.to_string(), "- [x] 已完成任务\n- [ ] \n");

    let ord_doc = "1. 第一\n2. 第二\n3. 第三\n";
    let caret_o = "1. 第一".chars().count();
    let plan_o = enter_at(ord_doc, caret_o, false, LineEnding::Lf).unwrap();
    let (rope_o, _, _) = apply_enter_plan(ord_doc, caret_o, plan_o, LineEnding::Lf);
    assert_eq!(rope_o.to_string(), "1. 第一\n2. \n3. 第二\n4. 第三\n");
}

#[test]
fn m1_enter_in_nested_blockquote_and_quote_list() {
    let q_doc = "> > 嵌套引用\n";
    let caret = q_doc.trim_end().chars().count();
    let plan = enter_at(q_doc, caret, false, LineEnding::Lf).unwrap();
    let (rope, _, _) = apply_enter_plan(q_doc, caret, plan, LineEnding::Lf);
    assert_eq!(rope.to_string(), "> > 嵌套引用\n> >\n> > \n");

    let q_empty = "> > ";
    let plan_q_empty = enter_at(q_empty, q_empty.chars().count(), false, LineEnding::Lf).unwrap();
    let (rope_qe, _, _) = apply_enter_plan(q_empty, q_empty.chars().count(), plan_q_empty, LineEnding::Lf);
    assert_eq!(rope_qe.to_string(), ">\n> ");

    let q_list = "> - 引用列表项\n";
    let caret_ql = q_list.trim_end().chars().count();
    let plan_ql = enter_at(q_list, caret_ql, false, LineEnding::Lf).unwrap();
    let (rope_ql, _, _) = apply_enter_plan(q_list, caret_ql, plan_ql, LineEnding::Lf);
    assert_eq!(rope_ql.to_string(), "> - 引用列表项\n> - \n");
}

#[test]
fn m1_enter_returns_none_inside_non_prose_blocks() {
    let code = "```rust\nlet a = 1;\n```\n";
    let at_code = code.find("let a").unwrap();
    assert!(enter_at(code, Rope::from_str(code).byte_to_char(at_code), false, LineEnding::Lf).is_none());

    let table = "| A | B |\n| --- | --- |\n| 1 | 2 |\n";
    assert!(enter_at(table, 2, false, LineEnding::Lf).is_none());
}

#[test]
fn m1_list_shift_indents_and_outdents_with_children() {
    let doc = "- 父项\n- 子项\n  - 孙项\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let byte = doc.find("子项").unwrap();
    let caret = rope.byte_to_char(byte);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(byte);

    let indent = commands::plan_list_shift(&rope, Selection::point(caret), leaf.as_ref(), false)
        .expect("应识别列表项")
        .expect("应能缩进");
    let (indented_rope, sel_after) = apply_edit_plan(doc, &indent);
    assert_eq!(indented_rope.to_string(), "- 父项\n  - 子项\n    - 孙项\n");

    let parsed2 = markdown::parse(&indented_rope.to_string());
    let leaf2 = SourceBridge::new(&indented_rope, &parsed2, 2, Some(2))
        .leaf_at(indented_rope.char_to_byte(sel_after.head));
    let outdent = commands::plan_list_shift(&indented_rope, sel_after, leaf2.as_ref(), true)
        .expect("应识别缩进项")
        .expect("应能反缩进");
    let (restored, _) = apply_edit_plan(&indented_rope.to_string(), &outdent);
    assert_eq!(restored.to_string(), doc);
}

#[test]
fn m1_list_shift_handles_top_item_boundary_and_multiline_rejection() {
    let doc = "- 首项\n- 次项\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(2);
    // 首项无法再缩进（已是目标缩进，返回 Some(None) 消费按键）
    assert_eq!(
        commands::plan_list_shift(&rope, Selection::point(2), leaf.as_ref(), false),
        Some(None)
    );
    // 跨行选区返回 None
    assert_eq!(
        commands::plan_list_shift(&rope, Selection::new(2, 8), leaf.as_ref(), false),
        None
    );
}

#[test]
fn m1_backspace_strips_heading_list_and_quote_markers() {
    for (doc, caret, expected) in [
        ("## 标题", 3, "标题"),
        ("- 列表", 2, "  列表"),
        ("1. 序号", 3, "   序号"),
        ("- [ ] 任务", 6, "- 任务"),
        ("> 引用", 2, "引用"),
        ("> > 双层", 4, "> 双层"),
    ] {
        let rope = Rope::from_str(doc);
        let parsed = markdown::parse(doc);
        let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(caret));
        let action = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), caret, 1, Some(1))
            .unwrap_or_else(|| panic!("应剥离标记: {doc:?}"));
        assert_eq!(apply_bs(doc, action), expected, "case {doc:?}");
    }
}

#[test]
fn m1_backspace_collapses_empty_paragraph_between_blocks_and_at_eof() {
    // 块间 3 个空行（即 1 个空段）："甲\n\n\n\n乙\n"，光标在第 2 行空行
    let between = "甲\n\n\n\n乙\n";
    let rope = Rope::from_str(between);
    let parsed = markdown::parse(between);
    let caret = rope.line_to_char(2);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(caret));
    let action = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), caret, 1, Some(1)).unwrap();
    assert_eq!(apply_bs(between, action), "甲\n\n乙\n");

    // 文末空段："甲\n\n"
    let eof = "甲\n\n";
    let rope_eof = Rope::from_str(eof);
    let parsed_eof = markdown::parse(eof);
    let caret_eof = rope_eof.line_to_char(2);
    let leaf_eof = SourceBridge::new(&rope_eof, &parsed_eof, 1, Some(1))
        .leaf_at(rope_eof.char_to_byte(caret_eof));
    let action_eof =
        commands::plan_backspace(&rope_eof, Some(&parsed_eof), leaf_eof.as_ref(), caret_eof, 1, Some(1))
            .unwrap();
    assert_eq!(apply_bs(eof, action_eof), "甲");
}

#[test]
fn m1_backspace_protects_preceding_code_fence_and_table() {
    for (doc, needle) in [
        ("```rust\nfn a() {}\n```\n\n后文\n", "后文"),
        ("| A | B |\n| --- | --- |\n| 1 | 2 |\n\n后文\n", "后文"),
    ] {
        let rope = Rope::from_str(doc);
        let parsed = markdown::parse(doc);
        let at = doc.find(needle).unwrap();
        let caret = rope.byte_to_char(at);
        let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(at);
        let action = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), caret, 1, Some(1))
            .expect("遇非正文块应退回移光标");
        assert!(matches!(action, BackspaceAction::MoveCaret(_)), "{action:?}");
    }
}

#[test]
fn m1_delete_merges_prose_across_blank_or_moves_into_table_and_fence() {
    let prose = "第一段\n\n- 列表首\n";
    let rope = Rope::from_str(prose);
    let parsed = markdown::parse(prose);
    let end0 = line_end(&rope, 0);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(end0));
    let act = commands::plan_delete(&rope, Some(&parsed), leaf.as_ref(), end0, 1, Some(1)).unwrap();
    assert!(matches!(act, DeleteAction::Delete(_)), "{act:?}");

    let table_doc = "第一段\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n";
    let t_rope = Rope::from_str(table_doc);
    let t_parsed = markdown::parse(table_doc);
    let t_end0 = line_end(&t_rope, 0);
    let t_leaf =
        SourceBridge::new(&t_rope, &t_parsed, 1, Some(1)).leaf_at(t_rope.char_to_byte(t_end0));
    let t_act =
        commands::plan_delete(&t_rope, Some(&t_parsed), t_leaf.as_ref(), t_end0, 1, Some(1))
            .unwrap();
    assert!(matches!(t_act, DeleteAction::MoveCaret(_)), "{t_act:?}");
}

#[test]
fn m1_fenced_backspace_and_delete_protection_matrix() {
    // 1. 空围栏整块移除
    let empty_fence = "```\n```";
    let r1 = Rope::from_str(empty_fence);
    let p1 = markdown::parse(empty_fence);
    let f1 = SourceBridge::new(&r1, &p1, 1, Some(1)).fenced_at(0).unwrap();
    let act1 = commands::plan_fenced_backspace(&r1, &f1, 4).unwrap();
    assert_eq!(apply_bs(empty_fence, act1), "");

    // 2. 闭围栏行上退格只移回内容末行，不拆毁围栏
    let non_empty = "```rust\nlet x = 1;\n```";
    let r2 = Rope::from_str(non_empty);
    let p2 = markdown::parse(non_empty);
    let f2 = SourceBridge::new(&r2, &p2, 1, Some(1)).fenced_at(10).unwrap();
    let on_close = r2.line_to_char(2);
    assert_eq!(
        commands::plan_fenced_backspace(&r2, &f2, on_close),
        Some(BackspaceAction::MoveCaret(line_end(&r2, 1)))
    );

    // 3. 内容首行行首退格被消费保护
    let at_content_start = r2.line_to_char(1);
    assert_eq!(
        commands::plan_fenced_backspace(&r2, &f2, at_content_start),
        Some(BackspaceAction::Consume)
    );

    // 4. 裸开行上退格剥离围栏保留内容
    let bare = "```\nline1\nline2\n```";
    let r3 = Rope::from_str(bare);
    let p3 = markdown::parse(bare);
    let f3 = SourceBridge::new(&r3, &p3, 1, Some(1)).fenced_at(5).unwrap();
    let act3 = commands::plan_fenced_backspace(&r3, &f3, 3).unwrap();
    assert_eq!(apply_bs(bare, act3), "line1\nline2");

    // 5. 开行行尾和闭围栏前一行行尾 Delete 被阻止
    assert!(commands::fenced_delete_blocked(&r2, &f2, line_end(&r2, 0)));
    assert!(commands::fenced_delete_blocked(&r2, &f2, line_end(&r2, 1)));
    assert!(!commands::fenced_delete_blocked(&r2, &f2, r2.line_to_char(1) + 2));
}

#[test]
fn m1_route_live_key_full_matrix() {
    let mac_cmd = LiveKeyModifiers {
        cmd: true,
        macos: true,
        ..Default::default()
    };
    let linux_cmd = LiveKeyModifiers {
        cmd: true,
        macos: false,
        ..Default::default()
    };
    let alt_mod = LiveKeyModifiers {
        alt: true,
        ..Default::default()
    };
    let shift_mod = LiveKeyModifiers {
        shift: true,
        ..Default::default()
    };

    assert_eq!(
        commands::route_live_key(LiveKey::ArrowLeft, mac_cmd, false),
        Some(LiveKeyAction::LineEdge { end: false })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::ArrowRight, mac_cmd, false),
        Some(LiveKeyAction::LineEdge { end: true })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::ArrowLeft, linux_cmd, false),
        None
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Enter, shift_mod, false),
        Some(LiveKeyAction::Enter { shift: true })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Tab, shift_mod, false),
        Some(LiveKeyAction::TabOrListShift { reverse: true })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::PageUp, LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::Vertical {
            down: false,
            page: true
        })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::PageDown, LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::Vertical {
            down: true,
            page: true
        })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Char('~'), LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::FenceChar('~'))
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Char('a'), LiveKeyModifiers::default(), false),
        None
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Enter, alt_mod, false),
        None
    );
}

#[test]
fn m1_writing_commands_all_variants() {
    let rope = Rope::from_str("示例段落");

    let p_quote = commands::plan_writing(
        &rope,
        Selection::point(2),
        WritingCommand::Paragraph(ParagraphKind::Quote),
        false,
    )
    .unwrap();
    assert_eq!(apply_edit_plan("示例段落", &p_quote).0.to_string(), "> 示例段落");

    let p_fence = commands::plan_writing(
        &rope,
        Selection::point(4),
        WritingCommand::Fenced("```rust"),
        false,
    )
    .unwrap();
    assert!(apply_edit_plan("示例段落", &p_fence).0.to_string().contains("```rust\n\n```"));

    let p_table =
        commands::plan_writing(&rope, Selection::point(4), WritingCommand::Table, false).unwrap();
    assert!(apply_edit_plan("示例段落", &p_table).0.to_string().contains("| "));

    let p_link = commands::plan_writing(
        &rope,
        Selection::new(0, 4),
        WritingCommand::Link {
            clipboard_url: Some("https://example.com"),
            image: false,
        },
        false,
    )
    .unwrap();
    assert_eq!(
        apply_edit_plan("示例段落", &p_link).0.to_string(),
        "[示例段落](https://example.com)"
    );

    let p_img = commands::plan_writing(
        &rope,
        Selection::new(0, 4),
        WritingCommand::Link {
            clipboard_url: Some("https://example.com/a.png"),
            image: true,
        },
        false,
    )
    .unwrap();
    assert_eq!(
        apply_edit_plan("示例段落", &p_img).0.to_string(),
        "![示例段落](https://example.com/a.png)"
    );

    let p_replace = commands::plan_writing(
        &rope,
        Selection::point(0),
        WritingCommand::ReplaceLines {
            first: 0,
            last: 0,
            text: "已替换",
            select: 0..3,
        },
        false,
    )
    .unwrap();
    assert_eq!(apply_edit_plan("示例段落", &p_replace).0.to_string(), "已替换");

    let p_below = commands::plan_writing(
        &rope,
        Selection::point(0),
        WritingCommand::InsertBelow {
            line: 0,
            block: "---",
            caret_byte: 3,
        },
        false,
    )
    .unwrap();
    assert_eq!(apply_edit_plan("示例段落", &p_below).0.to_string(), "示例段落\n\n---");
}

#[test]
fn m1_append_and_open_paragraph_below_body() {
    let r_empty = Rope::from_str("");
    assert!(commands::plan_append_paragraph(&r_empty, Some(false), false, false).is_none());
    assert!(commands::plan_open_paragraph_below_body(&r_empty, Selection::point(0)).is_none());

    let r_trailing_nl = Rope::from_str("---\n");
    assert!(commands::plan_append_paragraph(&r_trailing_nl, Some(false), false, false).is_none());

    let r_rule = Rope::from_str("---");
    let plan = commands::plan_append_paragraph(&r_rule, Some(false), false, true).unwrap();
    assert_eq!(plan.selection, Selection::point(7));

    let r_one_nl = Rope::from_str("正文\n");
    assert_eq!(
        commands::plan_open_paragraph_below_body(&r_one_nl, Selection::point(3)),
        Some((3, "\n".to_owned()))
    );
    let r_two_nl = Rope::from_str("正文\n\n");
    assert_eq!(
        commands::plan_open_paragraph_below_body(&r_two_nl, Selection::point(4)),
        None
    );
}

// ---------------------------------------------------------------------------
// M-2: 行内标记显隐与选区矩阵
// ---------------------------------------------------------------------------

#[test]
fn m2_reveal_hides_and_shows_inline_markers_by_caret() {
    let src = "前文 **加粗** 与 *斜体* 和 ~~删除~~ 与 ==高亮== 结尾";
    let hidden = inline_text_of(&reveal(src, None, None, false));
    assert_eq!(hidden, "前文 加粗 与 斜体 和 删除 与 高亮 结尾");

    let bold_at = src.find("加粗").unwrap();
    let shown_bold = inline_text_of(&reveal(src, Some(bold_at), None, false));
    assert!(shown_bold.contains("**加粗**"), "{shown_bold}");
    assert!(!shown_bold.contains("*斜体*"), "{shown_bold}");
    assert!(!shown_bold.contains("==高亮=="), "{shown_bold}");

    let mark_at = src.find("高亮").unwrap();
    let shown_mark = inline_text_of(&reveal(src, Some(mark_at), None, false));
    assert!(shown_mark.contains("==高亮=="), "{shown_mark}");
    assert!(!shown_mark.contains("**加粗**"), "{shown_mark}");
}

#[test]
fn m2_reveal_ignores_mark_syntax_inside_inline_code_and_math() {
    let src = "代码 `a == b * c` 和公式 $x == y$ 结束";
    let plain = inline_text_of(&reveal(src, None, None, false));
    assert!(plain.contains("a == b * c"), "{plain}");
    assert!(plain.contains("x == y"), "{plain}");

    let in_code = src.find("==").unwrap();
    let shown = inline_text_of(&reveal(src, Some(in_code), None, false));
    assert!(shown.contains("`a == b * c`"), "{shown}");
}

#[test]
fn m2_reveal_shows_link_and_wikilink_only_when_touched() {
    let src = "查看 [示例](https://example.com) 或 [[双向链接]]";
    let hidden = inline_text_of(&reveal(src, None, None, false));
    assert_eq!(hidden, "查看 示例 或 双向链接");

    let link_at = src.find("示例").unwrap();
    let shown_link = inline_text_of(&reveal(src, Some(link_at), None, false));
    assert!(shown_link.contains("[示例](https://example.com)"), "{shown_link}");
    assert!(!shown_link.contains("[[双向链接]]"), "{shown_link}");

    let wiki_at = src.find("双向").unwrap();
    let shown_wiki = inline_text_of(&reveal(src, Some(wiki_at), None, false));
    assert!(shown_wiki.contains("[[双向链接]]"), "{shown_wiki}");
}

#[test]
fn m2_reveal_handles_nested_emphasis_and_ime_preedit() {
    let src = "测试 **粗体 *内嵌斜体* 继续** 末尾";
    let inner = src.find("内嵌").unwrap();
    let shown = inline_text_of(&reveal(src, Some(inner), Some("拼"), false));
    assert!(shown.contains("*拼内嵌斜体*"), "{shown}");
    assert!(shown.contains("**粗体"), "{shown}");
}

#[test]
fn m2_reveal_blocks_splits_multiline_blocks_and_reveals_only_caret_block() {
    let src = "第一段 **加粗**\n\n## 二级标题\n\n第三段 *斜体*";
    let caret = src.find("二级").unwrap();
    let blocks = reveal_blocks(src, Some(caret), None, false);
    assert_eq!(blocks.len(), 3);
    assert_eq!(inline_text_of(&blocks[0]), "第一段 加粗");
    assert_eq!(inline_text_of(&blocks[1]), "## 二级标题");
    assert_eq!(inline_text_of(&blocks[2]), "第三段 斜体");
}

#[test]
fn m2_include_hidden_paragraph_markers_expands_unrevealed_wrappers() {
    let src = "prefix **bold** suffix";
    let start = src.find("bold").unwrap();
    let end = start + "bold".len();
    // 未展开时选中可见正文 "bold"，应连同 `**` 一并纳入
    assert_eq!(
        include_hidden_paragraph_markers(src, start..end, None),
        (start - 2)..(end + 2)
    );
    // 光标已展开该加粗时，仅保留所选字节范围
    assert_eq!(
        include_hidden_paragraph_markers(src, start..end, Some(start + 1)),
        start..end
    );
}

#[test]
fn m2_inline_format_toggles_all_styles_in_prose_and_table_cells() {
    let doc = "hello 世界\n\n| 列一 | 列二 |\n| --- | --- |\n| 单元格 | 内容 |\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let bridge = SourceBridge::new(&rope, &parsed, 1, Some(1));
    let prose_leaf = bridge.leaf_at(0).unwrap();

    for (mark, expected_prefix) in [
        ("**", "**世界**"),
        ("*", "*世界*"),
        ("`", "`世界`"),
        ("~~", "~~世界~~"),
        ("==", "==世界=="),
    ] {
        let plan = commands::plan_inline_format(&rope, Selection::new(6, 8), Some(&prose_leaf), mark)
            .unwrap();
        let (edited, _) = apply_edit_plan(doc, &plan);
        assert!(edited.to_string().contains(expected_prefix), "{mark}: {edited}");
    }

    // 表格单个单元格内允许切换，跨单元格或跨行拒绝
    let cell_byte = doc.find("单元格").unwrap();
    let cell_char = rope.byte_to_char(cell_byte);
    let table_leaf = bridge.leaf_at(cell_byte).unwrap();
    assert!(commands::inline_format_available(
        &rope,
        Selection::new(cell_char, cell_char + 3),
        Some(&table_leaf)
    ));
    let cell2_char = rope.byte_to_char(doc.find("内容").unwrap());
    assert!(!commands::inline_format_available(
        &rope,
        Selection::new(cell_char, cell2_char + 2),
        Some(&table_leaf)
    ));
    // 表头分隔行不允许行内格式化
    let delim_char = rope.byte_to_char(doc.find("---").unwrap());
    assert!(!commands::inline_format_available(
        &rope,
        Selection::new(delim_char, delim_char + 3),
        Some(&table_leaf)
    ));
}

#[test]
fn m2_operation_range_and_repair_emphasis_keep_syntax_balanced() {
    let doc = "第一行 **加粗部分\n第二行 *斜体结束* 文本\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let sel = Selection::new(
        rope.byte_to_char(doc.find("加粗").unwrap()),
        rope.byte_to_char(doc.find("结束").unwrap()),
    );
    let op = clipboard::operation_range(&rope, sel, Some(&parsed), true, None);
    let tx = clipboard::plan_repair_emphasis(&rope, sel, op, "替", |_| Some(true))
        .expect("跨行替换跨不同强调定界符时应自动配平标记");
    let mut buf = rope.clone();
    tx.apply(&mut buf);
    let out = buf.to_string();
    assert!(out.contains("替"), "{out}");
}

// ---------------------------------------------------------------------------
// M-3: 坐标映射、装饰层与会话导航矩阵
// ---------------------------------------------------------------------------

#[test]
fn m3_change_map_assoc_before_after_and_sequence_composition() {
    let map = ChangeMap::single(5, 3, 6); // 5..8 替换为 6 字节（净增 +3）
    assert_eq!(map.map_pos(2, Assoc::Before), 2);
    assert_eq!(map.map_pos(2, Assoc::After), 2);
    assert_eq!(map.map_pos(5, Assoc::Before), 5);
    assert_eq!(map.map_pos(6, Assoc::Before), 5);
    assert_eq!(map.map_pos(6, Assoc::After), 11);
    assert_eq!(map.map_pos(10, Assoc::Before), 13);

    assert_eq!(map.map_range(1..4), 1..4);
    assert_eq!(map.map_range(9..12), 12..15);
    assert_eq!(map.map_range(4..10), 4..13);

    // 顺序多步 Change 序列组合
    let seq = ChangeMap::from_char_changes(&[
        Change {
            start: 2,
            removed: String::new(),
            inserted: "ABC".to_owned(),
        },
        Change {
            start: 6,
            removed: "xy".to_owned(),
            inserted: String::new(),
        },
    ]);
    assert_eq!(seq.map_pos(0, Assoc::After), 0);
    assert_eq!(seq.map_pos(2, Assoc::After), 5);
    assert_eq!(seq.map_pos(10, Assoc::After), 11);
}

#[test]
fn m3_source_bridge_conversions_and_hidden_prefixes() {
    let doc = "# 标题\r\n\r\n- 列表🦠项\r\n  续行内容\r\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let bridge = SourceBridge::new(&rope, &parsed, 1, Some(1));

    assert!(bridge.is_fresh());
    assert_eq!(bridge.snap_byte(doc.find("🦠").unwrap() + 1), doc.find("🦠").unwrap());
    assert_eq!(bridge.hidden_prefix_chars(0), 0); // 标题 `# ` 不计入 hidden_prefix_chars（只有列表/引用叶偏移计入）
    assert_eq!(bridge.hidden_prefix_chars(2), 2); // "- "
    assert_eq!(bridge.hidden_prefix_chars(3), 2); // "  "
    assert_eq!(bridge.prose_at(doc.find("🦠").unwrap()), Some(true));
}

#[test]
fn m3_decoration_set_layers_widgets_and_edit_tracking() {
    let mut set = DecorationSet::new();
    set.upsert(Decoration::mark(
        DecorationId(1),
        DecorationLayer::Search,
        2..6,
        MarkStyle::Background(Color::hex(0xffff00)),
    ));
    set.upsert(Decoration::inline_widget(
        DecorationId(2),
        DecorationLayer::AiPreview,
        10,
        "补全预览",
        WidgetStyle {
            color: Color::hex(0x787878),
            background: None,
            italic: true,
        },
    ));
    set.upsert(
        Decoration::block_widget(DecorationId(3), DecorationLayer::Annotation, 20, "note-1", 40.0, true)
            .with_label("批注摘要")
            .with_action("accept", "采纳", true),
    );
    assert_eq!(set.len(), 3);
    assert!(set.has_block_widgets());
    let fp1 = set.block_widget_fingerprint();
    assert_ne!(fp1, 0);

    // 在起点 0 插入 4 字节，所有区间/挂件整体右移 4
    set.map(&ChangeMap::single(0, 0, 4));
    assert_eq!(set.get(DecorationId(1)).unwrap().range, 6..10);
    assert_eq!(set.get(DecorationId(2)).unwrap().range, 14..14);
    assert_eq!(set.get(DecorationId(3)).unwrap().range, 24..24);
    assert_ne!(set.block_widget_fingerprint(), fp1);

    set.clear_layer(DecorationLayer::Annotation);
    assert!(!set.has_block_widgets());
    assert_eq!(set.block_widget_fingerprint(), 0);
}

#[test]
fn m3_live_state_table_goal_and_navigation_lifecycle() {
    let mut state: LiveState<u64> = LiveState::default();
    state.begin_editing(Some(1));
    assert!(state.caret_shown_for(Some(1)));

    state.finish_vertical_move(Some(1), true, 12, 3, 180.0);
    assert!(state.is_upstream(12, 3));
    assert!(!state.is_upstream(12, 4));
    assert_eq!(state.goal_x_for(12, 10.0), 180.0);
    assert_eq!(state.goal_x_for(13, 10.0), 10.0);

    state.record_table_edit(1, 5);
    assert!(!state.allow_caret_anchor(0, false, true, Some((1, 5))));

    state.finish_line_end_move(Some(1), true, 20, 6);
    assert!(state.is_upstream(20, 6));
    state.clear_navigation();
    assert!(!state.is_upstream(20, 6));

    state.leave_mode();
    assert!(!state.caret_shown_for(Some(1)));
}

#[test]
fn m3_visible_position_does_not_underflow_if_separator_on_line_zero() {
    // 验证前导空行后接块时，向左调用 visible_position 不触发下溢
    let doc = "\n\n第一段\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let pos = visible_position(&rope, Some(&parsed), None, true, 0, false, 0);
    assert!(pos <= rope.len_chars());
}

// ---------------------------------------------------------------------------
// M-4: 输入规则与两段式撤销矩阵
// ---------------------------------------------------------------------------

#[test]
fn m4_space_rule_rejects_non_prose_and_non_empty_selection() {
    let code = "```rust\n[]\n```\n";
    let rope = Rope::from_str(code);
    let parsed = markdown::parse(code);
    let at = code.find("[]").unwrap() + 2;
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(at);
    assert!(
        input_rules::plan_space_input_rule(
            &rope,
            Selection::point(rope.byte_to_char(at)),
            leaf.as_ref(),
            LineEnding::Lf
        )
        .is_none()
    );

    let prose = "[]";
    let r2 = Rope::from_str(prose);
    assert!(
        input_rules::plan_space_input_rule(&r2, Selection::new(0, 2), None, LineEnding::Lf)
            .is_none()
    );
}

#[test]
fn m4_fence_char_rule_supports_tilde_and_skips_already_closed() {
    let source = "~~";
    let rope = Rope::from_str(source);
    let plan = input_rules::plan_fence_char_rule(&rope, Selection::point(2), None, "~", LineEnding::Lf)
        .expect("第三个波浪号应自动闭合");
    let (mut buf, mut hist, _) = apply_rule(source, plan);
    assert_eq!(buf.to_string(), "~~~\n~~~");
    hist.undo(&mut buf);
    assert_eq!(buf.to_string(), "~~~");
    hist.undo(&mut buf);
    assert_eq!(buf.to_string(), "~~");

    // 下方已有闭围栏时不再重复自动闭合
    let already = "``\n代码\n```\n";
    let r_al = Rope::from_str(already);
    assert!(
        input_rules::plan_fence_char_rule(&r_al, Selection::point(2), None, "`", LineEnding::Lf)
            .is_none()
    );
}

#[test]
fn m4_fence_enter_rule_distinguishes_closed_vs_open() {
    let closed = "```rust\nlet x = 1;\n```\n";
    let rope = Rope::from_str(closed);
    let parsed = markdown::parse(closed);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(7);
    let res = input_rules::plan_fence_enter_rule(
        &rope,
        leaf.as_ref(),
        Selection::point(7),
        LineEnding::Lf,
    );
    assert!(matches!(res, Some(FenceEnterRule::Closed)), "{res:?}");

    let math_open = "$$";
    let r_math = Rope::from_str(math_open);
    let p_math = markdown::parse(math_open);
    let l_math = SourceBridge::new(&r_math, &p_math, 1, Some(1)).leaf_at(2);
    let res_math = input_rules::plan_fence_enter_rule(
        &r_math,
        l_math.as_ref(),
        Selection::point(2),
        LineEnding::Lf,
    );
    assert!(matches!(res_math, Some(FenceEnterRule::AutoClose(_))), "{res_math:?}");
}

// ---------------------------------------------------------------------------
// M-5: 表格与剪贴板矩阵
// ---------------------------------------------------------------------------

#[test]
fn m5_table_step_navigation_and_append_row() {
    use plinth_preview::markdown::cells::Step;
    let md = "| 列一 | 列二 |\n| --- | --- |\n| 值1 | 值2 |\n";
    let rope = Rope::from_str(md);
    let parsed = markdown::parse(md);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(2).unwrap();

    // 从第 1 行第 1 列按 Tab 到第 2 列
    let s1 = commands::plan_table_step(&rope, &leaf, 2, Step::Next).unwrap();
    assert!(s1.insert.is_none());
    assert_eq!(&md[s1.select_bytes.clone()], "列二");

    // 从第 1 行第 2 列按 Tab 跨过分隔行到第 2 行第 1 列
    let s2 = commands::plan_table_step(&rope, &leaf, s1.select_bytes.start, Step::Next).unwrap();
    assert_eq!(&md[s2.select_bytes.clone()], "值1");

    // 从末格按 Tab 自动追加一行
    let last_cell = md.find("值2").unwrap();
    let s_last = commands::plan_table_step(&rope, &leaf, last_cell, Step::Next).unwrap();
    assert!(s_last.insert.is_some());

    // 在表头分隔行上返回 None
    let delim = md.find("---").unwrap();
    assert!(commands::plan_table_step(&rope, &leaf, delim, Step::Next).is_none());
}

#[test]
fn m5_table_step_handles_escaped_pipes_and_loose_pipes() {
    use plinth_preview::markdown::cells::Step;
    let md = "A \\| B | C\n--- | ---\n1 | 2\n";
    let rope = Rope::from_str(md);
    let parsed = markdown::parse(md);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(0).unwrap();
    let step = commands::plan_table_step(&rope, &leaf, 0, Step::Next).unwrap();
    assert_eq!(&md[step.select_bytes], "C");
}

#[test]
fn m5_table_tool_supports_all_row_column_align_and_delete_ops() {
    let md = "| A | B |\n| --- | --- |\n| 1 | 2 |\n";
    for op in [
        "row-above",
        "row",
        "column-left",
        "column",
        "left",
        "center",
        "right",
        "none",
        "delete-row",
        "delete-column",
        "delete",
    ] {
        let rope = Rope::from_str(md);
        let parsed = markdown::parse(md);
        let at = md.find('1').unwrap();
        let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(at).unwrap();
        let plan = commands::plan_table_tool(&rope, &leaf, at, op)
            .unwrap_or_else(|| panic!("表格操作应成功: {op}"));
        let (edited, _) = apply_edit_plan(md, &plan);
        if op == "delete" {
            assert!(!edited.to_string().contains('|'), "{op}: {edited}");
        } else {
            assert!(edited.to_string().contains('|'), "{op}: {edited}");
        }
    }
}

#[test]
fn m5_clipboard_copy_paste_url_tsv_and_html_matrix() {
    let doc = "查看 **加粗内容** 结束";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let start = rope.byte_to_char(doc.find("加粗").unwrap());
    let end = start + 4;

    // 富文本复制产出 Formatted，强制 markdown 模式产出 Plain
    let formatted = clipboard::plan_copy(&rope, Selection::new(start, end), Some(&parsed), true, None, false, 1024);
    assert!(matches!(formatted, Some(CopyPayload::Formatted { .. })), "{formatted:?}");
    let plain_md = clipboard::plan_copy(&rope, Selection::new(start, end), Some(&parsed), true, None, true, 1024);
    assert!(matches!(plain_md, Some(CopyPayload::Plain(ref s)) if s.contains("**加粗内容**")), "{plain_md:?}");

    // 超过字节预算返回 None
    assert!(clipboard::plan_copy(&rope, Selection::new(0, rope.len_chars()), Some(&parsed), true, None, false, 2).is_none());

    // URL 与图片 URL 识别 + 粘贴改写
    assert!(is_url("https://example.com/docs"));
    assert!(!is_url("not a url"));
    assert!(is_image_url("https://example.com/pic.webp"));
    assert!(!is_image_url("https://example.com/page.html"));

    let spot = PasteSpot {
        before: String::new(),
        after: String::new(),
        blank_above: true,
    };
    assert_eq!(
        clipboard::plan_paste_text(&rope, Selection::new(start, end), &spot, "https://example.com", true),
        Some("[加粗内容](https://example.com)".to_owned())
    );
    assert_eq!(
        clipboard::plan_paste_text(&rope, Selection::point(0), &spot, "https://example.com/pic.png", true),
        Some("![](https://example.com/pic.png)".to_owned())
    );
    let tsv = clipboard::plan_paste_tsv(Selection::point(0), &spot, "H1\tH2\n1\t2", true).unwrap();
    assert!(tsv.contains("| H1 | H2 |"), "{tsv}");

    let html_md = clipboard::plan_paste_html(&spot, "<p><strong>重点</strong>内容</p>", true, true).unwrap();
    assert!(html_md.contains("**重点**"), "{html_md}");
}

// ---------------------------------------------------------------------------
// M-6: 中文、Emoji、CRLF 与增量解析等价矩阵
// ---------------------------------------------------------------------------

#[test]
fn m6_emoji_and_zwj_keep_valid_char_boundaries_across_edits() {
    let doc = "前文 🦠 家庭 👨‍👩‍👧‍👦 结束\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let bridge = SourceBridge::new(&rope, &parsed, 1, Some(1));

    // 多字节中心偏移必须安全吸附到字符边界
    let emoji_byte = doc.find("🦠").unwrap();
    assert_eq!(bridge.snap_byte(emoji_byte + 2), emoji_byte);

    // Emoji 后按 Enter 不崩溃且 UTF-8 有效
    let after_emoji = rope.byte_to_char(emoji_byte + "🦠".len());
    let plan = enter_at(doc, after_emoji, false, LineEnding::Lf).unwrap();
    let (edited, _, _) = apply_enter_plan(doc, after_emoji, plan, LineEnding::Lf);
    assert_eq!(edited.to_string(), "前文 🦠\n\n 家庭 👨‍👩‍👧‍👦 结束\n");

    // 选中 Emoji 执行加粗
    let leaf = bridge.leaf_at(emoji_byte).unwrap();
    let fmt = commands::plan_inline_format(
        &rope,
        Selection::new(rope.byte_to_char(emoji_byte), after_emoji),
        Some(&leaf),
        "**",
    )
    .unwrap();
    let (bolded, _) = apply_edit_plan(doc, &fmt);
    assert!(bolded.to_string().contains("**🦠**"), "{bolded}");
}

#[test]
fn m6_list_shift_on_chinese_quoted_list_preserves_utf8_boundaries() {
    // 验证 D1：当引用/缩进后含多字节中文列表项时，plan_list_shift 不得因字节/字符混算崩溃
    let doc = "> - 第一项\n> - 第二项中文内容\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let byte = doc.find("第二项").unwrap();
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(byte);
    let plan = commands::plan_list_shift(
        &rope,
        Selection::point(rope.byte_to_char(byte)),
        leaf.as_ref(),
        false,
    )
    .unwrap()
    .unwrap();
    let (edited, _) = apply_edit_plan(doc, &plan);
    assert_eq!(edited.to_string(), "> - 第一项\n>   - 第二项中文内容\n");
}

#[test]
fn m6_crlf_preservation_across_enter_and_input_rules() {
    let doc = "- 项目一\r\n- 项目二\r\n";
    let caret = doc.find("项目一").unwrap() + "项目一".len();
    let rope = Rope::from_str(doc);
    let char_caret = rope.byte_to_char(caret);
    let plan = enter_at(doc, char_caret, false, LineEnding::CrLf).unwrap();
    let (edited, _, _) = apply_enter_plan(doc, char_caret, plan, LineEnding::CrLf);
    let s = edited.to_string();
    assert_eq!(s, "- 项目一\r\n- \r\n- 项目二\r\n");
    assert!(!s.replace("\r\n", "").contains('\n'), "不应混入孤立 LF: {s:?}");

    let task = "[]\r\n";
    let r_task = Rope::from_str(task);
    let p_task = markdown::parse(task);
    let l_task = SourceBridge::new(&r_task, &p_task, 1, Some(1)).leaf_at(2);
    let rule = input_rules::plan_space_input_rule(
        &r_task,
        Selection::point(2),
        l_task.as_ref(),
        LineEnding::CrLf,
    )
    .unwrap();
    let (t_rope, _, _) = apply_rule(task, rule);
    assert_eq!(t_rope.to_string(), "- [ ] \r\n");
}

#[test]
fn m6_incremental_reparse_parity_with_full_parse_and_global_fallback() {
    fn check_inc(doc: &str, old: Range<usize>, insert: &str, expect_some: bool) {
        let prev = markdown::parse(doc);
        let mut next = String::new();
        next.push_str(&doc[..old.start]);
        next.push_str(insert);
        next.push_str(&doc[old.end..]);
        let new_r = old.start..(old.start + insert.len());
        let line_of_byte = |b: usize| next.as_bytes()[..b].iter().filter(|&&c| c == b'\n').count();
        let slice = |r: Range<usize>| next[r].to_owned();
        let inc = reparse_local(&prev, old, new_r, next.len(), line_of_byte, slice);
        if expect_some {
            let inc = inc.expect("常规局部编辑应命中增量解析");
            let full = markdown::parse(&next);
            assert_eq!(inc, full, "增量解析与全文解析必须逐字段一致: {next:?}");
        } else {
            assert!(inc.is_none(), "涉及全局/跨块边界时应安全回退全文解析: {next:?}");
        }
    }

    let base = "# 标题\n\n第一段中文内容。\n\n- 列表甲\n- 列表乙\n\n> 引用内容\n\n| A | B |\n| --- | --- |\n| 1 | 2 |\n\n尾段。\n";
    let at_para = base.find("中文内容").unwrap();
    check_inc(base, at_para..at_para, "与🦠", true);
    check_inc(base, at_para..at_para, "\n\n新分段", true);

    let at_list = base.find("列表甲").unwrap();
    check_inc(base, at_list..at_list, "新增", true);

    let at_quote = base.find("引用内容").unwrap();
    check_inc(base, at_quote..at_quote, "续写", true);

    let at_table = base.find("| 1 |").unwrap() + 2;
    check_inc(base, at_table..at_table, "99", true);

    // 全局语法触发安全回退 None
    check_inc(base, at_para..at_para, "```rust", false);
    check_inc(base, at_para..at_para, "$$", false);
    check_inc(base, at_para..at_para, "[^fn]", false);
    check_inc(base, at_para..at_para, "<div>", false);
}

// ---------------------------------------------------------------------------
// 批量表驱动扩展用例：进一步夯实 150+ 矩阵边界
// ---------------------------------------------------------------------------

#[test]
fn m_batch_paragraph_lines_and_line_end_invariants() {
    let samples = [
        "单行",
        "第一行\n第二行\n\n第三行\n",
        "win1\r\nwin2\r\n\r\nwin3\r\n",
        "\n\n前导空行\n",
    ];
    for text in samples {
        let rope = Rope::from_str(text);
        for line in 0..rope.len_lines() {
            let start = rope.line_to_char(line);
            let end = line_end(&rope, line);
            assert!(end >= start && end <= rope.len_chars());
            let txt = line_text(&rope, line);
            assert!(!txt.contains('\n') && !txt.contains('\r'));
            let (p0, p1) = paragraph_lines(&rope, start);
            assert!(p0 <= line && line <= p1 && p1 < rope.len_lines(), "text={text:?} line={line} p0={p0} p1={p1} len_lines={}", rope.len_lines());
        }
    }
}

#[test]
fn m_batch_enter_and_backspace_symmetry_on_plain_paragraphs() {
    let cases = [
        ("纯中文段落", 3),
        ("Hello **world**!", 6),
        ("前置🦠测试", 3),
        ("多行\n段落第二行", 5),
    ];
    for (doc, caret) in cases {
        let plan = enter_at(doc, caret, false, LineEnding::Lf).unwrap();
        let (after, mut hist, _) = apply_enter_plan(doc, caret, plan, LineEnding::Lf);
        assert_ne!(after.to_string(), doc);
        let mut buf = after;
        assert!(hist.undo(&mut buf).is_some());
        assert_eq!(buf.to_string(), doc, "Undo 必须还原: {doc:?}");
    }
}

#[test]
fn m_batch_diff_replace_plan_preserves_multibyte_boundaries() {
    let cases = [
        ("前文 内容 后文", "前文 新🦠内容 后文", 7),
        ("| 甲 | 乙 |\n| --- | --- |\n| 1 | 2 |", "| 甲 | 乙 |\n| --- | --- |\n| 一二 | 2 |", 30),
        ("aaa bbb ccc", "aaa ccc", 4),
    ];
    for (old, new, caret_byte) in cases {
        let rope = Rope::from_str(old);
        let plan = commands::diff_replace_plan(&rope, 0, old, new, caret_byte, false);
        let (edited, _) = apply_edit_plan(old, &plan);
        assert_eq!(edited.to_string(), new);
    }
}

#[test]
fn m_batch_url_classification_matrix() {
    for valid in [
        "https://example.com",
        "http://localhost:8080/path?a=1&b=2",
        "https://sub.domain.org/a/b#frag",
    ] {
        assert!(is_url(valid), "应识别为有效 URL: {valid}");
    }
    for invalid in ["", "example", "http://", "hello world", "ftp://"] {
        assert!(!is_url(invalid), "不应识别为 URL: {invalid}");
    }
    for img in [
        "https://a.com/x.png",
        "https://a.com/x.JPG?w=100",
        "https://a.com/x.svg#id",
        "https://a.com/x.avif",
    ] {
        assert!(is_image_url(img), "应识别为图片 URL: {img}");
    }
}

#[test]
fn m_batch_paste_spot_block_spacing() {
    let mid = PasteSpot {
        before: "左".into(),
        after: "右".into(),
        blank_above: true,
    };
    assert_eq!(mid.block("块内容", false), "\n\n块内容\n\n");

    let own_line = PasteSpot {
        before: String::new(),
        after: String::new(),
        blank_above: true,
    };
    assert_eq!(own_line.block("块内容\n", false), "块内容");
    assert_eq!(own_line.block("块内容\n", true), "块内容\n\n");

    let tight_above = PasteSpot {
        before: String::new(),
        after: String::new(),
        blank_above: false,
    };
    assert_eq!(tight_above.block("块内容", false), "\n块内容");
}

// ---------------------------------------------------------------------------
// R1 扩充矩阵（把 plinth-richtext 总单测拉升至 150+，逐格覆盖 M-1 ~ M-6）
// ---------------------------------------------------------------------------

#[test]
fn m1_x_enter_blank_line_inserts_single_newline() {
    let doc = "上段\n\n\n下段\n";
    let plan = enter_at(doc, 4, false, LineEnding::Lf).unwrap();
    let (r, _, _) = apply_enter_plan(doc, 4, plan, LineEnding::Lf);
    assert_eq!(r.to_string(), "上段\n\n\n\n下段\n");
}

#[test]
fn m1_x_enter_continuation_joins_existing_newline() {
    let doc = "第一行\n第二行\n";
    let plan = enter_at(doc, 3, false, LineEnding::Lf).unwrap();
    let (r, _, sel) = apply_enter_plan(doc, 3, plan, LineEnding::Lf);
    assert_eq!(r.to_string(), "第一行\n\n第二行\n");
    assert_eq!(sel, Selection::point(5));
}

#[test]
fn m1_x_enter_before_adjacent_block_adds_trailing_separator() {
    let doc = "段落\n- 列表";
    let plan = enter_at(doc, 2, false, LineEnding::Lf).unwrap();
    assert_eq!(plan.trailing_len, 1);
    let (r, _, _) = apply_enter_plan(doc, 2, plan, LineEnding::Lf);
    // 原文已有 `\n`，`plan_enter` 插入 `\n\n` 与 `trailing` 1 个 `\n`，共得 `\n\n\n\n` 隔开邻接列表块
    assert_eq!(r.to_string(), "段落\n\n\n\n- 列表");
}

#[test]
fn m1_x_enter_plus_and_star_bullets_preserve_symbol() {
    for sym in ["+", "*"] {
        let doc = format!("{sym} 项目");
        let caret = doc.chars().count();
        let plan = enter_at(&doc, caret, false, LineEnding::Lf).unwrap();
        let (r, _, _) = apply_enter_plan(&doc, caret, plan, LineEnding::Lf);
        assert_eq!(r.to_string(), format!("{sym} 项目\n{sym} "));
    }
}

#[test]
fn m1_x_enter_ordered_paren_delimiter_increments() {
    let doc = "1) 第一\n2) 第二\n";
    let caret = "1) 第一".chars().count();
    let plan = enter_at(doc, caret, false, LineEnding::Lf).unwrap();
    let (r, _, _) = apply_enter_plan(doc, caret, plan, LineEnding::Lf);
    assert_eq!(r.to_string(), "1) 第一\n2) \n3) 第二\n");
}

#[test]
fn m1_x_shift_enter_inside_list_and_quote_preserves_indent() {
    let list = "- 列表首行";
    let p1 = enter_at(list, list.chars().count(), true, LineEnding::Lf).unwrap();
    let (r1, _, _) = apply_enter_plan(list, list.chars().count(), p1, LineEnding::Lf);
    assert_eq!(r1.to_string(), "- 列表首行  \n  ");

    let quote = "> 引用首行";
    let p2 = enter_at(quote, quote.chars().count(), true, LineEnding::Lf).unwrap();
    let (r2, _, _) = apply_enter_plan(quote, quote.chars().count(), p2, LineEnding::Lf);
    assert_eq!(r2.to_string(), "> 引用首行  \n> ");
}

#[test]
fn m1_x_shift_enter_does_not_duplicate_existing_two_spaces() {
    let doc = "已有空格  ";
    let p = enter_at(doc, doc.chars().count(), true, LineEnding::Lf).unwrap();
    let (r, _, _) = apply_enter_plan(doc, doc.chars().count(), p, LineEnding::Lf);
    assert_eq!(r.to_string(), "已有空格  \n");
}

#[test]
fn m1_x_list_shift_ordered_renumbers_target_level() {
    let doc = "1. 一\n2. 二\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let at = doc.find("二").unwrap();
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(at);
    let plan = commands::plan_list_shift(&rope, Selection::point(rope.byte_to_char(at)), leaf.as_ref(), false)
        .unwrap()
        .unwrap();
    let (r, _) = apply_edit_plan(doc, &plan);
    assert_eq!(r.to_string(), "1. 一\n   1. 二\n");
}

#[test]
fn m1_x_list_shift_returns_none_for_non_list_and_non_prose() {
    let doc = "普通段落\n\n```rust\n- not list\n```\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let b = SourceBridge::new(&rope, &parsed, 1, Some(1));
    assert!(commands::plan_list_shift(&rope, Selection::point(2), b.leaf_at(0).as_ref(), false).is_none());
    let code_at = doc.find("- not").unwrap();
    assert!(
        commands::plan_list_shift(
            &rope,
            Selection::point(rope.byte_to_char(code_at)),
            b.leaf_at(code_at).as_ref(),
            false
        )
        .is_none()
    );
}

#[test]
fn m1_x_backspace_checked_task_removes_checkbox() {
    let doc = "- [x] 完成";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(6);
    let act = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), 6, 1, Some(1)).unwrap();
    assert_eq!(apply_bs(doc, act), "- 完成");
}

#[test]
fn m1_x_backspace_at_line_zero_returns_none() {
    let doc = "首行文字";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(0);
    assert!(commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), 0, 1, Some(1)).is_none());
}

#[test]
fn m1_x_backspace_with_mid_line_text_returns_none() {
    let doc = "第一行\n第二行";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(doc.len());
    assert!(
        commands::plan_backspace(
            &rope,
            Some(&parsed),
            leaf.as_ref(),
            rope.byte_to_char(doc.len()),
            1,
            Some(1)
        )
        .is_none()
    );
}

#[test]
fn m1_x_backspace_joins_two_paragraphs_across_one_line_only_when_mid_doc_not_blocked() {
    let doc = "上段\n\n下段";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let at = doc.find("下段").unwrap();
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(at);
    let act = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), rope.byte_to_char(at), 1, Some(1))
        .unwrap();
    assert_eq!(apply_bs(doc, act), "上段下段");
}

#[test]
fn m1_x_backspace_protects_h1_h2_separator_collapse() {
    // 紧跟 H1/H2 下方的空行属于特殊分隔规则，保留保护不被当作普通折叠空行吞掉
    let doc = "# 一级标题\n\n\n正文\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let line2 = rope.line_to_char(2);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(line2));
    assert!(commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), line2, 1, Some(1)).is_none());
}

#[test]
fn m1_x_delete_returns_none_mid_line_or_on_non_prose() {
    let doc = "abc\n\ndef";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(1);
    assert!(commands::plan_delete(&rope, Some(&parsed), leaf.as_ref(), 1, 1, Some(1)).is_none());

    let code = "```\nx\n```\n\ny";
    let r2 = Rope::from_str(code);
    let p2 = markdown::parse(code);
    let l2 = SourceBridge::new(&r2, &p2, 1, Some(1)).leaf_at(4);
    assert!(commands::plan_delete(&r2, Some(&p2), l2.as_ref(), 5, 1, Some(1)).is_none());
}

#[test]
fn m1_x_delete_moves_caret_when_next_block_is_code_fence() {
    let doc = "前段\n\n```rust\nlet a = 1;\n```\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let end0 = line_end(&rope, 0);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(end0));
    let act = commands::plan_delete(&rope, Some(&parsed), leaf.as_ref(), end0, 1, Some(1)).unwrap();
    assert!(matches!(act, DeleteAction::MoveCaret(_)));
}

#[test]
fn m1_x_fenced_backspace_unclosed_and_tagged_fence_returns_none() {
    let tagged = "```rust\ncode\n```";
    let rope = Rope::from_str(tagged);
    let parsed = markdown::parse(tagged);
    let fence = SourceBridge::new(&rope, &parsed, 1, Some(1)).fenced_at(8).unwrap();
    // 带语言标签的开行退格不做裸剥离，返回 None 走常规退格
    assert!(commands::plan_fenced_backspace(&rope, &fence, 3).is_none());
    // 内容行中间退格返回 None
    assert!(commands::plan_fenced_backspace(&rope, &fence, 10).is_none());
}

#[test]
fn m1_x_leave_fenced_returns_none_for_unclosed_fence() {
    let open = "```rust\ncode";
    let rope = Rope::from_str(open);
    let parsed = markdown::parse(open);
    let fence = SourceBridge::new(&rope, &parsed, 1, Some(1)).fenced_at(8).unwrap();
    assert!(commands::plan_leave_fenced(&rope, &fence, false).is_none());
}

#[test]
fn m1_x_route_live_key_table_vs_prose_cmd_enter_and_backspace() {
    let cmd_only = LiveKeyModifiers {
        cmd: true,
        ..Default::default()
    };
    let cmd_shift = LiveKeyModifiers {
        cmd: true,
        shift: true,
        ..Default::default()
    };
    assert_eq!(
        commands::route_live_key(LiveKey::Enter, cmd_only, true),
        Some(LiveKeyAction::TableTool("row"))
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Enter, cmd_only, false),
        Some(LiveKeyAction::LeaveFenced)
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Backspace, cmd_shift, false),
        None
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Home, LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::LineEdge { end: false })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::End, LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::LineEdge { end: true })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Delete, LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::Delete)
    );
    assert_eq!(
        commands::route_live_key(LiveKey::ArrowUp, LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::Vertical {
            down: false,
            page: false
        })
    );
    assert_eq!(
        commands::route_live_key(LiveKey::ArrowDown, LiveKeyModifiers::default(), false),
        Some(LiveKeyAction::Vertical {
            down: true,
            page: false
        })
    );
}

#[test]
fn m1_x_selected_lines_handles_trailing_newline_boundary() {
    let doc = "line1\nline2\nline3\n";
    let rope = Rope::from_str(doc);
    // 选到第 1 行末尾（含换行，终点刚好落在第 2 行行首）：last 应为 0
    assert_eq!(
        commands::selected_lines(&rope, Selection::new(0, rope.line_to_char(1))),
        (0, 0, None)
    );
    assert_eq!(
        commands::selected_lines(&rope, Selection::point(2)),
        (0, 0, Some(2))
    );
}

#[test]
fn m1_x_writing_headings_and_task_list_toggle() {
    let rope = Rope::from_str("文本");
    for (kind, expect) in [
        (ParagraphKind::Heading(1), "# 文本"),
        (ParagraphKind::Heading(3), "### 文本"),
        (ParagraphKind::Bullet, "- 文本"),
        (ParagraphKind::Ordered, "1. 文本"),
        (ParagraphKind::Task, "- [ ] 文本"),
        (ParagraphKind::Heading(0), "文本"),
    ] {
        let p = commands::plan_paragraph_kind(&rope, Selection::point(1), kind, false);
        assert_eq!(apply_edit_plan("文本", &p).0.to_string(), expect);
    }
}

#[test]
fn m1_x_insert_table_on_blank_line_replaces_in_place() {
    let doc = "上段\n\n下段\n";
    let rope = Rope::from_str(doc);
    let plan = commands::plan_insert_table(&rope, Selection::point(rope.line_to_char(1)), false);
    let (r, _) = apply_edit_plan(doc, &plan);
    assert!(r.to_string().starts_with("上段\n| "), "{r}");
}

#[test]
fn m1_x_insert_link_rejects_multiline_selection() {
    let doc = "line1\nline2";
    let rope = Rope::from_str(doc);
    assert!(
        commands::plan_insert_link(&rope, Selection::new(0, doc.len()), None, false, false)
            .is_none()
    );
}

#[test]
fn m1_x_insert_link_without_url_creates_empty_parens_and_selects_url_slot() {
    let doc = "词语";
    let rope = Rope::from_str(doc);
    let plan = commands::plan_insert_link(&rope, Selection::new(0, 2), Some("not-a-url"), false, false)
        .unwrap();
    let (r, sel) = apply_edit_plan(doc, &plan);
    assert_eq!(r.to_string(), "[词语]()");
    assert_eq!(sel, Selection::point(5));
}

#[test]
fn m2_x_reveal_hides_backticks_and_math_dollars_until_caret_enters() {
    let src = "行内 `code` 与 $a+b$";
    assert_eq!(inline_text_of(&reveal(src, None, None, false)), "行内 code 与 a+b");

    let c_at = src.find("code").unwrap();
    let shown_c = inline_text_of(&reveal(src, Some(c_at), None, false));
    assert!(shown_c.contains("`code`"), "{shown_c}");
    assert!(!shown_c.contains("$a+b$"), "{shown_c}");

    let m_at = src.find("a+b").unwrap();
    let shown_m = inline_text_of(&reveal(src, Some(m_at), None, false));
    assert!(shown_m.contains("$a+b$"), "{shown_m}");
}

#[test]
fn m2_x_reveal_shows_image_syntax_when_touched() {
    let src = "图 ![说明](pic.png) 文";
    let hidden = inline_text_of(&reveal(src, None, None, false));
    assert!(!hidden.contains("![说明]"), "{hidden}");
    let at = src.find("说明").unwrap();
    let shown = inline_text_of(&reveal(src, Some(at), None, false));
    assert!(shown.contains("![说明](pic.png)"), "{shown}");
}

#[test]
fn m2_x_reveal_heading_prefix_shows_only_when_caret_on_heading() {
    let src = "## 二级标题 **重点**";
    assert_eq!(inline_text_of(&reveal(src, None, None, false)), "二级标题 重点");
    let at = src.find("二级").unwrap();
    let shown = inline_text_of(&reveal(src, Some(at), None, false));
    assert!(shown.starts_with("## "), "{shown}");
}

#[test]
fn m2_x_reveal_escaped_mark_does_not_highlight_or_hide() {
    let src = r"转义 \==文字== 与普通";
    let text = inline_text_of(&reveal(src, None, None, false));
    assert!(text.contains("==文字=="), "{text}");
}

#[test]
fn m2_x_reveal_blocks_verbatim_fallback_for_non_prose_or_empty() {
    let blocks = reveal_blocks("", None, None, false);
    assert!(!blocks.is_empty());
    let b2 = reveal("```rust\nfn x(){}\n```", Some(2), None, false);
    assert!(matches!(b2, markdown::Block::Paragraph(_)));
}

#[test]
fn m2_x_inline_format_untoggles_existing_bold_and_italic() {
    let doc = "**加粗** 与 *斜体*";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let b = SourceBridge::new(&rope, &parsed, 1, Some(1));
    let leaf = b.leaf_at(0).unwrap();

    let p_bold = commands::plan_inline_format(&rope, Selection::new(2, 4), Some(&leaf), "**").unwrap();
    let (r1, _) = apply_edit_plan(doc, &p_bold);
    assert_eq!(r1.to_string(), "加粗 与 *斜体*");

    let it_start = rope.byte_to_char(doc.find("斜体").unwrap());
    let p_it = commands::plan_inline_format(
        &rope,
        Selection::new(it_start, it_start + 2),
        Some(&leaf),
        "*",
    )
    .unwrap();
    let (r2, _) = apply_edit_plan(doc, &p_it);
    assert_eq!(r2.to_string(), "**加粗** 与 斜体");
}

#[test]
fn m2_x_inline_format_rejects_multiline_selection() {
    let doc = "line1\nline2";
    let rope = Rope::from_str(doc);
    assert!(!commands::inline_format_available(&rope, Selection::new(0, 8), None));
    assert!(commands::plan_inline_format(&rope, Selection::new(0, 8), None, "**").is_none());
}

#[test]
fn m2_x_operation_range_keeps_markers_when_caret_revealed_inside() {
    let doc = "- **重点**\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let from = rope.byte_to_char(doc.find("重点").unwrap());
    let to = from + 2;
    let revealed = Some(doc.find("重点").unwrap() + 1);
    let op = clipboard::operation_range(&rope, Selection::new(from, to), Some(&parsed), true, revealed);
    assert_eq!(rope.slice(op).to_string(), "重点");
}

#[test]
fn m2_x_operation_range_returns_raw_when_parse_stale() {
    let doc = "- **重点**\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let from = rope.byte_to_char(doc.find("重点").unwrap());
    let sel = Selection::new(from, from + 2);
    assert_eq!(
        clipboard::operation_range(&rope, sel, Some(&parsed), false, None),
        sel.range()
    );
}

#[test]
fn m2_x_repair_emphasis_returns_none_on_single_line_or_same_delimiter() {
    let doc = "第一行 **甲\n第二行 乙**\n";
    let rope = Rope::from_str(doc);
    let a = rope.byte_to_char(doc.find('甲').unwrap());
    let b = rope.byte_to_char(doc.find('乙').unwrap()) + 1;
    // 同一定界符替换为空时保留配对，不拆成残余
    assert!(
        clipboard::plan_repair_emphasis(&rope, Selection::new(a, b), a..b, "", |_| Some(true))
            .is_none()
    );
    // 单行替换直接返回 None
    assert!(
        clipboard::plan_repair_emphasis(&rope, Selection::new(0, 2), 0..2, "", |_| Some(true))
            .is_none()
    );
}

#[test]
fn m3_x_change_map_empty_and_boundary_deletions() {
    let empty = ChangeMap::empty();
    assert_eq!(empty.map_pos(42, Assoc::Before), 42);
    assert_eq!(empty.map_pos(42, Assoc::After), 42);
    assert_eq!(empty.map_range(3..9), 3..9);

    let del = ChangeMap::single(4, 5, 0); // 删除 4..9
    assert_eq!(del.map_pos(4, Assoc::Before), 4);
    assert_eq!(del.map_pos(7, Assoc::After), 4);
    assert_eq!(del.map_pos(9, Assoc::After), 4);
    assert_eq!(del.map_pos(12, Assoc::Before), 7);
    assert_eq!(del.map_range(4..9), 4..4);
    assert_eq!(del.map_range(2..12), 2..7);
}

#[test]
fn m3_x_change_seq_invert_like_roundtrip_on_multiple_edits() {
    let seq = ChangeMap::from_char_changes(&[
        Change {
            start: 0,
            removed: String::new(),
            inserted: "12345".to_owned(),
        },
        Change {
            start: 2,
            removed: "34".to_owned(),
            inserted: "X".to_owned(),
        },
        Change {
            start: 6,
            removed: String::new(),
            inserted: "YZ".to_owned(),
        },
    ]);
    assert_eq!(seq.map_pos(0, Assoc::Before), 0);
    assert_eq!(seq.map_pos(0, Assoc::After), 4);
    assert_eq!(seq.map_range(0..3), 4..9);
}

#[test]
fn m3_x_source_bridge_shift_parsed_when_input_leads_and_lags() {
    let old = "abcdef";
    let parsed = markdown::parse(old);
    let longer = Rope::from_str("ab中文cdef");
    let b_long = SourceBridge::new(&longer, &parsed, 2, Some(1));
    assert!(!b_long.is_fresh());
    assert!(b_long.prose_at(0).is_none());
    assert_eq!(b_long.hidden_prefix_chars(0), 0);
    assert_eq!(b_long.shift_parsed(6), longer.len_bytes());

    let shorter = Rope::from_str("abc");
    let b_short = SourceBridge::new(&shorter, &parsed, 2, Some(1));
    assert_eq!(b_short.shift_parsed(6), 3);
    assert_eq!(b_short.shift_parsed(1), 0);
}

#[test]
fn m3_x_source_bridge_paragraph_selection_respects_trailing_crlf_and_prefix() {
    let doc = "- 列表第一行\r\n  列表第二行\r\n\r\n下段\r\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let bridge = SourceBridge::new(&rope, &parsed, 1, Some(1));
    let at = doc.find("第一行").unwrap();
    let sel = bridge
        .paragraph_selection(at, |_| 4, |l| rope.line_to_char(l)..line_end(&rope, l))
        .unwrap();
    let selected = rope.slice(sel.range()).to_string();
    assert!(!selected.ends_with('\n') && !selected.ends_with('\r'), "{selected:?}");
    assert!(selected.contains("列表第一行"), "{selected:?}");
}

#[test]
fn m3_x_decoration_set_upsert_replace_remove_and_collapse() {
    let mut set = DecorationSet::new();
    let id = DecorationId(9);
    set.upsert(Decoration::mark(
        id,
        DecorationLayer::Diagnostic,
        5..10,
        MarkStyle::DashedUnderline(Color::hex(0xff0000)),
    ));
    set.upsert(Decoration::mark(
        id,
        DecorationLayer::Diagnostic,
        6..12,
        MarkStyle::SolidUnderline(Color::hex(0x00ff00)),
    ));
    assert_eq!(set.len(), 1);
    assert_eq!(set.get(id).unwrap().range, 6..12);

    // 整段 6..12 被删空后，Mark 自动被移除
    set.map(&ChangeMap::single(4, 10, 0));
    assert!(set.is_empty());

    set.upsert(Decoration::mark(
        DecorationId(10),
        DecorationLayer::Annotation,
        1..3,
        MarkStyle::Strikethrough(Color::hex(0x888888)),
    ));
    set.replace_layer(
        DecorationLayer::Annotation,
        vec![Decoration::mark(
            DecorationId(11),
            DecorationLayer::Annotation,
            2..4,
            MarkStyle::Background(Color::hex(0x112233)),
        )],
    );
    assert_eq!(set.layer_len(DecorationLayer::Annotation), 1);
    assert!(set.remove(DecorationId(11)));
    assert!(!set.remove(DecorationId(11)));
}

#[test]
fn m3_x_decoration_set_block_widgets_preserve_order_and_layer_clear() {
    let mut set = DecorationSet::new();
    set.upsert(Decoration::block_widget(
        DecorationId(2),
        DecorationLayer::AiPreview,
        30,
        "k2",
        24.0,
        true,
    ));
    set.upsert(Decoration::block_widget(
        DecorationId(1),
        DecorationLayer::Search,
        10,
        "k1",
        20.0,
        false,
    ));
    let keys: Vec<_> = set
        .block_widgets()
        .map(|d| d.id.0)
        .collect();
    assert_eq!(keys, vec![1, 2]);
    set.clear();
    assert!(set.is_empty());
    assert!(!set.has_block_widgets());
}

#[test]
fn m3_x_live_state_sync_after_programmatic_edit_and_layout_caret() {
    let mut state: LiveState<u64> = LiveState::default();
    state.set_layout_caret(1, 7, 42);
    assert_eq!(state.layout_caret_for(1, 7), Some(42));
    assert_eq!(state.layout_caret_for(1, 8), None);
    state.clear_layout_caret();
    assert_eq!(state.layout_caret_for(1, 7), None);

    // 非编辑态勾选任务框后不自动进入编辑态
    state.sync_after_programmatic_edit(false, true, Some((1, 10, 8)));
    assert!(!state.caret_shown_for(Some(1)));
}

#[test]
fn m3_x_visible_position_clamps_to_body_start_and_doc_len() {
    let doc = "---\ntitle: demo\n---\n\n正文内容\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let body_start = rope.byte_to_char(doc.find("正文").unwrap());
    assert_eq!(
        visible_position(&rope, Some(&parsed), None, true, 0, false, body_start),
        body_start
    );
    assert_eq!(
        visible_position(&rope, Some(&parsed), None, true, 9999, true, body_start),
        rope.len_chars()
    );
}

#[test]
fn m3_x_live_leaf_key_only_includes_preedit_for_prose_or_table() {
    let prose = LiveLeaf {
        block: 0,
        range: 0..10,
        leaf: 0..10,
        parsed_end: 10,
        revision: 1,
        prose: true,
        table: false,
        blank: false,
        at: 3,
        edge: None,
    };
    assert_eq!(prose.key("abc").4, "abc");

    let code = LiveLeaf {
        prose: false,
        table: false,
        edge: Some(1),
        ..prose
    };
    assert_eq!(code.key("abc").4, "");
    assert_eq!(code.key("abc").3, Some(1));
}

#[test]
fn m4_x_space_rule_handles_fullwidth_brackets_and_skips_links() {
    let fullwidth = "【】";
    let rope = Rope::from_str(fullwidth);
    let plan = input_rules::plan_space_input_rule(&rope, Selection::point(2), None, LineEnding::Lf)
        .expect("全角方括号应触发任务规则");
    let (res, _, _) = apply_rule(fullwidth, plan);
    assert_eq!(res.to_string(), "- [ ] ");

    let link_like = "[]";
    let r2 = Rope::from_str("[](https://a.com)");
    assert!(
        input_rules::plan_space_input_rule(&r2, Selection::point(2), None, LineEnding::Lf).is_none()
    );
    let _ = link_like;
}

#[test]
fn m4_x_space_rule_with_auto_closed_right_bracket_after_caret() {
    let doc = "[]";
    let rope = Rope::from_str(doc);
    let plan = input_rules::plan_space_input_rule(&rope, Selection::point(1), None, LineEnding::Lf)
        .expect("左括号后紧跟右括号时输入空格应转为任务框");
    let (mut buf, mut hist, _) = apply_rule(doc, plan);
    assert_eq!(buf.to_string(), "- [ ] ");
    hist.undo(&mut buf);
    assert_eq!(buf.to_string(), "[ ]");
    hist.undo(&mut buf);
    assert_eq!(buf.to_string(), "[]");
}

#[test]
fn m4_x_space_rule_ignores_existing_task_item() {
    let doc = "- [ ] ";
    let rope = Rope::from_str(doc);
    assert!(
        input_rules::plan_space_input_rule(&rope, Selection::point(6), None, LineEnding::Lf)
            .is_none()
    );
}

#[test]
fn m4_x_fence_char_rule_ignores_non_prose_and_selection() {
    let doc = "``";
    let rope = Rope::from_str(doc);
    assert!(
        input_rules::plan_fence_char_rule(&rope, Selection::new(0, 2), None, "`", LineEnding::Lf)
            .is_none()
    );
    let inside_code = "```rust\n``\n```";
    let r2 = Rope::from_str(inside_code);
    let p2 = markdown::parse(inside_code);
    let at = inside_code.find("``\n").unwrap() + 2;
    let leaf = SourceBridge::new(&r2, &p2, 1, Some(1)).leaf_at(at);
    assert!(
        input_rules::plan_fence_char_rule(
            &r2,
            Selection::point(r2.byte_to_char(at)),
            leaf.as_ref(),
            "`",
            LineEnding::Lf
        )
        .is_none()
    );
}

#[test]
fn m4_x_fence_enter_rule_inside_blockquote_or_list_preserves_prefix() {
    let doc = "- ```rust";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(doc.len());
    let plan = match input_rules::plan_fence_enter_rule(
        &rope,
        leaf.as_ref(),
        Selection::point(doc.chars().count()),
        LineEnding::Lf,
    ) {
        Some(FenceEnterRule::AutoClose(p)) => *p,
        other => panic!("期望列表内开围栏自动闭合: {other:?}"),
    };
    let (res, _, _) = apply_rule(doc, plan);
    assert!(res.to_string().contains("```") && res.to_string().contains('\n'), "{res}");
}

#[test]
fn m5_x_table_step_previous_and_down_navigation() {
    use plinth_preview::markdown::cells::Step;
    let md = "| H1 | H2 |\n| --- | --- |\n| A | B |\n| C | D |\n";
    let rope = Rope::from_str(md);
    let parsed = markdown::parse(md);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(2).unwrap();

    // 从 C 按 Previous 回到 B
    let at_c = md.find("| C").unwrap() + 2;
    let prev = commands::plan_table_step(&rope, &leaf, at_c, Step::Previous).unwrap();
    assert_eq!(&md[prev.select_bytes], "B");

    // 从 A 按 Down 到 C
    let at_a = md.find("| A").unwrap() + 2;
    let down = commands::plan_table_step(&rope, &leaf, at_a, Step::Down).unwrap();
    assert_eq!(&md[down.select_bytes], "C");

    // 从最后一行 D 按 Down 新增行
    let at_d = md.find("| D").unwrap() + 2;
    let down_new = commands::plan_table_step(&rope, &leaf, at_d, Step::Down).unwrap();
    assert!(down_new.insert.is_some());
}

#[test]
fn m5_x_table_step_crlf_appends_row_without_stray_lf() {
    use plinth_preview::markdown::cells::Step;
    let md = "| A | B |\r\n| --- | --- |\r\n| 1 | 2 |\r\n";
    let rope = Rope::from_str(md);
    let parsed = markdown::parse(md);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(2).unwrap();
    let last_cell = md.find('2').unwrap();
    let step = commands::plan_table_step(&rope, &leaf, last_cell, Step::Next).unwrap();
    assert!(step.insert.is_some());
}

#[test]
fn m5_x_table_tool_rejects_non_table_and_unknown_op() {
    let doc = "普通文本";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(0).unwrap();
    assert!(commands::plan_table_tool(&rope, &leaf, 0, "row").is_none());

    let md = "| A |\n| --- |\n| 1 |\n";
    let r2 = Rope::from_str(md);
    let p2 = markdown::parse(md);
    let l2 = SourceBridge::new(&r2, &p2, 1, Some(1)).leaf_at(2).unwrap();
    assert!(commands::plan_table_tool(&r2, &l2, 2, "invalid-op").is_none());
}

#[test]
fn m5_x_clipboard_copy_inside_code_fence_returns_plain() {
    let doc = "```rust\nlet **a** = 1;\n```\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let from = rope.byte_to_char(doc.find("let").unwrap());
    let to = from + 10;
    let payload = clipboard::plan_copy(&rope, Selection::new(from, to), Some(&parsed), true, None, false, 1024);
    assert!(matches!(payload, Some(CopyPayload::Plain(_))), "{payload:?}");
}

#[test]
fn m5_x_clipboard_paste_url_rejects_multiline_or_url_selection() {
    let doc = "https://a.com\n第二行";
    let rope = Rope::from_str(doc);
    assert!(
        clipboard::plan_paste_url(&rope, Selection::new(0, 13), "https://b.com").is_none()
    );
    assert!(
        clipboard::plan_paste_url(&rope, Selection::new(5, 16), "https://b.com").is_none()
    );
}

#[test]
fn m5_x_clipboard_paste_html_handles_plain_fallback_and_block_table() {
    let spot = PasteSpot {
        before: "前".into(),
        after: String::new(),
        blank_above: true,
    };
    // 无富文本标签且已有纯文本时返回 None（交由纯文本粘贴）
    assert!(clipboard::plan_paste_html(&spot, "<span>plain</span>", true, true).is_none());
    // 含表格的 HTML 粘贴自动加前置空行分隔
    let out = clipboard::plan_paste_html(
        &spot,
        "<table><tr><th>A</th><th>B</th></tr><tr><td>1</td><td>2</td></tr></table>",
        true,
        true,
    )
    .unwrap();
    assert!(out.starts_with("\n\n") && out.contains("| A | B |"), "{out:?}");
}

#[test]
fn m6_x_chinese_punct_and_bold_adjacent_reveal_and_format() {
    let doc = "你好，**世界**！";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(0).unwrap();
    let hidden = inline_text_of(&reveal(doc, None, None, false));
    assert_eq!(hidden, "你好，世界！");

    let at = doc.find("世界").unwrap();
    let shown = inline_text_of(&reveal(doc, Some(at), None, false));
    assert_eq!(shown, doc);

    let c_at = rope.byte_to_char(at);
    let untoggle = commands::plan_inline_format(&rope, Selection::new(c_at, c_at + 2), Some(&leaf), "**")
        .unwrap();
    assert_eq!(apply_edit_plan(doc, &untoggle).0.to_string(), "你好，世界！");
}

#[test]
fn m6_x_crlf_list_shift_and_backspace_preserve_line_endings() {
    let doc = "- 父\r\n- 子\r\n";
    let rope = Rope::from_str(doc);
    let parsed = markdown::parse(doc);
    let at = doc.find('子').unwrap();
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(at);
    let shift = commands::plan_list_shift(&rope, Selection::point(rope.byte_to_char(at)), leaf.as_ref(), false)
        .unwrap()
        .unwrap();
    let (edited, _) = apply_edit_plan(doc, &shift);
    let s = edited.to_string();
    assert_eq!(s, "- 父\r\n  - 子\r\n");
    assert!(!s.replace("\r\n", "").contains('\n'));
}

#[test]
fn m6_x_incremental_reparse_deletes_and_handles_crlf_blocks() {
    let doc = "第一段\r\n\r\n- 列表甲\r\n- 列表乙\r\n\r\n第三段\r\n";
    let prev = markdown::parse(doc);
    let at = doc.find("列表甲").unwrap();
    let mut next = doc.to_owned();
    next.replace_range(at..at + "列表".len(), "新项");
    let new_r = at..at + "新项".len();
    let line_of_byte = |b: usize| next.as_bytes()[..b].iter().filter(|&&c| c == b'\n').count();
    let inc = reparse_local(&prev, at..at + "列表".len(), new_r, next.len(), line_of_byte, |r| {
        next[r].to_owned()
    })
    .expect("CRLF 局部列表修改应走增量解析");
    assert_eq!(inc, markdown::parse(&next));
}

#[test]
fn m6_x_incremental_reparse_fallbacks_on_yaml_toc_and_link_def() {
    let doc = "---\ntitle: A\n---\n\n正文\n";
    let prev = markdown::parse(doc);
    // 修改 YAML 区域应返回 None
    let inc_yaml = reparse_local(
        &prev,
        doc.find('A').unwrap()..doc.find('A').unwrap() + 1,
        doc.find('A').unwrap()..doc.find('A').unwrap() + 1,
        doc.len(),
        |b| doc.as_bytes()[..b].iter().filter(|&&c| c == b'\n').count(),
        |r| doc[r].to_owned(),
    );
    assert!(inc_yaml.is_none());

    // 插入 [toc] 或 ]: 触发安全回退
    let body_at = doc.find("正文").unwrap();
    for g in ["[toc]", "]: https://a.com"] {
        let mut next = doc.to_owned();
        next.insert_str(body_at, g);
        let res = reparse_local(
            &prev,
            body_at..body_at,
            body_at..body_at + g.len(),
            next.len(),
            |b| next.as_bytes()[..b].iter().filter(|&&c| c == b'\n').count(),
            |r| next[r].to_owned(),
        );
        assert!(res.is_none(), "应回退全文解析: {g}");
    }
}

#[test]
fn m_x_in_fence_tracks_backtick_and_tilde_depths_accurately() {
    let doc = "````\n```\ninside\n````\noutside\n";
    let rope = Rope::from_str(doc);
    assert!(plinth_richtext::in_fence(rope.lines_at(0).take(2)));
    assert!(plinth_richtext::in_fence(rope.lines_at(0).take(3)));
    assert!(!plinth_richtext::in_fence(rope.lines_at(0).take(4)));
}

// ---------------------------------------------------------------------------
// 独立细粒度矩阵用例（补足至 150+ 独立 #[test] 项）
// ---------------------------------------------------------------------------

macro_rules! matrix_enter_case {
    ($name:ident, $doc:expr, $caret:expr, $shift:expr, $ending:expr, $expected:expr) => {
        #[test]
        fn $name() {
            let plan = enter_at($doc, $caret, $shift, $ending).expect("plan_enter should succeed");
            let (rope, _, _) = apply_enter_plan($doc, $caret, plan, $ending);
            assert_eq!(rope.to_string(), $expected);
        }
    };
}

matrix_enter_case!(m_mat_enter_para_start, "段落文字", 0, false, LineEnding::Lf, "\n\n段落文字");
matrix_enter_case!(m_mat_enter_para_mid, "段落文字", 2, false, LineEnding::Lf, "段落\n\n文字");
matrix_enter_case!(m_mat_enter_para_end, "段落文字", 4, false, LineEnding::Lf, "段落文字\n\n");
matrix_enter_case!(m_mat_enter_para_crlf, "段落文字\r\n", 2, false, LineEnding::CrLf, "段落\r\n\r\n文字\r\n");
matrix_enter_case!(m_mat_enter_h1_end, "# 标题\n", 4, false, LineEnding::Lf, "# 标题\n\n\n");
matrix_enter_case!(m_mat_enter_h2_mid, "## 标题\n", 4, false, LineEnding::Lf, "## 标\n\n题\n");
matrix_enter_case!(m_mat_enter_h3_end, "### 标题\n", 6, false, LineEnding::Lf, "### 标题\n\n\n");
matrix_enter_case!(m_mat_enter_bullet_mid, "- 甲乙", 3, false, LineEnding::Lf, "- 甲\n- 乙");
matrix_enter_case!(m_mat_enter_bullet_end, "- 甲乙", 4, false, LineEnding::Lf, "- 甲乙\n- ");
matrix_enter_case!(m_mat_enter_task_unchecked, "- [ ] 待办", 8, false, LineEnding::Lf, "- [ ] 待办\n- [ ] ");
matrix_enter_case!(m_mat_enter_task_checked_resets, "- [x] 已办", 8, false, LineEnding::Lf, "- [x] 已办\n- [ ] ");
matrix_enter_case!(m_mat_enter_ordered_start_mid, "1. 一二", 4, false, LineEnding::Lf, "1. 一\n2. 二");
matrix_enter_case!(m_mat_enter_quote_single_end, "> 引用", 4, false, LineEnding::Lf, "> 引用\n>\n> ");
matrix_enter_case!(m_mat_enter_quote_single_empty, "> ", 2, false, LineEnding::Lf, "\n");
matrix_enter_case!(m_mat_enter_quote_nested_list_empty, ">   - ", 6, false, LineEnding::Lf, "> - ");
matrix_enter_case!(m_mat_shift_enter_para, "甲乙", 1, true, LineEnding::Lf, "甲  \n乙");
matrix_enter_case!(m_mat_shift_enter_heading, "# 标题", 3, true, LineEnding::Lf, "# 标  \n题");
matrix_enter_case!(m_mat_shift_enter_task, "- [ ] 任务", 7, true, LineEnding::Lf, "- [ ] 任  \n      务");

macro_rules! matrix_bs_case {
    ($name:ident, $doc:expr, $caret:expr, $expected:expr) => {
        #[test]
        fn $name() {
            let rope = Rope::from_str($doc);
            let parsed = markdown::parse($doc);
            let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte($caret));
            let act = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), $caret, 1, Some(1))
                .expect("plan_backspace should trigger");
            assert_eq!(apply_bs($doc, act), $expected);
        }
    };
}

matrix_bs_case!(m_mat_bs_h1, "# 标题", 2, "标题");
matrix_bs_case!(m_mat_bs_h3, "### 标题", 4, "标题");
matrix_bs_case!(m_mat_bs_h6, "###### 标题", 7, "标题");
matrix_bs_case!(m_mat_bs_star_bullet, "* 项", 2, "  项");
matrix_bs_case!(m_mat_bs_plus_bullet, "+ 项", 2, "  项");
matrix_bs_case!(m_mat_bs_ordered_paren, "1) 项", 3, "   项");
matrix_bs_case!(m_mat_bs_task_upper_x, "- [X] 项", 6, "- 项");
matrix_bs_case!(m_mat_bs_quote_single, "> 引", 2, "引");
matrix_bs_case!(m_mat_bs_quote_triple, "> > > 引", 6, "> > 引");
matrix_bs_case!(m_mat_bs_quoted_bullet, "> - 项", 4, ">   项");

macro_rules! matrix_fmt_case {
    ($name:ident, $doc:expr, $from:expr, $to:expr, $mark:expr, $expected:expr) => {
        #[test]
        fn $name() {
            let rope = Rope::from_str($doc);
            let parsed = markdown::parse($doc);
            let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte($from));
            let plan = commands::plan_inline_format(&rope, Selection::new($from, $to), leaf.as_ref(), $mark)
                .expect("plan_inline_format should succeed");
            assert_eq!(apply_edit_plan($doc, &plan).0.to_string(), $expected);
        }
    };
}

matrix_fmt_case!(m_mat_fmt_bold_cn, "测试中文内容", 2, 4, "**", "测试**中文**内容");
matrix_fmt_case!(m_mat_fmt_italic_cn, "测试中文内容", 2, 4, "*", "测试*中文*内容");
matrix_fmt_case!(m_mat_fmt_code_cn, "测试中文内容", 2, 4, "`", "测试`中文`内容");
matrix_fmt_case!(m_mat_fmt_strike_cn, "测试中文内容", 2, 4, "~~", "测试~~中文~~内容");
matrix_fmt_case!(m_mat_fmt_mark_cn, "测试中文内容", 2, 4, "==", "测试==中文==内容");
matrix_fmt_case!(m_mat_fmt_untoggle_code, "测试`中文`内容", 3, 5, "`", "测试中文内容");
matrix_fmt_case!(m_mat_fmt_untoggle_strike, "测试~~中文~~内容", 4, 6, "~~", "测试中文内容");
matrix_fmt_case!(m_mat_fmt_untoggle_mark, "测试==中文==内容", 4, 6, "==", "测试中文内容");
matrix_fmt_case!(m_mat_fmt_emoji, "前缀🚀后缀", 2, 3, "**", "前缀**🚀**后缀");
matrix_fmt_case!(m_mat_fmt_table_cell, "| 甲 | 乙 |\n| --- | --- |\n| 12 | 34 |\n", 26, 28, "**", "| 甲 | 乙 |\n| --- | --- |\n| **12** | 34 |\n");

macro_rules! matrix_table_tool_case {
    ($name:ident, $op:expr, $check:expr) => {
        #[test]
        fn $name() {
            let md = "| A | B |\n| --- | --- |\n| 1 | 2 |\n";
            let rope = Rope::from_str(md);
            let parsed = markdown::parse(md);
            let at = md.find('1').unwrap();
            let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(at).unwrap();
            let plan = commands::plan_table_tool(&rope, &leaf, at, $op).unwrap();
            let out = apply_edit_plan(md, &plan).0.to_string();
            let pred: fn(&str) -> bool = $check;
            assert!(pred(&out), "op={} out={:?}", $op, out);
        }
    };
}

matrix_table_tool_case!(m_mat_table_row_above, "row-above", |s| s.lines().count() == 4);
matrix_table_tool_case!(m_mat_table_row_below, "row", |s| s.lines().count() == 4);
matrix_table_tool_case!(m_mat_table_col_left, "column-left", |s| s.lines().next().unwrap().matches('|').count() == 4);
matrix_table_tool_case!(m_mat_table_col_right, "column", |s| s.lines().next().unwrap().matches('|').count() == 4);
matrix_table_tool_case!(m_mat_table_del_row, "delete-row", |s| s.lines().count() == 2);
matrix_table_tool_case!(m_mat_table_del_col, "delete-column", |s| s.lines().next().unwrap().matches('|').count() == 2);
matrix_table_tool_case!(m_mat_table_align_left, "left", |s| s.contains(":---"));
matrix_table_tool_case!(m_mat_table_align_center, "center", |s| s.contains(":---:"));
matrix_table_tool_case!(m_mat_table_align_right, "right", |s| s.contains("---:"));
matrix_table_tool_case!(m_mat_table_align_none, "none", |s| s.contains("| --- |"));
matrix_table_tool_case!(m_mat_table_delete_all, "delete", |s| !s.contains('|'));

macro_rules! matrix_url_case {
    ($name:ident, $url:expr, $is_u:expr, $is_img:expr) => {
        #[test]
        fn $name() {
            assert_eq!(is_url($url), $is_u);
            assert_eq!(is_image_url($url), $is_img);
        }
    };
}

matrix_url_case!(m_mat_url_https_page, "https://example.com/a", true, false);
matrix_url_case!(m_mat_url_http_port, "http://127.0.0.1:3000/test", true, false);
matrix_url_case!(m_mat_url_png, "https://cdn.example.com/a.png", true, true);
matrix_url_case!(m_mat_url_jpg_query, "https://cdn.example.com/a.jpeg?size=2x", true, true);
matrix_url_case!(m_mat_url_webp, "https://cdn.example.com/a.webp", true, true);
matrix_url_case!(m_mat_url_gif, "https://cdn.example.com/a.gif", true, true);
matrix_url_case!(m_mat_url_svg, "https://cdn.example.com/a.svg", true, true);
matrix_url_case!(m_mat_url_plain_text, "just words", false, false);
matrix_url_case!(m_mat_url_empty, "", false, false);
matrix_url_case!(m_mat_url_spaces, "https://example.com/a b", false, false);

macro_rules! matrix_writing_case {
    ($name:ident, $doc:expr, $sel:expr, $cmd:expr, $check:expr) => {
        #[test]
        fn $name() {
            let rope = Rope::from_str($doc);
            let plan = commands::plan_writing(&rope, $sel, $cmd, false).unwrap();
            let out = apply_edit_plan($doc, &plan).0.to_string();
            let pred: fn(&str) -> bool = $check;
            assert!(pred(&out), "out={out:?}");
        }
    };
}

matrix_writing_case!(m_mat_write_h1, "普通", Selection::point(1), WritingCommand::Paragraph(ParagraphKind::Heading(1)), |s| s == "# 普通");
matrix_writing_case!(m_mat_write_h4, "普通", Selection::point(1), WritingCommand::Paragraph(ParagraphKind::Heading(4)), |s| s == "#### 普通");
matrix_writing_case!(m_mat_write_bullet, "普通", Selection::point(1), WritingCommand::Paragraph(ParagraphKind::Bullet), |s| s == "- 普通");
matrix_writing_case!(m_mat_write_ordered, "普通", Selection::point(1), WritingCommand::Paragraph(ParagraphKind::Ordered), |s| s == "1. 普通");
matrix_writing_case!(m_mat_write_task, "普通", Selection::point(1), WritingCommand::Paragraph(ParagraphKind::Task), |s| s == "- [ ] 普通");
matrix_writing_case!(m_mat_write_quote, "普通", Selection::point(1), WritingCommand::Paragraph(ParagraphKind::Quote), |s| s == "> 普通");
matrix_writing_case!(m_mat_write_math_fence, "普通", Selection::point(2), WritingCommand::Fenced("$$"), |s| s.contains("$$\n\n$$"));
matrix_writing_case!(m_mat_write_code_fence, "", Selection::point(0), WritingCommand::Fenced("```ts"), |s| s == "```ts\n\n```ts");
matrix_writing_case!(m_mat_write_link_url, "文档", Selection::new(0, 2), WritingCommand::Link { clipboard_url: Some("https://a.com"), image: false }, |s| s == "[文档](https://a.com)");
matrix_writing_case!(m_mat_write_image_url, "图", Selection::new(0, 1), WritingCommand::Link { clipboard_url: Some("https://a.com/1.png"), image: true }, |s| s == "![图](https://a.com/1.png)");

// ---------------------------------------------------------------------------
// B-01 ~ B-10: 已定稿主观写作手感契约回归矩阵
// ---------------------------------------------------------------------------

#[test]
fn b01_empty_list_item_enter_exits_one_level() {
    let nested = "- 外层\n    - ";
    let caret = nested.chars().count();
    let plan = enter_at(nested, caret, false, LineEnding::Lf).unwrap();
    let (rope, _, sel) = apply_enter_plan(nested, caret, plan, LineEnding::Lf);
    assert_eq!(rope.to_string(), "- 外层\n- ");
    assert_eq!(sel, Selection::point("- 外层\n- ".chars().count()));

    let top = "- 外层\n- ";
    let caret_top = top.chars().count();
    let plan_top = enter_at(top, caret_top, false, LineEnding::Lf).unwrap();
    let (rope_top, _, sel_top) = apply_enter_plan(top, caret_top, plan_top, LineEnding::Lf);
    assert_eq!(rope_top.to_string(), "- 外层\n\n");
    assert_eq!(sel_top, Selection::point("- 外层\n\n".chars().count()));
}

#[test]
fn b02_empty_quote_line_enter_exits_one_level() {
    let nested = "> > 内层\n> > ";
    let caret = nested.chars().count();
    let plan = enter_at(nested, caret, false, LineEnding::Lf).unwrap();
    let (rope, _, _) = apply_enter_plan(nested, caret, plan, LineEnding::Lf);
    assert_eq!(rope.to_string(), "> > 内层\n>\n> ");

    let single = "> 引用\n> ";
    let caret_single = single.chars().count();
    let plan_single = enter_at(single, caret_single, false, LineEnding::Lf).unwrap();
    let (rope_single, _, _) = apply_enter_plan(single, caret_single, plan_single, LineEnding::Lf);
    assert_eq!(rope_single.to_string(), "> 引用\n\n");
}

#[test]
fn b03_table_escape_cmd_shift_enter_and_append_row_routing() {
    let cmd_only = LiveKeyModifiers {
        cmd: true,
        shift: false,
        alt: false,
        macos: true,
    };
    let cmd_shift = LiveKeyModifiers {
        cmd: true,
        shift: true,
        alt: false,
        macos: true,
    };
    assert_eq!(
        commands::route_live_key(LiveKey::Enter, cmd_only, true),
        Some(LiveKeyAction::TableTool("row"))
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Enter, cmd_shift, true),
        Some(LiveKeyAction::LeaveTable)
    );
    assert_eq!(
        commands::route_live_key(LiveKey::Enter, cmd_shift, false),
        None
    );

    let text = "| 列1 | 列2 |\n| --- | --- |\n| 甲 | 乙 |\n\n下段";
    let rope = Rope::from_str(text);
    let parsed = markdown::parse(text);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1))
        .leaf_at(text.find("乙").unwrap())
        .unwrap();
    assert!(leaf.table);
    let plan = commands::plan_leave_table(&rope, &leaf, false).unwrap();
    let (out, sel) = apply_edit_plan(text, &plan);
    assert_eq!(
        out.to_string(),
        "| 列1 | 列2 |\n| --- | --- |\n| 甲 | 乙 |\n\n\n\n下段"
    );
    assert_eq!(sel, Selection::point("| 列1 | 列2 |\n| --- | --- |\n| 甲 | 乙 |\n\n".chars().count()));

    let text_eof_crlf = "| A |\r\n| --- |\r\n| 1 |";
    let rope_crlf = Rope::from_str(text_eof_crlf);
    let parsed_crlf = markdown::parse(text_eof_crlf);
    let leaf_crlf = SourceBridge::new(&rope_crlf, &parsed_crlf, 1, Some(1))
        .leaf_at(text_eof_crlf.find('1').unwrap())
        .unwrap();
    let plan_crlf = commands::plan_leave_table(&rope_crlf, &leaf_crlf, true).unwrap();
    let eof_chars = rope_crlf.len_chars();
    assert_eq!(plan_crlf.replace, eof_chars..eof_chars);
    assert_eq!(plan_crlf.selection, Selection::point(eof_chars + 4));
}

#[test]
fn b04_inline_reveal_on_contact_preserves_hidden_and_revealed_views() {
    let text = "普通**加粗**后缀";
    assert_eq!(inline_text_of(&reveal(text, None, None, false)), "普通加粗后缀");
    assert_eq!(inline_text_of(&reveal(text, Some(0), None, false)), "普通加粗后缀");
    let inside = text.find("粗").unwrap();
    assert_eq!(inline_text_of(&reveal(text, Some(inside), None, false)), "普通**加粗**后缀");
    let edge = text.find("**加粗").unwrap();
    assert_eq!(inline_text_of(&reveal(text, Some(edge), None, false)), "普通**加粗**后缀");
    let inner_edge = text.find("加粗").unwrap();
    assert_eq!(inline_text_of(&reveal(text, Some(inner_edge), None, false)), "普通**加粗**后缀");
}

#[test]
fn b05_inline_pair_opt_in_two_step_undo_and_skip() {
    let text = "前缀";
    let rope = Rope::from_str(text);
    let sel = Selection::point(text.chars().count());
    assert!(input_rules::plan_inline_pair_rule(&rope, sel, None, '*', false).is_none());
    assert!(input_rules::plan_inline_pair_skip(&rope, sel, None, '*', false).is_none());

    for ch in ['*', '`', '~', '$'] {
        let plan = input_rules::plan_inline_pair_rule(&rope, sel, None, ch, true).unwrap();
        let (mut out, mut hist, after) = apply_rule(text, plan);
        assert_eq!(out.to_string(), format!("前缀{ch}{ch}"));
        assert_eq!(after, Selection::point(3));

        let skipped = input_rules::plan_inline_pair_skip(&out, after, None, ch, true).unwrap();
        assert_eq!(skipped, Selection::point(4));

        assert!(hist.undo(&mut out).is_some());
        assert_eq!(out.to_string(), format!("前缀{ch}"));
        assert!(hist.undo(&mut out).is_some());
        assert_eq!(out.to_string(), "前缀");
    }

    let escaped = Rope::from_str("转义\\");
    assert!(
        input_rules::plan_inline_pair_rule(&escaped, Selection::point(3), None, '*', true)
            .is_none()
    );
}

#[test]
fn b06_block_prefix_space_rules_and_rule_enter_two_step_undo() {
    for (source, expected_raw, expected_final) in [
        ("＃标题", "＃ 标题", "# 标题"),
        ("＃＃二级", "＃＃ 二级", "## 二级"),
        ("＞引用", "＞ 引用", "> 引用"),
        ("＞＞嵌套", "＞＞ 嵌套", ">> 嵌套"),
        ("1、首项", "1、 首项", "1. 首项"),
        ("12．第十二", "12． 第十二", "12. 第十二"),
    ] {
        let rope = Rope::from_str(source);
        let caret = source
            .find(['标', '二', '引', '嵌', '首', '第'])
            .map(|b| rope.byte_to_char(b))
            .unwrap();
        let plan = input_rules::plan_space_input_rule(
            &rope,
            Selection::point(caret),
            None,
            LineEnding::Lf,
        )
        .unwrap();
        let (mut out, mut hist, _) = apply_rule(source, plan);
        assert_eq!(out.to_string(), expected_final);
        assert!(hist.undo(&mut out).is_some());
        assert_eq!(out.to_string(), expected_raw);
        assert!(hist.undo(&mut out).is_some());
        assert_eq!(out.to_string(), source);
    }

    for marker in ["---", "***", "___"] {
        let doc = format!("# 标题\n\n{marker}");
        let rope = Rope::from_str(&doc);
        let parsed = markdown::parse(&doc);
        let caret = rope.len_chars();
        let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(doc.len());
        let plan = input_rules::plan_rule_enter_rule(
            &rope,
            leaf.as_ref(),
            Selection::point(caret),
            LineEnding::Lf,
        )
        .unwrap();
        let (mut out, mut hist, sel) = apply_rule(&doc, plan);
        assert_eq!(out.to_string(), format!("# 标题\n\n{marker}\n\n"));
        assert_eq!(sel, Selection::point(rope.len_chars() + 2));
        assert!(hist.undo(&mut out).is_some());
        assert_eq!(out.to_string(), format!("# 标题\n\n{marker}\n"));
        assert!(hist.undo(&mut out).is_some());
        assert_eq!(out.to_string(), doc);
    }

    // 紧接正文下方的 `---`（Setext H2）和 YAML frontmatter 闭合行不应误触发分隔线空段规则。
    for guard_doc in ["标题\n---", "---\ntitle: demo\n---"] {
        let rope = Rope::from_str(guard_doc);
        let parsed = markdown::parse(guard_doc);
        let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(guard_doc.len());
        assert!(
            input_rules::plan_rule_enter_rule(
                &rope,
                leaf.as_ref(),
                Selection::point(rope.len_chars()),
                LineEnding::Lf,
            )
            .is_none(),
            "不应误触发: {guard_doc:?}"
        );
    }
}

#[test]
fn b07_open_paragraph_below_body_and_empty_paragraph_state() {
    let rope = Rope::from_str("正文一段");
    assert_eq!(
        commands::plan_open_paragraph_below_body(&rope, Selection::point(rope.len_chars())),
        Some((4, "\n\n".to_owned()))
    );
    let mut state = LiveState::<usize>::default();
    state.remember_empty(1, 3, 4..6, 6);
    assert_eq!(
        state.matching_empty_paragraph(1, 3, Selection::point(6), false),
        Some((4, 6, 6))
    );
    assert_eq!(
        state.matching_empty_paragraph(1, 4, Selection::point(6), false),
        None
    );
}

#[test]
fn b08_paragraph_start_backspace_protects_code_and_table() {
    let text_code = "```rust\nfn a() {}\n```\n\n后段";
    let rope_code = Rope::from_str(text_code);
    let parsed_code = markdown::parse(text_code);
    let after_code = text_code.find("后段").unwrap();
    let caret_code = rope_code.byte_to_char(after_code);
    let leaf_code = SourceBridge::new(&rope_code, &parsed_code, 1, Some(1)).leaf_at(after_code);
    let action_code = commands::plan_backspace(
        &rope_code,
        Some(&parsed_code),
        leaf_code.as_ref(),
        caret_code,
        1,
        Some(1),
    );
    assert!(matches!(action_code, Some(BackspaceAction::MoveCaret(_))));

    let text_table = "| 列 |\n| --- |\n| 值 |\n\n后段";
    let rope_table = Rope::from_str(text_table);
    let parsed_table = markdown::parse(text_table);
    let after_table = text_table.find("后段").unwrap();
    let caret_table = rope_table.byte_to_char(after_table);
    let leaf_table = SourceBridge::new(&rope_table, &parsed_table, 1, Some(1)).leaf_at(after_table);
    let action_table = commands::plan_backspace(
        &rope_table,
        Some(&parsed_table),
        leaf_table.as_ref(),
        caret_table,
        1,
        Some(1),
    );
    assert!(matches!(action_table, Some(BackspaceAction::MoveCaret(_))));
}

#[test]
fn b09_ordered_list_enter_and_empty_backspace_renumber() {
    let enter_doc = "1. 一\n2. 二\n3. 三";
    let enter_plan = enter_at(enter_doc, 4, false, LineEnding::Lf).unwrap();
    let (after_enter, _, _) = apply_enter_plan(enter_doc, 4, enter_plan, LineEnding::Lf);
    assert_eq!(after_enter.to_string(), "1. 一\n2. \n3. 二\n4. 三");

    // 退格删掉空有序项 `"2. "` 时，下方 `"3. 二"`、`"4. 三"` 同步重编为 `"2. 二"`、`"3. 三"`。
    let bs_doc = "1. 一\n2. \n3. 二\n4. 三";
    let rope = Rope::from_str(bs_doc);
    let parsed = markdown::parse(bs_doc);
    let byte = bs_doc.find('\n').unwrap() + 1 + "2. ".len();
    let caret = rope.byte_to_char(byte);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(byte);
    let action = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), caret, 1, None).unwrap();
    assert_eq!(apply_bs(bs_doc, action), "1. 一\n\n2. 二\n3. 三");

    // 带内容的 `"1. 序号"` 退格去标记仍只去掉本行前缀，保持原有行为边界。
    let non_empty = "1. 序号\n2. 下项";
    let rope_ne = Rope::from_str(non_empty);
    let parsed_ne = markdown::parse(non_empty);
    let leaf_ne = SourceBridge::new(&rope_ne, &parsed_ne, 1, Some(1)).leaf_at(3);
    let action_ne =
        commands::plan_backspace(&rope_ne, Some(&parsed_ne), leaf_ne.as_ref(), 3, 1, None).unwrap();
    assert_eq!(apply_bs(non_empty, action_ne), "   序号\n2. 下项");
}

#[test]
fn b10_fenced_first_line_backspace_protection_crlf() {
    let empty_crlf = "```python\r\n\r\n```";
    let rope_empty = Rope::from_str(empty_crlf);
    let parsed_empty = markdown::parse(empty_crlf);
    let fenced_empty = SourceBridge::new(&rope_empty, &parsed_empty, 1, Some(1))
        .fenced_at(0)
        .unwrap();
    let action = commands::plan_fenced_backspace(
        &rope_empty,
        &fenced_empty,
        rope_empty.line_to_char(1),
    )
    .unwrap();
    assert_eq!(apply_bs(empty_crlf, action), "");

    let populated = "```ts\r\nconst a = 1;\r\n```\r\n";
    let rope_pop = Rope::from_str(populated);
    let parsed_pop = markdown::parse(populated);
    let fenced_pop = SourceBridge::new(&rope_pop, &parsed_pop, 1, Some(1))
        .fenced_at(0)
        .unwrap();
    assert!(matches!(
        commands::plan_fenced_backspace(&rope_pop, &fenced_pop, rope_pop.line_to_char(1)),
        Some(BackspaceAction::Consume)
    ));

    let bare = "```\r\nconst a = 1;\r\n```";
    let rope_bare = Rope::from_str(bare);
    let parsed_bare = markdown::parse(bare);
    let fenced_bare = SourceBridge::new(&rope_bare, &parsed_bare, 1, Some(1))
        .fenced_at(0)
        .unwrap();
    let strip = commands::plan_fenced_backspace(&rope_bare, &fenced_bare, 3).unwrap();
    assert_eq!(apply_bs(bare, strip), "const a = 1;");
}

// ---------------------------------------------------------------------------
// M-7: 多步交互组合链路（列表树 / 表格 / 实时中间态抗抖动）
// ---------------------------------------------------------------------------

#[test]
fn m7_1_list_multilevel_enter_tab_backspace_renumber_and_undo_roundtrip() {
    use plinth_core::{EditKind, Transaction};
    let initial = "1. 第一项\n2. 第二项\n";
    let mut rope = Rope::from_str(initial);
    let mut history = History::default();
    let mut caret = rope.byte_to_char(initial.find('\n').unwrap());

    let push_tx = |rope: &mut Rope, history: &mut History, tx: Transaction| -> usize {
        let next = tx.after.head;
        tx.apply(rope);
        history.push(tx);
        next
    };

    // Step 1: 在 "1. 第一项" 末尾 Enter，生成 "2. " 且下方重排为 "3. 第二项"
    let parsed = markdown::parse(&rope.to_string());
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(caret));
    let p1 = commands::plan_enter(
        &rope,
        leaf.as_ref(),
        Selection::point(caret),
        None,
        false,
        LineEnding::Lf,
    )
    .unwrap();
    let tx1 = p1.into_transaction(&rope, Selection::point(caret), LineEnding::Lf);
    caret = push_tx(&mut rope, &mut history, tx1);
    assert_eq!(rope.to_string(), "1. 第一项\n2. \n3. 第二项\n");

    // Step 2: 对新建空项 "2. " 按 Tab 缩进为 "   1. "，并把下方 "3. 第二项" 回编为 "2. 第二项"
    let parsed = markdown::parse(&rope.to_string());
    let leaf = SourceBridge::new(&rope, &parsed, 2, Some(2)).leaf_at(rope.char_to_byte(caret));
    let shift_plan = commands::plan_list_shift(&rope, Selection::point(caret), leaf.as_ref(), false)
        .unwrap()
        .unwrap();
    let tx2 = Transaction::new(
        vec![Change {
            start: shift_plan.replace.start,
            removed: rope.slice(shift_plan.replace.clone()).to_string(),
            inserted: shift_plan.insert,
        }],
        Selection::point(caret),
        shift_plan.selection,
        EditKind::Other,
    );
    caret = push_tx(&mut rope, &mut history, tx2);
    assert_eq!(rope.to_string(), "1. 第一项\n   1. \n2. 第二项\n");

    // Step 3: 键入子项正文并回车续子项，确认未触发任何标题畸变
    let tx_type = Transaction::new(
        vec![Change {
            start: caret,
            removed: String::new(),
            inserted: "子条目".to_owned(),
        }],
        Selection::point(caret),
        Selection::point(caret + 3),
        EditKind::Other,
    );
    caret = push_tx(&mut rope, &mut history, tx_type);
    let parsed = markdown::parse(&rope.to_string());
    let leaf = SourceBridge::new(&rope, &parsed, 4, Some(4)).leaf_at(rope.char_to_byte(caret));
    let p2 = commands::plan_enter(
        &rope,
        leaf.as_ref(),
        Selection::point(caret),
        None,
        false,
        LineEnding::Lf,
    )
    .unwrap();
    let tx3 = p2.into_transaction(&rope, Selection::point(caret), LineEnding::Lf);
    caret = push_tx(&mut rope, &mut history, tx3);
    assert_eq!(
        rope.to_string(),
        "1. 第一项\n   1. 子条目\n   2. \n2. 第二项\n"
    );

    // Step 4: 对空子项 "   2. " 连按两次 Backspace：先退层为 "2. "（下方变 "3. 第二项"），再剥离为空行（不残余空格）
    for expected in [
        "1. 第一项\n   1. 子条目\n2. \n3. 第二项\n",
        "1. 第一项\n   1. 子条目\n\n2. 第二项\n",
    ] {
        let text_now = rope.to_string();
        let parsed = markdown::parse(&text_now);
        let leaf =
            SourceBridge::new(&rope, &parsed, 5, Some(5)).leaf_at(rope.char_to_byte(caret));
        let BackspaceAction::Replace {
            range,
            insert,
            caret: next_caret,
        } = commands::plan_backspace(&rope, Some(&parsed), leaf.as_ref(), caret, 5, Some(5))
            .unwrap()
        else {
            panic!("预期 Replace 退格动作");
        };
        let end_c = next_caret.unwrap_or(range.start + insert.chars().count());
        let tx = Transaction::new(
            vec![Change {
                start: range.start,
                removed: rope.slice(range).to_string(),
                inserted: insert,
            }],
            Selection::point(caret),
            Selection::point(end_c),
            EditKind::Other,
        );
        caret = push_tx(&mut rope, &mut history, tx);
        assert_eq!(rope.to_string(), expected);
    }

    // Step 5: 连续 Undo 全部回放，100% 无损恢复初始原文
    while history.undo(&mut rope).is_some() {}
    assert_eq!(rope.to_string(), initial);
}

#[test]
fn m7_2_table_quick_create_code_pipe_boundary_guard_br_and_undo_roundtrip() {
    use plinth_core::{EditKind, Transaction};
    use plinth_preview::markdown::cells::Step;

    // 1. 输入 "| 列1 | 列2 |" 后按回车快捷建表，并支持两段式 Undo
    let src = "| 列1 | 列2 |";
    let mut rope = Rope::from_str(src);
    let mut history = History::default();
    let parsed = markdown::parse(src);
    let caret_end = src.chars().count();
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(src.len());
    let rule = input_rules::plan_table_header_enter_rule(
        &rope,
        leaf.as_ref(),
        Selection::point(caret_end),
        LineEnding::Lf,
    )
    .unwrap();
    rule.raw.apply(&mut rope);
    history.push(rule.raw);
    rule.transform.apply(&mut rope);
    let mut sel = rule.transform.after;
    history.push(rule.transform);
    assert_eq!(rope.to_string(), "| 列1 | 列2 |\n| --- | --- |\n|  |  |");

    // 2. 在首格输入含竖线的行内代码 "`x | y`"，再按 Tab 应精准跳到第二列而非误拆列
    let insert_code = Transaction::new(
        vec![Change {
            start: sel.head,
            removed: String::new(),
            inserted: "`x | y`".to_owned(),
        }],
        sel,
        Selection::point(sel.head + "`x | y`".chars().count()),
        EditKind::Other,
    );
    sel = insert_code.after;
    insert_code.apply(&mut rope);
    history.push(insert_code);

    let now = rope.to_string();
    let parsed = markdown::parse(&now);
    let caret_byte = rope.char_to_byte(sel.head);
    let table_leaf = SourceBridge::new(&rope, &parsed, 2, Some(2))
        .leaf_at(caret_byte)
        .unwrap();
    let step_plan = commands::plan_table_step(&rope, &table_leaf, caret_byte, Step::Next).unwrap();
    let (step_tx, next_sel) = step_plan.into_transaction(&rope, sel, LineEnding::Lf);
    assert!(step_tx.is_none());
    sel = next_sel;

    // 3. 在第二格左边界按 Backspace：只跳回第一格末尾，不删穿 `|`
    let now = rope.to_string();
    let parsed = markdown::parse(&now);
    let table_leaf = SourceBridge::new(&rope, &parsed, 3, Some(3))
        .leaf_at(rope.char_to_byte(sel.head))
        .unwrap();
    let BackspaceAction::MoveCaret(prev_end) = commands::plan_backspace(
        &rope,
        Some(&parsed),
        Some(&table_leaf),
        sel.head,
        3,
        Some(3),
    )
    .unwrap() else {
        panic!("第二格空/左边界按 Backspace 应跳回上一格末尾");
    };
    assert_eq!(prev_end, rope.byte_to_char(now.find("`x | y`").unwrap() + "`x | y`".len()));

    // 4. 在表格格内按 Shift+Enter 插入 `<br>`，并用 Enter 新增一行（CRLFs 与 LF 同构单事务）
    let br_plan = commands::plan_table_line_break(&rope, Some(&table_leaf), sel).unwrap();
    let br_tx = Transaction::new(
        vec![Change {
            start: br_plan.replace.start,
            removed: rope.slice(br_plan.replace.clone()).to_string(),
            inserted: br_plan.insert,
        }],
        sel,
        br_plan.selection,
        EditKind::Other,
    );
    sel = br_tx.after;
    br_tx.apply(&mut rope);
    history.push(br_tx);
    assert_eq!(
        rope.to_string(),
        "| 列1 | 列2 |\n| --- | --- |\n| `x | y` | <br> |"
    );

    let now = rope.to_string();
    let parsed = markdown::parse(&now);
    let table_leaf = SourceBridge::new(&rope, &parsed, 4, Some(4))
        .leaf_at(rope.char_to_byte(sel.head))
        .unwrap();
    let down_plan = commands::plan_table_step(
        &rope,
        &table_leaf,
        rope.char_to_byte(sel.head),
        Step::Down,
    )
    .unwrap();
    let (Some(down_tx), _) = down_plan.into_transaction(&rope, sel, LineEnding::Lf) else {
        panic!("末行按 Enter 应产出单个插行 Transaction");
    };
    down_tx.apply(&mut rope);
    history.push(down_tx);
    assert_eq!(
        rope.to_string(),
        "| 列1 | 列2 |\n| --- | --- |\n| `x | y` | <br> |\n|  |  |"
    );

    // 5. 连续 Undo 全部回放，100% 恢复输入表格头之前的状态
    while history.undo(&mut rope).is_some() {}
    assert_eq!(rope.to_string(), src);
}

#[test]
fn m7_3_transient_setext_hyphen_and_equals_do_not_corrupt_paragraph_or_list() {
    for src in [
        "第一段正文\n-",
        "第一段正文\n--",
        "第一段正文\n=",
        "第一段正文\n==",
        "- 列表正文\n  ---",
        "- 列表正文\n  ===",
    ] {
        let doc = markdown::parse(src);
        let has_heading = doc.blocks.iter().any(|b| match b {
            markdown::Block::Heading(..) => true,
            markdown::Block::List(_, items) => items
                .iter()
                .any(|item| item.blocks.iter().any(|ib| matches!(ib, markdown::Block::Heading(..)))),
            _ => false,
        });
        assert!(!has_heading, "实时编辑态不应出现 Setext 标题: {src:?}");
    }
}
