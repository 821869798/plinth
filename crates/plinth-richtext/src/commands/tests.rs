use super::*;
use plinth_preview::markdown::{self, paragraph::Kind as ParagraphKind};

fn apply_plan(text: &str, plan: &EditPlan) -> String {
    let mut rope = Rope::from_str(text);
    rope.remove(plan.replace.clone());
    rope.insert(plan.replace.start, &plan.insert);
    rope.to_string()
}

#[test]
fn table_navigation_uses_local_rope_rows_and_preserves_crlf() {
    let text = format!(
        "前置段落\r\n\r\n| a | b |\r\n| --- | --- |\r\n{}n | 中\r\n",
        "| x | y |\r\n".repeat(2_000)
    );
    let rope = Rope::from_str(&text);
    let parsed = markdown::parse(&text);
    let caret = text.rfind('中').unwrap();
    let bridge = SourceBridge::new(&rope, &parsed, 1, Some(1));
    let leaf = bridge.leaf_at(caret).unwrap();
    let next = plan_table_step(&rope, &leaf, caret, TableStep::Next).unwrap();
    let (transaction, _) = next.into_transaction(
        &rope,
        Selection::point(rope.byte_to_char(caret)),
        LineEnding::CrLf,
    );
    let change = &transaction.unwrap().changes[0];
    assert_eq!(rope.char_to_byte(change.start), caret + '中'.len_utf8());
    assert_eq!(change.inserted, "\r\n|  |  |");
}

#[test]
fn inline_format_toggles_bold_and_respects_code_blocks() {
    let text = "hello world\n\n```rust\nlet x = 1;\n```\n";
    let rope = Rope::from_str(text);
    let parsed = markdown::parse(text);
    let bridge = SourceBridge::new(&rope, &parsed, 1, Some(1));

    let prose_leaf = bridge.leaf_at(6).unwrap();
    let plan = plan_inline_format(&rope, Selection::new(6, 11), Some(&prose_leaf), "**")
        .expect("正文内应允许加粗");
    assert_eq!(
        apply_plan(text, &plan),
        "hello **world**\n\n```rust\nlet x = 1;\n```\n"
    );
    assert_eq!(plan.selection, Selection::new(8, 13));

    let code_at = text.find("let x").unwrap();
    let code_leaf = bridge.leaf_at(code_at).unwrap();
    let code_char = rope.byte_to_char(code_at);
    assert!(
        plan_inline_format(
            &rope,
            Selection::new(code_char, code_char + 3),
            Some(&code_leaf),
            "**"
        )
        .is_none()
    );
}

#[test]
fn route_live_key_dispatches_table_fence_and_navigation_intents() {
    let plain = LiveKeyModifiers::default();
    let cmd_mac = LiveKeyModifiers {
        cmd: true,
        macos: true,
        ..Default::default()
    };
    let cmd_shift = LiveKeyModifiers {
        cmd: true,
        shift: true,
        ..Default::default()
    };
    assert_eq!(
        route_live_key(LiveKey::ArrowLeft, cmd_mac, false),
        Some(LiveKeyAction::LineEdge { end: false })
    );
    assert_eq!(
        route_live_key(LiveKey::Enter, cmd_mac, false),
        Some(LiveKeyAction::LeaveFenced)
    );
    assert_eq!(
        route_live_key(LiveKey::Enter, cmd_mac, true),
        Some(LiveKeyAction::TableTool("row"))
    );
    assert_eq!(
        route_live_key(LiveKey::Backspace, cmd_shift, true),
        Some(LiveKeyAction::TableTool("delete-row"))
    );
    assert_eq!(
        route_live_key(LiveKey::Space, plain, false),
        Some(LiveKeyAction::SpaceRule)
    );
    assert_eq!(
        route_live_key(LiveKey::Char('`'), plain, false),
        Some(LiveKeyAction::FenceChar('`'))
    );
}

#[test]
fn enter_renumbers_ordered_list_in_single_transaction() {
    let text = "1. 第一项\n2. 第二项\n";
    let rope = Rope::from_str(text);
    let parsed = markdown::parse(text);
    let end_first = line_end(&rope, 0);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(end_first));
    let plan = plan_enter(
        &rope,
        leaf.as_ref(),
        Selection::point(end_first),
        None,
        false,
        LineEnding::Lf,
    )
    .expect("有序列表回车应续出下一项");
    assert!(plan.explicit_transaction);
    let tx = plan.into_transaction(&rope, Selection::point(end_first), LineEnding::Lf);
    let mut buf = rope.clone();
    for c in &tx.changes {
        let end = c.start + c.removed.chars().count();
        buf.remove(c.start..end);
        buf.insert(c.start, &c.inserted);
    }
    assert_eq!(buf.to_string(), "1. 第一项\n2. \n3. 第二项\n");
}

#[test]
fn writing_commands_and_fenced_exit_produce_atomic_plans() {
    let rope = Rope::from_str("普通段落");
    let plan = plan_writing(
        &rope,
        Selection::point(2),
        WritingCommand::Paragraph(ParagraphKind::Heading(2)),
        false,
    )
    .expect("应能切换为二级标题");
    assert_eq!(apply_plan("普通段落", &plan), "## 普通段落");
    assert_eq!(plan.selection, Selection::point(5));

    let fenced_doc = "```rust\nlet x = 1;\n```";
    let f_rope = Rope::from_str(fenced_doc);
    let f_parsed = markdown::parse(fenced_doc);
    let fence = SourceBridge::new(&f_rope, &f_parsed, 1, Some(1))
        .fenced_at(10)
        .expect("应识别围栏");
    let leave = plan_leave_fenced(&f_rope, &fence, false).expect("已闭合围栏应支持 ⌘↩ 退出");
    assert_eq!(
        apply_plan(fenced_doc, &leave),
        "```rust\nlet x = 1;\n```\n\n"
    );

    let append = plan_append_paragraph(&f_rope, Some(false), false, false)
        .expect("文末非正文块按 ↓ 应追加段落");
    assert_eq!(
        apply_plan(fenced_doc, &append),
        "```rust\nlet x = 1;\n```\n\n"
    );

    let below = plan_open_paragraph_below_body(&rope, Selection::point(4))
        .expect("点击正文下方应插入双换行");
    assert_eq!(below, (4, "\n\n".to_owned()));

    let md = "| A | B |\n| --- | --- |\n| 1 | 2 |\n";
    let table_rope = Rope::from_str(md);
    let parsed = markdown::parse(md);
    let leaf = SourceBridge::new(&table_rope, &parsed, 1, Some(1))
        .leaf_at(2)
        .unwrap();
    let added = plan_table_tool(&table_rope, &leaf, 2, "row").expect("应能向表格下方插入一行");
    let updated = apply_plan(md, &added);
    assert_eq!(updated.lines().count(), 4);

    let inserted = plan_table_op(&table_rope, 0..md.len(), 0, 1, "insert-col:2")
        .expect("应支持按边界坐标插入列");
    assert_eq!(
        apply_plan(md, &inserted),
        "| A | B |  |\n| --- | --- |---|\n| 1 | 2 |  |\n"
    );

    let default_table = plan_writing(
        &Rope::from_str(""),
        Selection::point(0),
        WritingCommand::Table,
        false,
    )
    .expect("应生成默认 3x3 表格");
    assert_eq!(
        apply_plan("", &default_table),
        "|  |  |  |\n| --- | --- | --- |\n|  |  |  |\n|  |  |  |"
    );

    let cleared = plan_clear_cells(&table_rope, 0..md.len(), 0..=1, 1..=1)
        .expect("应清空指定列的选中单元格并保留表格结构");
    assert_eq!(
        apply_plan(md, &cleared),
        "| A |  |\n| --- | --- |\n| 1 |  |\n"
    );
}

#[test]
fn backspace_on_blank_line_between_paragraphs_never_fuses_blocks() {
    // 两段之间有 1 个额外空行（共 2 个空行）：在空行上按退格应删掉多余空行并把光标退到上一段末尾。
    let text = "适用读者\n\n\n**摘要**\n";
    let rope = Rope::from_str(text);
    let parsed = markdown::parse(text);
    let blank2 = rope.line_to_char(2);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(rope.char_to_byte(blank2));
    let action = plan_backspace(&rope, Some(&parsed), leaf.as_ref(), blank2, 1, Some(1))
        .expect("空行退格应由内核接管");
    assert_eq!(
        action,
        BackspaceAction::Replace {
            range: rope.line_to_char(1)..rope.line_to_char(2),
            insert: String::new(),
            caret: Some(line_end(&rope, 0)),
        }
    );

    // 两段之间仅剩 1 个分隔空行时：退格只把光标退回上一段末尾，不能把两段粘成一行。
    let sep_text = "适用读者\n\n**摘要**\n";
    let sep_rope = Rope::from_str(sep_text);
    let sep_parsed = markdown::parse(sep_text);
    let sep_line = sep_rope.line_to_char(1);
    let sep_leaf = SourceBridge::new(&sep_rope, &sep_parsed, 1, Some(1))
        .leaf_at(sep_rope.char_to_byte(sep_line));
    assert_eq!(
        plan_backspace(
            &sep_rope,
            Some(&sep_parsed),
            sep_leaf.as_ref(),
            sep_line,
            1,
            Some(1),
        ),
        Some(BackspaceAction::MoveCaret(line_end(&sep_rope, 0)))
    );
}

#[test]
fn list_backspace_and_tab_shift_preserve_clean_markers_and_numbering() {
    // 空的嵌套列表项退格：先退缩进一层，不残留多余空格。
    let nested = "- 甲\n  - ";
    let rope = Rope::from_str(nested);
    let caret = rope.len_chars();
    let parsed = markdown::parse(nested);
    let leaf = SourceBridge::new(&rope, &parsed, 1, Some(1)).leaf_at(nested.len());
    let action = plan_backspace(&rope, Some(&parsed), leaf.as_ref(), caret, 1, Some(1)).unwrap();
    assert_eq!(
        action,
        BackspaceAction::Replace {
            range: rope.line_to_char(1)..rope.line_to_char(1) + 2,
            insert: String::new(),
            caret: Some(rope.line_to_char(1) + 2),
        }
    );

    // 空的顶层有序列表项退格：彻底移除记号（空字符串），并重编后续序号。
    let ordered = "1. 甲\n2. \n3. 丙\n";
    let o_rope = Rope::from_str(ordered);
    let o_parsed = markdown::parse(ordered);
    let o_caret = o_rope.line_to_char(1) + 3;
    let o_leaf =
        SourceBridge::new(&o_rope, &o_parsed, 1, Some(1)).leaf_at(o_rope.char_to_byte(o_caret));
    let BackspaceAction::Replace {
        range,
        insert,
        caret: next_caret,
    } = plan_backspace(
        &o_rope,
        Some(&o_parsed),
        o_leaf.as_ref(),
        o_caret,
        1,
        Some(1),
    )
    .unwrap()
    else {
        panic!("expected Replace");
    };
    let mut after_bs = ordered.to_owned();
    let b0 = o_rope.char_to_byte(range.start);
    let b1 = o_rope.char_to_byte(range.end);
    after_bs.replace_range(b0..b1, &insert);
    assert_eq!(after_bs, "1. 甲\n\n2. 丙\n");
    assert_eq!(next_caret, Some(o_rope.line_to_char(1)));

    // 有序列表 Tab 缩进为子项后，后续同层序号自动减 1。
    let shift_src = "1. 甲\n2. 乙\n3. 丙\n";
    let s_rope = Rope::from_str(shift_src);
    let s_parsed = markdown::parse(shift_src);
    let s_pos = s_rope.line_to_char(1) + 3;
    let s_leaf =
        SourceBridge::new(&s_rope, &s_parsed, 1, Some(1)).leaf_at(s_rope.char_to_byte(s_pos));
    let plan = plan_list_shift(&s_rope, Selection::point(s_pos), s_leaf.as_ref(), false)
        .flatten()
        .expect("Tab 应能将 2. 缩进为子项");
    assert_eq!(apply_plan(shift_src, &plan), "1. 甲\n   1. 乙\n2. 丙\n");
}
