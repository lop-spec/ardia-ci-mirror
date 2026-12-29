use std::rc::Rc;
use std::sync::Arc;
use std::time::Duration;

use crate::primitives::controls::MenuRow;
use crate::primitives::cover_probe::CoverProbe;
use crate::primitives::presence::Showing;
use crate::scale::px;
use crate::sidebar::motion_clock;
use ardia_state::BookmarkId;
use ardia_state::bookmarks::{BookmarkNode, BookmarkTree};
use gpui::{
    AnyElement, AnyWindowHandle, App, IntoElement, MouseButton, ParentElement, SharedString,
    Styled, Window, anchored, deferred, div, point, prelude::*,
};

use super::fit::{self, ItemHit, Spot, ZoneItem};
use super::{
    BarCtx, BarDrag, FOLDER_MANY, MenuListCache, Panel, chip_icon, measure, open_bookmark_url,
    open_mode_for, panel_key,
};
use crate::pages::bookmarks::edits;
use crate::pages::bookmarks::open::OpenAll;
use crate::primitives::virtual_list::{self, VirtualItem, virtual_list};

crate::window::forget::window_state! {
    static PANEL_OPENED: std::collections::HashMap<String, Option<std::time::Instant>> where |key: &String, window: &str| crate::window::forget::owns_after(key, "bookmark-folder:", window);
}

fn row_key(level: usize, id: &BookmarkId) -> String {
    format!("row:{level}:{id}")
}

fn panel_level_at(ui: &super::BarUi, at: gpui::Point<gpui::Pixels>) -> Option<usize> {
    ui.panels
        .iter()
        .filter_map(|panel| {
            ui.bounds
                .get(&format!("menu:{}", panel.level))
                .filter(|b| b.contains(&at))
                .map(|_| panel.level)
        })
        .max()
}

fn inside_any_panel(ctx: &BarCtx, cx: &App, at: gpui::Point<gpui::Pixels>) -> bool {
    panel_level_at(&ctx.ui.read(cx), at).is_some()
}

fn inside_open_trigger(ui: &super::BarUi, at: gpui::Point<gpui::Pixels>) -> bool {
    let x = crate::scale::points(at.x);
    let y = crate::scale::points(at.y);
    let margin = 4.0;
    ui.panels
        .iter()
        .filter(|panel| panel.level == 0)
        .any(|panel| {
            let b = panel.anchor;
            b.x - margin <= x
                && x < b.x + b.w + margin
                && b.y - margin <= y
                && y < b.y + b.h + margin
        })
}

fn inside_bar_trigger(ui: &super::BarUi, at: gpui::Point<gpui::Pixels>) -> bool {
    let margin = gpui::px(4.0);
    ui.bounds.iter().any(|(key, b)| {
        (key.starts_with("bar:") || key == "overflow" || key == "other")
            && b.origin.x - margin <= at.x
            && at.x < b.origin.x + b.size.width + margin
            && b.origin.y - margin <= at.y
            && at.y < b.origin.y + b.size.height + margin
    })
}

pub(super) fn schedule_leave_close(ctx: &BarCtx, window: &mut Window, cx: &mut App) {
    let closer = ctx.clone();
    let generation = ctx.ui.update(cx, |ui, _| {
        ui.leave_generation += 1;
        ui.leave_generation
    });
    let wait = Duration::from_millis(fit::MENU_LEAVE_MS);
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(wait).await;
            let _ = cx.update(|window, cx| {
                closer.ui.update(cx, |ui, cx| {
                    if ui.leave_generation != generation
                        || !ui.folder_menus_open()
                        || ui.dragging.is_some()
                        || ui.holds_keyboard()
                    {
                        return;
                    }
                    if window.pointer_exited() {
                        ui.close_all(false);
                        cx.notify();
                        return;
                    }
                    let position = window.mouse_position();
                    let deepest = panel_level_at(ui, position);
                    if deepest.is_none() && !inside_open_trigger(ui, position) {
                        ui.close_all(false);
                        cx.notify();
                    } else if let Some(level) = deepest {
                        if ui.panels.iter().any(|panel| panel.level > level) {
                            ui.close_above(level);
                            cx.notify();
                        }
                    } else if ui.panels.iter().any(|panel| panel.level > 0) {
                        ui.close_above(0);
                        cx.notify();
                    }
                });
            });
        })
        .detach();
}

pub(super) fn bar_pointer_event(ctx: &BarCtx, window: &mut Window, cx: &mut App) {
    if ctx.ui.read(cx).folder_menus_open() {
        schedule_leave_close(ctx, window, cx);
    }
}

pub(super) fn row_hovered(
    ctx: &BarCtx,
    level: usize,
    id: &BookmarkId,
    folder: bool,
    window: &mut Window,
    cx: &mut App,
) {
    if cx.has_active_drag() {
        return;
    }
    let key = row_key(level, id);
    let (generation, action) = ctx.ui.update(cx, |ui, _| {
        ui.leave_generation += 1;
        if ui.dragging.is_some() || !ui.folder_menus_open() {
            ui.cancel_hover();
            return (ui.hover_generation, None);
        }
        if ui.hover_row.as_deref() == Some(key.as_str()) {
            return (ui.hover_generation, None);
        }
        ui.hover_generation += 1;
        ui.hover_row = Some(key.clone());
        let child = ui
            .panels
            .iter()
            .find(|panel| panel.level == level + 1)
            .map(|panel| panel.parent.clone());
        let open = folder && child.as_ref() != Some(id);
        let action = (open || (!folder && child.is_some())).then_some(open);
        (ui.hover_generation, action)
    });
    let Some(open) = action else {
        return;
    };
    let wait = Duration::from_millis(fit::MENU_HOVER_MS);
    let ui = ctx.ui.clone();
    let id = id.clone();
    window
        .spawn(cx, async move |cx| {
            cx.background_executor().timer(wait).await;
            let _ = cx.update(|window, cx| {
                if window.pointer_exited() {
                    return;
                }
                let position = window.mouse_position();
                let x = crate::scale::points(position.x);
                let y = crate::scale::points(position.y);
                ui.update(cx, |ui, cx| {
                    let inside = ui
                        .rect(&row_key(level, &id))
                        .is_some_and(|r| r.x <= x && x < r.x + r.w && r.y <= y && y < r.y + r.h);
                    if ui.hover_generation != generation
                        || ui.dragging.is_some()
                        || !ui.folder_menus_open()
                        || !inside
                    {
                        return;
                    }
                    if open {
                        if let Some(anchor) = ui.rect(&row_key(level, &id)) {
                            ui.open_panel(
                                Panel {
                                    key: panel_key(&id, 0),
                                    parent: id.clone(),
                                    from: 0,
                                    anchor,
                                    level: level + 1,
                                },
                                false,
                            );
                            cx.notify();
                        }
                    } else if ui.panels.iter().any(|panel| panel.level > level) {
                        ui.close_above(level);
                        cx.notify();
                    }
                });
            });
        })
        .detach();
}

pub(super) fn row_unhovered(ctx: &BarCtx, level: usize, id: &BookmarkId, cx: &mut App) {
    let key = row_key(level, id);
    ctx.ui.update(cx, |ui, _| {
        if ui.hover_row.as_deref() == Some(key.as_str()) {
            ui.hover_row = None;
            ui.hover_generation += 1;
        }
    });
}

fn open_child(ctx: &BarCtx, level: usize, id: &BookmarkId, cx: &mut App) {
    ctx.ui.update(cx, |ui, cx| {
        if let Some(anchor) = ui.rect(&row_key(level, id)) {
            ui.open_panel(
                Panel {
                    key: panel_key(id, 0),
                    parent: id.clone(),
                    from: 0,
                    anchor,
                    level: level + 1,
                },
                false,
            );
            cx.notify();
        }
    });
}

fn track_panel(
    ctx: &BarCtx,
    panel: &Panel,
    ids: &[BookmarkId],
    inside: bool,
    at: gpui::Point<gpui::Pixels>,
    dragged: Option<&BookmarkId>,
    cx: &mut App,
) {
    let Some(tree) = ctx.tree() else {
        return;
    };
    if !inside {
        let mine = match &ctx.ui.read(cx).spot {
            Some(Spot::Slot { parent, .. }) => parent == &panel.parent,
            Some(Spot::Into(id)) => ids.contains(id),
            None => false,
        };
        if mine {
            super::set_spot(ctx, None, dragged.cloned(), panel.level + 1, cx);
        }
        return;
    }
    let y = crate::scale::points(at.y);
    let items: Vec<ZoneItem> = {
        let ui = ctx.ui.read(cx);
        ids.iter()
            .filter_map(|id| {
                let rect = ui.rect(&row_key(panel.level, id))?;
                Some(ZoneItem {
                    id: id.clone(),
                    start: rect.y,
                    size: rect.h,
                    folder: matches!(tree.get(id.as_str()), Some(BookmarkNode::Folder { .. })),
                })
            })
            .collect()
    };
    let next = match fit::zone_hit(&items, y, dragged, 0.0) {
        ItemHit::Into(id) if !dragged.is_some_and(|d| fit::is_within(&tree, &id, d)) => {
            Some(Spot::Into(id))
        }
        ItemHit::Into(_) => None,
        ItemHit::Slot(slot) => Some(Spot::Slot {
            parent: panel.parent.clone(),
            slot: panel.from + slot,
        }),
    };
    super::set_spot(ctx, next, dragged.cloned(), panel.level + 1, cx);
}

#[allow(clippy::too_many_arguments)]
fn menu_row(
    ctx: &BarCtx,
    panel: &Panel,
    tree: &BookmarkTree,
    id: &BookmarkId,
    open: bool,
    ring: bool,
    line_above: bool,
    motion: RowMotion,
    window_handle: AnyWindowHandle,
) -> Option<AnyElement> {
    let p = ctx.p;
    let node = tree.get(id.as_str())?;
    let title = node.label().to_owned();
    let (folder, url, favicon) = match node {
        BookmarkNode::Url { url, favicon, .. } => (
            false,
            Some(url.clone()),
            Some(super::bookmark_favicon(
                ctx.host.as_ref(),
                &ctx.profile,
                url,
                favicon.as_deref(),
                &title,
            )),
        ),
        BookmarkNode::Folder { .. } => (true, None, None),
    };
    let level = panel.level;
    let key = row_key(level, id);
    let drag = BarDrag {
        ui: ctx.ui.clone(),
        since: motion_clock::now(),
        id: id.clone(),
        title: SharedString::from(title.clone()),
        favicon: favicon.clone(),
        folder,
        host: ctx.host.clone(),
        width: fit::MENU_WIDTH - fit::ROW_INSET * 2.0,
        p,
    };
    let hover = ctx.clone();
    let click = ctx.clone();
    let middle = ctx.clone();
    let menu = ctx.clone();
    let (hover_id, click_id, menu_id) = (id.clone(), id.clone(), id.clone());
    let (click_url, middle_url) = (url.clone(), url.clone());
    let selector = format!("bookmark-folder-row:{title}");
    let tip = url;
    let row_id = SharedString::from(key.clone());
    let row = MenuRow::droppable(row_id, title.clone(), open, ring, false, &p)
        .relative()
        .h(px(fit::MENU_ROW))
        .top(px(motion.offset))
        .when(motion.hidden, |this| this.opacity(0.))
        .gap(px(fit::ICON_GAP))
        .debug_selector(move || selector)
        .on_hover(move |hovered, window, cx| {
            if *hovered {
                row_hovered(&hover, level, &hover_id, folder, window, cx);
            } else {
                row_unhovered(&hover, level, &hover_id, cx);
            }
        })
        .on_click(move |event, _, cx| {
            if folder {
                open_child(&click, level, &click_id, cx);
                return;
            }
            let Some(url) = click_url.as_deref() else {
                return;
            };
            let mode = open_mode_for(event.modifiers(), false);
            if mode != crate::pages::bookmarks::open::OpenMode::Background {
                click.ui.update(cx, |ui, cx| {
                    ui.close_all(false);
                    cx.notify();
                });
            }
            open_bookmark_url(&click.host, &click.window, url, mode);
        })
        .on_mouse_down(MouseButton::Middle, move |event, _, _| {
            if let Some(url) = middle_url.as_deref() {
                open_bookmark_url(
                    &middle.host,
                    &middle.window,
                    url,
                    open_mode_for(event.modifiers, true),
                );
            }
        })
        .on_mouse_down(MouseButton::Right, move |event, _, cx| {
            cx.stop_propagation();
            super::open_bar_menu(
                &menu,
                Some(menu_id.clone()),
                event.position,
                window_handle,
                cx,
            );
        })
        .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.restarted()))
        .child(
            div()
                .size(px(fit::ICON_SLOT))
                .flex_none()
                .flex()
                .items_center()
                .justify_center()
                .child(chip_icon(
                    ctx.host.as_ref(),
                    favicon.as_ref(),
                    folder,
                    &p,
                    p.icon,
                    fit::MENU_FAVICON,
                    fit::PANEL_ICON,
                    fit::ICON_SLOT,
                )),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .text_size(px(crate::primitives::tokens::type_size::body()))
                .text_color(p.text)
                .child(title),
        )
        .when(folder, |this| {
            this.child(
                div()
                    .size(px(fit::MENU_CHEVRON_BOX))
                    .flex_none()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(super::sf_semibold(
                        ctx.host.as_ref(),
                        "chevron.right",
                        10.,
                        fit::MENU_CHEVRON_BOX,
                        p.text_secondary,
                    )),
            )
        })
        .when_some(tip, |this, tip| {
            this.tooltip(crate::primitives::controls::tooltip(tip.into(), &p))
        })
        .when(line_above, |this| {
            this.child(
                div()
                    .absolute()
                    .left(px(fit::ROW_PADDING))
                    .right(px(fit::ROW_PADDING))
                    .top(px(motion.line_top - fit::DROP_LINE / 2.))
                    .h(px(fit::DROP_LINE))
                    .rounded(px(ardia_theme::tokens::capsule(fit::DROP_LINE)))
                    .bg(p.accent),
            )
        });
    Some(
        div()
            .relative()
            .flex_none()
            .mx(px(fit::ROW_INSET))
            .child(measure(&ctx.ui, key))
            .child(row)
            .into_any_element(),
    )
}

pub const MENU_SCALE_FROM: f32 = crate::primitives::appear::SHRUNK;

pub fn menu_scale(progress: f32) -> f32 {
    MENU_SCALE_FROM + (1.0 - MENU_SCALE_FROM) * progress
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RowMotion {
    pub offset: f32,
    pub hidden: bool,
    pub line_top: f32,
}

fn action_row(
    ctx: &BarCtx,
    id: &'static str,
    glyph: &'static str,
    title: String,
    disabled: bool,
    run: impl Fn(&mut App) + 'static,
) -> AnyElement {
    let p = ctx.p;
    let closer = ctx.clone();
    let selector = format!("bookmark-folder-action:{title}");
    MenuRow::droppable(id, title.clone(), false, false, disabled, &p)
        .h(px(fit::MENU_ROW))
        .mx(px(fit::ROW_INSET))
        .gap(px(fit::ICON_GAP))
        .debug_selector(move || selector)
        .when(!disabled, |this| {
            this.on_click(move |_, _, cx| {
                closer.ui.update(cx, |ui, cx| {
                    ui.close_all(false);
                    cx.notify();
                });
                run(cx);
            })
        })
        .child(
            div()
                .size(px(fit::ICON_SLOT))
                .flex()
                .items_center()
                .justify_center()
                .child(super::sf(
                    ctx.host.as_ref(),
                    glyph,
                    fit::PANEL_ICON,
                    fit::ICON_SLOT,
                    p.icon,
                )),
        )
        .child(
            div()
                .flex_1()
                .truncate()
                .text_size(px(crate::primitives::tokens::type_size::body()))
                .text_color(p.text)
                .child(title),
        )
        .into_any_element()
}

pub fn render_panels(
    ctx: &BarCtx,
    tree: &Arc<BookmarkTree>,
    layer: fit::Rect,
    window_handle: AnyWindowHandle,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let now = motion_clock::now();
    let still = motion_clock::still();
    let (shown, mut animating) = ctx.ui.update(cx, |ui, _| {
        let wanted: Vec<(String, Panel)> = ui
            .panels
            .iter()
            .map(|panel| (super::appear_key(panel), panel.clone()))
            .collect();
        let shown: Vec<(Panel, Showing)> = ui
            .menus_shown
            .update(wanted, now, still)
            .into_iter()
            .map(|(_, present)| (present.item, present.showing))
            .collect();
        ui.closing = shown
            .iter()
            .filter(|(_, showing)| showing.leaving)
            .map(|(panel, _)| panel.clone())
            .collect();
        (shown, ui.menus_shown.running(now))
    });
    let ui = ctx.ui.read(cx);
    if ui.context_menu.is_some() {
        return Vec::new();
    }
    let panels = ui.panels.clone();
    let appear = ui.appear.clone();
    let spot = ui.spot.clone();
    let p = ctx.p;
    let mut out = Vec::new();
    for (panel, showing) in &shown {
        let progress = showing.shown;
        let fading = &showing.leaving;
        let scroll_key = format!(
            "bookmark-folder:{}:{}",
            ctx.window,
            super::appear_key(panel)
        );
        let (ids, revision) = ctx.ui.update(cx, |ui, _| {
            if let Some(cached) = ui.menu_lists.get(&scroll_key)
                && Arc::ptr_eq(&cached.tree, tree)
                && cached.parent == panel.parent
                && cached.from == panel.from
            {
                return (Rc::clone(&cached.ids), cached.revision);
            }
            let ids: Rc<[BookmarkId]> = tree
                .children(panel.parent.as_str())
                .iter()
                .skip(panel.from)
                .cloned()
                .collect();
            let revision = virtual_list::next_revision();
            ui.menu_lists.insert(
                scroll_key.clone(),
                MenuListCache {
                    tree: Arc::clone(tree),
                    parent: panel.parent.clone(),
                    from: panel.from,
                    ids: Rc::clone(&ids),
                    revision,
                },
            );
            (ids, revision)
        });
        let height = ctx
            .ui
            .read(cx)
            .rect(&format!("menu:{}", panel.level))
            .map(|r| r.h);
        let (x, y, max_height) =
            fit::place_menu(panel.anchor, panel.level, layer, fit::MENU_WIDTH, height);
        let child_open = panels
            .iter()
            .find(|p| p.level == panel.level + 1)
            .map(|p| p.parent.clone());
        let line_slot = match &spot {
            Some(Spot::Slot { parent, slot }) if parent == &panel.parent => {
                Some(slot.saturating_sub(panel.from))
            }
            _ => None,
        };
        let into = match &spot {
            Some(Spot::Into(id)) => Some(id.clone()),
            _ => None,
        };
        let has_links = panel.from == 0 && edits::folder_has_links(tree, panel.parent.as_str());
        let footer_room = if !has_links || cfg!(target_os = "windows") {
            0.0
        } else {
            fit::FOOTER_ROWS as f32 * fit::MENU_ROW + fit::ROW_INSET * 2.0
        };
        let dragging = ctx
            .ui
            .read(cx)
            .dragging
            .clone()
            .filter(|_| cx.has_active_drag());
        let dragged_at = dragging
            .as_ref()
            .and_then(|d| ids.iter().position(|id| id == d));
        let offsets = if cx.has_active_drag() && !*fading {
            fit::room_offsets(ids.len(), dragged_at, line_slot, fit::MENU_ROW)
        } else {
            vec![0.0; ids.len()]
        };
        let line_row =
            line_slot.and_then(|slot| (slot..ids.len()).find(|i| Some(*i) != dragged_at));
        let (slid, sliding) = ctx.ui.update(cx, |ui, _| {
            let mut sliding = false;
            let slid: Vec<f32> = ids
                .iter()
                .zip(&offsets)
                .map(|(id, offset)| {
                    let slide = ui
                        .slides
                        .entry(row_key(panel.level, id))
                        .or_insert_with(|| fit::Slide::at(*offset, now));
                    slide.retarget(*offset, now);
                    sliding |= slide.running(now);
                    slide.value(now)
                })
                .collect();
            (slid, sliding)
        });
        animating |= sliding;
        let opened_at = appear.get(&super::appear_key(panel)).copied();
        if opened_at.is_some()
            && PANEL_OPENED.with(|seen| {
                seen.borrow_mut().insert(scroll_key.clone(), opened_at) != Some(opened_at)
            })
        {
            virtual_list::forget(&scroll_key);
        }
        let scroll = virtual_list::scroll_handle(scroll_key.clone());
        let rows = virtual_list(scroll_key, &scroll)
            .items_with(revision, ids.len(), |index| {
                VirtualItem::new(
                    SharedString::from(ids[index].as_str().to_owned()),
                    fit::MENU_ROW,
                )
            })
            .render_all(cx.has_active_drag())
            .render(|index, _| {
                let id = &ids[index];
                menu_row(
                    ctx,
                    panel,
                    tree,
                    id,
                    child_open.as_ref() == Some(id),
                    into.as_ref() == Some(id),
                    line_row == Some(index),
                    RowMotion {
                        offset: slid.get(index).copied().unwrap_or(0.0),
                        hidden: dragged_at == Some(index),
                        line_top: if line_slot.is_some() && cx.has_active_drag() {
                            -fit::MENU_ROW / 2.0
                        } else {
                            0.0
                        },
                    },
                    window_handle,
                )
                .unwrap_or_else(|| div().flex_none().h(px(fit::MENU_ROW)).into_any_element())
            });
        let empty = ids
            .is_empty()
            .then(|| crate::primitives::list::empty_line("Empty", &p).h(px(fit::MENU_ROW)));
        let footer = (has_links && !cfg!(target_os = "windows")).then(|| {
            let makes = super::groups::makes_group(tree, &panel.parent);
            let mut items = Vec::new();
            for (id, glyph, title, mode) in [
                (
                    "folder-open-all",
                    "plus.app",
                    "Open All in New Tabs".to_owned(),
                    OpenAll::Tabs,
                ),
                (
                    "folder-open-window",
                    "macwindow.badge.plus",
                    "Open All in New Window".to_owned(),
                    OpenAll::Window,
                ),
                (
                    "folder-open-incognito",
                    "eyeglasses",
                    "Open All in Incognito Window".to_owned(),
                    OpenAll::Incognito,
                ),
            ] {
                let opener = ctx.clone();
                let folder = panel.parent.clone();
                items.push(action_row(ctx, id, glyph, title, false, move |cx| {
                    let urls: Vec<String> = opener
                        .tree()
                        .map(|tree| {
                            edits::folder_links(&tree, folder.as_str())
                                .into_iter()
                                .map(|(url, _)| url)
                                .collect()
                        })
                        .unwrap_or_default();
                    opener.open_links(urls, mode, FOLDER_MANY, cx)
                }));
            }
            let grouper = ctx.clone();
            let folder = panel.parent.clone();
            items.push(action_row(
                ctx,
                "folder-add-group",
                "sidebar.left",
                "Add to Sidebar as Group".to_owned(),
                !makes,
                move |_| {
                    super::add_folder_to_sidebar(
                        &grouper.host,
                        &folder,
                        &grouper.window,
                        &grouper.profile,
                    )
                },
            ));
            div()
                .pb(px(fit::ROW_INSET))
                .child(crate::primitives::controls::separator(&p))
                .children(items)
        });
        let closer = ctx.clone();
        let mover = ctx.clone();
        let dropper = ctx.clone();
        let tracked = panel.clone();
        let tracked_ids = ids.clone();
        let link_mover = ctx.clone();
        let link_dropper = ctx.clone();
        let link_tracked = panel.clone();
        let link_ids = ids.clone();
        let probe = if *fading {
            CoverProbe::default()
        } else {
            ctx.ui.update(cx, |ui, _| {
                ui.menu_covers
                    .entry(super::appear_key(panel))
                    .or_default()
                    .clone()
            })
        };
        let link_probe = probe.clone();
        let marker = probe.marker();
        if !*fading && (line_slot.is_some() || into.as_ref().is_some_and(|id| ids.contains(id))) {
            super::drag_aim::clear_covered_spot(
                ctx,
                &probe,
                spot.clone(),
                panel.level + 1,
                window,
                || ardia_telemetry::counts::count("bookmark_menu_covered_drop_markers"),
            );
        }
        let menu_key = format!("menu:{}", panel.level);
        let selector = format!("bookmark-folder-menu:{}", panel.level);
        let tail_line = line_slot.is_some() && line_row.is_none() && !ids.is_empty();
        out.push(
            deferred(
                anchored()
                    .position(point(
                        px(x - (1.0 - menu_scale(progress)) * fit::MENU_WIDTH / 2.0),
                        px(y - 4.0 * (1.0 - progress)
                            - (1.0 - menu_scale(progress)) * height.unwrap_or(0.0) / 2.0),
                    ))
                    .child(
                        crate::primitives::controls::popover(
                            SharedString::from(format!("bookmark-folder-menu-{}", panel.level)),
                            p.glass,
                            fit::MENU_WIDTH,
                            &p,
                        )
                        .debug_selector(move || selector)
                        .py(px(0.))
                        .opacity(progress)
                        .scale(menu_scale(progress))
                        .when(!*fading, |this| {
                            let panel_hover = ctx.clone();
                            this.child(measure(&ctx.ui, menu_key))
                                .on_hover(move |hovered, window, cx| {
                                    if *hovered {
                                        panel_hover.ui.update(cx, |ui, _| ui.cancel_hover());
                                    } else {
                                        schedule_leave_close(&panel_hover, window, cx);
                                    }
                                })
                                .on_mouse_down_out(move |event, window, cx| {
                                    if inside_any_panel(&closer, cx, event.position)
                                        || inside_bar_trigger(&closer.ui.read(cx), event.position)
                                    {
                                        return;
                                    }
                                    let closer = closer.clone();
                                    let position = event.position;
                                    let button = event.button;
                                    window.defer(cx, move |_, cx| {
                                        if inside_any_panel(&closer, cx, position)
                                            || inside_bar_trigger(&closer.ui.read(cx), position)
                                        {
                                            return;
                                        }
                                        closer.ui.update(cx, |ui, cx| {
                                            if !ui.menu_open() {
                                                return;
                                            }
                                            if button == MouseButton::Left {
                                                ui.close_all(true);
                                            } else {
                                                ui.close_all(false);
                                            }
                                            cx.notify();
                                        });
                                    });
                                })
                        })
                        .on_drag_move::<BarDrag>(move |event, window, cx| {
                            let inside = event.bounds.contains(&event.event.position)
                                && probe.uncovered_at(event.event.position, window);
                            let dragged = event.drag(cx).id.clone();
                            track_panel(
                                &mover,
                                &tracked,
                                &tracked_ids,
                                inside,
                                event.event.position,
                                Some(&dragged),
                                cx,
                            );
                        })
                        .on_drag_move::<gpui::ExternalItems>(move |event, window, cx| {
                            let inside = event.bounds.contains(&event.event.position)
                                && link_probe.uncovered_at(event.event.position, window);
                            track_panel(
                                &link_mover,
                                &link_tracked,
                                &link_ids,
                                inside,
                                event.event.position,
                                None,
                                cx,
                            );
                        })
                        .on_drop::<BarDrag>(move |drag, _, cx| {
                            super::drop_bookmark(&dropper, &drag.id, cx)
                        })
                        .on_drop::<gpui::ExternalItems>(move |items, _, cx| {
                            super::drop_links(&link_dropper, items, cx)
                        })
                        .child(
                            div()
                                .id(SharedString::from(format!(
                                    "bookmark-folder-scroll-{}",
                                    panel.level
                                )))
                                .max_h(px((max_height - footer_room).max(fit::MENU_ROW * 3.0)))
                                .overflow_y_scroll()
                                .track_scroll(&scroll)
                                .py(px(fit::ROW_INSET))
                                .child(rows)
                                .children(empty)
                                .when(tail_line, |this| {
                                    this.child(
                                        div().relative().h(px(0.)).child(
                                            div()
                                                .absolute()
                                                .left(px(fit::ROW_INSET + fit::ROW_PADDING))
                                                .right(px(fit::ROW_INSET + fit::ROW_PADDING))
                                                .top(px(fit::MENU_ROW / 2.0 - fit::DROP_LINE / 2.0))
                                                .h(px(fit::DROP_LINE))
                                                .rounded(px(ardia_theme::tokens::capsule(
                                                    fit::DROP_LINE,
                                                )))
                                                .bg(p.accent),
                                        ),
                                    )
                                }),
                        )
                        .children(footer)
                        .child(marker),
                    ),
            )
            .with_priority(4 + panel.level)
            .into_any_element(),
        );
    }
    ctx.ui.update(cx, |ui, _| {
        ui.menu_lists.retain(|key, _| {
            shown.iter().any(|(panel, _)| {
                format!(
                    "bookmark-folder:{}:{}",
                    ctx.window,
                    super::appear_key(panel)
                ) == *key
            })
        });
    });
    if animating {
        window.request_animation_frame();
    }
    out
}
