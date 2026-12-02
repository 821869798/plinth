//! Compact file navigation for local writing windows.

use super::*;
use crate::app::workspace::notebook::SidebarTarget;
use plinth_i18n::t;
use plinth_render::Faux;

pub(super) fn draw_top_tools(app: &App, frame: &mut Frame<'_>) {
    let p = app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let hot = |target| app.pointer.hover == Hover::NotebookNav(target);
    let tools_open = app.notebook_menu_open(SidebarTarget::TreeMenu);
    let outline_active = app.panels.sidebar.view == crate::layout::SidebarView::Outline;

    let search = nav.search;
    if search.w > 0.0 {
        draw_button(frame, p, search, clip, hot(SidebarTarget::Search), false);
        icons::magnifier(frame, center(search), p.text_muted, search);
    }

    let outline = nav.outline;
    if outline.w > 0.0 {
        draw_button(
            frame,
            p,
            outline,
            clip,
            hot(SidebarTarget::OutlineToggle),
            outline_active,
        );
        let color = if outline_active {
            p.text
        } else {
            p.text_muted
        };
        icons::outline_view(frame, center(outline), color, outline);
    }

    let menu = nav.tree_menu;
    if menu.w > 0.0 {
        draw_button(
            frame,
            p,
            menu,
            clip,
            hot(SidebarTarget::TreeMenu),
            tools_open,
        );
        icons::filter(frame, center(menu), p.text_muted, menu);
    }
}

pub(super) fn draw_footer(app: &App, frame: &mut Frame<'_>) {
    let opacity = app.sidebar_footer_opacity();
    if opacity <= 0.0 {
        return;
    }
    let Some(root) = app.library_root() else {
        return;
    };
    let p = app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let footer = nav.footer;
    if footer.w <= 0.0 || footer.h <= 0.0 {
        return;
    }
    let hot = |target| app.pointer.hover == Hover::NotebookNav(target);
    let folders_open = app.notebook_menu_open(SidebarTarget::FolderMenu);
    let switching = matches!(app.file_hover(), Some(crate::app::DropZone::NotebookSwitch));
    let flat = app.panels.sidebar.file_mode == crate::app::workspace::SidebarFileMode::FlatList;

    frame.with_opacity(opacity, |frame| {
        frame.rect_clipped(footer, p.sidebar_bg, 0.0, clip);
        frame.rect_clipped(
            Rect::new(footer.x, footer.y, footer.w, 1.0),
            p.separator,
            0.0,
            clip,
        );

        let title = nav.folder_menu;
        if title.w > 0.0 {
            draw_button(
                frame,
                p,
                title,
                clip,
                hot(SidebarTarget::FolderMenu) || folders_open,
                false,
            );
            if switching {
                frame.rect_clipped(title, p.accent.alpha(0.13), RADIUS_ROW, clip);
            }
            let icon_center = (title.x + 12.0, center(title).1);
            icons::folder_small(frame, icon_center, p.text_muted, title);
            let name_x = title.x + 24.0;
            let name = plinth_editor::display_name(root);
            let size = app.fonts.ui;
            let weight = Faux {
                bold: true,
                italic: false,
            };
            let name = crate::layout::fit_text(
                &name,
                (title.right() - 20.0 - name_x).max(0.0),
                false,
                |text| frame.measure_faux(FontKind::Ui, weight, size, text),
            );
            let (x, y) = (title.right() - 10.0, center(title).1);
            let baseline =
                ui_baseline(app, title, size) + (y - text_icon_center_y(app, title, size, &name));
            frame.text_faux(
                FontKind::Ui,
                weight,
                size,
                name_x,
                baseline,
                &name,
                p.text,
                title,
            );
            for (dy, direction) in [(-2.5, icons::Direction::Up), (2.5, icons::Direction::Down)] {
                icons::chevron(frame, (x, y + dy), 5.0, direction, p.text_muted, title);
            }
        }

        let mode = nav.view_mode;
        if mode.w > 0.0 {
            draw_button(
                frame,
                p,
                mode,
                clip,
                hot(SidebarTarget::ViewModeToggle),
                flat,
            );
            let color = if flat { p.text } else { p.text_muted };
            if flat {
                icons::file_tree(frame, center(mode), color, mode);
            } else {
                icons::flat_list(frame, center(mode), color, mode);
            }
        }
    });
}

pub(super) fn draw_back_button(app: &App, frame: &mut Frame<'_>) {
    let r = app.panels.sidebar.navigation.back;
    let p = app.palette;
    draw_button(
        frame,
        p,
        r,
        app.layout.sidebar,
        app.pointer.hover == Hover::NotebookNav(SidebarTarget::BackToFiles),
        false,
    );
    icons::close(frame, center(r), 9.0, p.text_muted, r);
}

pub(super) fn draw_empty_sidebar(app: &App, frame: &mut Frame<'_>) {
    let p = app.palette;
    let nav = &app.panels.sidebar.navigation;
    let clip = app.layout.sidebar;
    let open = nav.open_folder;
    if open.h <= 0.0 {
        return;
    }
    let hot = |target| app.pointer.hover == Hover::NotebookNav(target);
    let (cx, _) = center(open);
    let tile = Rect::new(cx - 18.0, open.y - 46.0, 36.0, 36.0);
    frame.rect_clipped(tile, p.hover, RADIUS_ROW, clip);
    icons::folder_small(frame, center(tile), p.folder, clip);
    let text = t!("workspace-notebook-open-folder");
    let button = open;
    frame.rect_clipped(button, p.hover, RADIUS_ROW, clip);
    draw_button(
        frame,
        p,
        button,
        clip,
        hot(SidebarTarget::OpenFolder),
        false,
    );
    let label = ellipsize(frame, text, app.fonts.ui, (button.w - 12.0).max(0.0));
    let left = cx - frame.measure(FontKind::Ui, app.fonts.ui, &label) / 2.0;
    ui_text(frame, app, left, button, &label, p.text, button);

    for &(row, i) in &nav.recent {
        let Some(path) = app.state.recent.get(i) else {
            continue;
        };
        draw_button(frame, p, row, clip, hot(SidebarTarget::Recent(i)), false);
        icons::folder_small(frame, (row.x + 13.0, center(row).1), p.folder, row);
        let name = app.recent_title(path);
        let name = ellipsize(frame, &name, app.fonts.ui, (row.w - 30.0).max(0.0));
        ui_text(frame, app, row.x + 26.0, row, &name, p.text_muted, row);
    }
    let more = nav.more;
    draw_button(frame, p, more, clip, hot(SidebarTarget::MoreFolders), false);
    icons::more(frame, (more.x + 13.0, center(more).1), p.text_muted, more);
    ui_text(
        frame,
        app,
        more.x + 26.0,
        more,
        t!("workspace-notebook-more-folders"),
        p.text_muted,
        more,
    );
}

pub(super) fn draw_folder_actions(app: &App, frame: &mut Frame<'_>) {
    let (x, y) = app.mouse();
    let Some((index, add, more)) = app.notebook_folder_actions(x, y) else {
        return;
    };
    let p = app.palette;
    let clip = app.layout.tree;
    for (r, target) in [
        (add, SidebarTarget::FolderNew(index)),
        (more, SidebarTarget::FolderContext(index)),
    ] {
        draw_button(
            frame,
            p,
            r,
            clip,
            app.pointer.hover == Hover::NotebookNav(target),
            false,
        );
    }
    icons::plus(frame, center(add), 8.0, p.text_muted, add);
    icons::more(frame, center(more), p.text_muted, more);
}
