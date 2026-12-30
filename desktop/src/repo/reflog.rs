//! Reflog list matching the macOS SwiftUI layout: header picker, two-line rows,
//! selection driving the inspector, and a right-click action menu.
use super::*;
use gpui_component::button::{Button, ButtonGroup, ButtonVariants};
use gpui_component::menu::{DropdownMenu, PopupMenu, PopupMenuItem};
use gpui_component::Selectable;
use menus::{act, copy_item, with_menu};

const ROW_HEIGHT: f32 = 52.;

fn short_sha(id: &str) -> &str {
    &id[..id.len().min(8)]
}

fn reflog_date(seconds: i64) -> String {
    chrono::DateTime::from_timestamp(seconds, 0)
        .map(|d| d.with_timezone(&chrono::Local).format("%-d %b %Y at %H:%M:%S").to_string())
        .unwrap_or_default()
}

fn recovery_title(message: &str) -> Option<&'static str> {
    if message.starts_with("reset:") { Some("Recover Pre-Reset State…") }
    else if message.starts_with("commit (amend):") { Some("Recover Original Commit…") }
    else if message.starts_with("rebase (start):") || message.starts_with("rebase (finish): refs/heads/") {
        Some("Recover Pre-Rebase Tip…")
    } else { None }
}

fn rewritten_targets(entries: &[leviathan_core::reflog::ReflogEntry]) -> HashSet<String> {
    entries.iter().filter_map(|entry| {
        let old = entry.previous.as_ref()?;
        if entry.message.starts_with("commit (amend):") || entry.message.starts_with("rebase (finish): refs/heads/") {
            Some(old.clone())
        } else { None }
    }).collect()
}

fn ref_label(name: &str) -> String {
    name.strip_prefix("refs/heads/").unwrap_or(name).to_string()
}

impl Repo {
    pub(super) fn show_graph_from_reflog(&mut self, w: &mut Window) {
        self.cancel_read();
        self.screen = Screen::Main;
        self.patch = None;
        self.reflog_picker_open = false;
        self.focus.focus(w);
    }

    fn select_reflog_entry(&mut self, index: usize, w: &mut Window, cx: &mut Context<Self>) {
        let Screen::Reflog(_, log) = &self.screen else { return };
        let Some(entry) = log.entries.get(index) else { return };
        self.reflog_selection = Some(index);
        if entry.available {
            let id = entry.target.clone();
            self.selected_id = Some(id.clone());
            self.focus.focus(w);
            self.read("Reading commit", w, cx, move |r| diff::commit_detail(r, &id),
                |s, detail, _, _| s.selection = Selection::Commit(detail));
        } else {
            cx.notify();
        }
    }

    fn compare_from_reflog(&mut self, from: String, to: String, w: &Window, cx: &mut Context<Self>) {
        let ignore = self.ignore;
        self.read("Comparing", w, cx, move |r| diff::compare(r, &from, &to, ignore),
            |s, data, _, _| {
                s.selected_id = Some(data.to_id.clone());
                s.selection = Selection::Compare(data);
            });
    }

    fn open_reflog_restore(&mut self, id: String, w: &Window, cx: &mut Context<Self>) {
        let target = id.clone();
        self.read("Listing files", w, cx, move |r| leviathan_core::reflog::files(r, &target),
            move |s, files, _, _| s.screen = Screen::Restore(id, files));
    }

    pub(super) fn reflog_view(&self, cx: &Context<Self>) -> Div {
        let Screen::Reflog(name, log) = &self.screen else { return col().flex_1() };
        let current = name.clone();
        let display = ref_label(name);
        let branches: Vec<(String, String)> = self.data.as_ref().map(|d| {
            d.refs.local.iter().map(|b| (b.name.clone(), b.full_name.clone())).collect()
        }).unwrap_or_default();

        let header = row().flex_none().h(px(38.)).px_3().gap_2().bg(rgb(PANEL())).border_b_1().border_color(rgb(LINE()))
            .child(
                ButtonGroup::new("graph-reflog").outline().compact()
                    .child(Button::new("mode-graph").label("Graph"))
                    .child(Button::new("mode-reflog").label("Reflog").selected(true))
                    .on_click(cx.listener(|s, clicks: &Vec<usize>, w, cx| {
                        if clicks.contains(&0) {
                            s.show_graph_from_reflog(w);
                            cx.notify();
                        }
                    })),
            )
            .child(button(cx, format!("{display} ▾"), |s, _, cx| {
                s.reflog_picker_open = !s.reflog_picker_open;
                cx.notify();
            }))
            .child(div().flex_1())
            .child(label(format!("{} entries", log.total), DIM()).text_xs());

        let mut root = col().flex_1().min_h_0().child(header);
        if self.reflog_picker_open {
            let mut picker = col().id("reflog-picker").flex_none().mx_3().mb_1().p_1().gap_0p5()
                .rounded_md().border_1().border_color(rgb(LINE())).bg(rgb(PANEL())).max_h(px(220.)).overflow_y_scroll();
            picker = picker.child(button(cx, "HEAD", |s, w, cx| {
                s.reflog_picker_open = false;
                s.reflog_limit = 500;
                s.reflog_selection = None;
                s.reflog("HEAD".into(), w, cx);
            }).when(current == "HEAD", |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
            for (label_text, full) in branches {
                let on = current == full;
                picker = picker.child(button(cx, label_text, move |s, w, cx| {
                    s.reflog_picker_open = false;
                    s.reflog_limit = 500;
                    s.reflog_selection = None;
                    s.reflog(full.clone(), w, cx);
                }).when(on, |s| s.bg(rgb(ACTIVE())).text_color(rgb(ACCENT()))));
            }
            root = root.child(picker);
        }
        if log.entries.is_empty() {
            return root.child(col().flex_1().items_center().justify_center().gap_1()
                .child(plain("No reflog entries", TEXT()).font_weight(FontWeight::SEMIBOLD))
                .child(plain(format!("No local updates recorded for {current}."), DIM()).text_sm()));
        }
        let count = log.entries.len();
        let load_more = log.total > count;
        let list_len = count + load_more as usize;
        let selected = self.reflog_selection;
        root.child(uniform_list("reflog", list_len, cx.processor({
            move |s, range: std::ops::Range<usize>, _, cx| {
                let Screen::Reflog(name, log) = &s.screen else { return vec![] };
                let rewritten = rewritten_targets(&log.entries);
                let head = s.data.as_ref().and_then(|d| d.status.head_id.clone());
                range.map(|i| {
                    if i >= log.entries.len() {
                        let name = name.clone();
                        return row().id("reflog-load-more").w_full().h(px(ROW_HEIGHT)).px_3()
                            .child(button(cx, "Load More", move |s, w, cx| {
                                s.reflog_limit += 500;
                                s.reflog(name.clone(), w, cx);
                            })).into_any_element();
                    }
                    s.reflog_row(i, name, &log.entries[i], selected == Some(i), head.as_deref(), rewritten.contains(&log.entries[i].target), cx)
                }).collect::<Vec<_>>()
            }
        })).with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained).flex_1())
    }

    fn reflog_row(
        &self, index: usize, name: &str, entry: &leviathan_core::reflog::ReflogEntry,
        selected: bool, head: Option<&str>, rewritten: bool, cx: &Context<Self>,
    ) -> AnyElement {
        let message = if entry.message.is_empty() { "Reference updated".to_string() } else { entry.message.clone() };
        let is_head = head == Some(entry.target.as_str());
        let recovery = entry.previous.as_ref().and(recovery_title(&entry.message));
        let status_color = if !entry.available { DIM() }
            else if entry.unreachable { MODIFIED() }
            else if rewritten { MODIFIED() }
            else if is_head { ADDED() }
            else { MUTED() };
        let meta = row().gap_2()
            .child(label(format!("@{{{}}}  {}", entry.index, short_sha(&entry.target)), DIM()).font_family(mono_font()).text_xs())
            .child(label(entry.actor.clone(), DIM()).text_xs());

        let mut top = row().gap_2()
            .child(label(message, TEXT()).flex_1().font_weight(FontWeight::SEMIBOLD).text_sm());
        if is_head { top = top.child(pill("HEAD", ACCENT(), true)); }
        if rewritten { top = top.child(label("Rewritten", DIM()).text_xs()); }
        if !entry.available {
            top = top.child(label("Unavailable", DIM()).text_xs());
        } else if entry.unreachable {
            top = top.child(label("Unreachable", MODIFIED()).text_xs());
        }
        if recovery.is_some() {
            top = top.child(icon("icons/undo.svg", 13., DIM()));
        }

        let entity = cx.entity();
        let more_entry = entry.clone();
        let more_name = name.to_string();
        let more = Button::new(("reflog-more", index)).icon(gpui_component::IconName::Ellipsis).ghost().compact()
            .dropdown_menu({
                let entity = entity.clone();
                move |menu, w, cx| {
                    let model = entity.read(cx).menu_model();
                    model.reflog_menu(menu, more_name.clone(), more_entry.clone(), entity.clone(), w, cx)
                }
            });

        let row_entry = entry.clone();
        let row_name = name.to_string();
        let item = col().id(("reflog", index)).w_full().flex_none().h(px(ROW_HEIGHT)).px_3().justify_center().gap_0p5()
            .cursor_pointer()
            .when(selected, |s| s.bg(rgb(ACTIVE())))
            .when(!selected, |s| s.hover(|s| s.bg(rgb(HOVER()))))
            .border_b_1().border_color(rgb(LINE()))
            .on_click(cx.listener(move |s, _, w, cx| s.select_reflog_entry(index, w, cx)))
            .child(row().w_full().gap_2()
                .child(col().flex_1().min_w_0().child(top).child(meta))
                .child(label(reflog_date(entry.timestamp), DIM()).flex_none().text_xs())
                .child(div().size(px(10.)).rounded_full().flex_none().bg(rgb(status_color)))
                .child(more));
        with_menu(item, {
            move |menu, w, cx| {
                let model = entity.read(cx).menu_model();
                model.reflog_menu(menu, row_name.clone(), row_entry.clone(), entity.clone(), w, cx)
            }
        }).into_any_element()
    }

}

impl MenuModel {
    fn reflog_menu(
        &self, mut menu: PopupMenu, name: String, entry: leviathan_core::reflog::ReflogEntry,
        repo: Entity<Repo>, w: &mut Window, cx: &mut Context<PopupMenu>,
    ) -> PopupMenu {
        let id = entry.target.clone();
        if entry.available {
            let branch = id.clone();
            menu = menu.item(act(repo.clone(), "Create Branch Here…", move |s, w, cx| s.new_branch(&branch, w, cx)));
        }
        if let (Some(previous), Some(title)) = (entry.previous.clone(), recovery_title(&entry.message)) {
            menu = menu.item(act(repo.clone(), title, move |s, w, cx| s.new_branch(&previous, w, cx)));
        }
        if let Some(from) = entry.message.strip_prefix("checkout: moving from ").and_then(|rest| rest.split_once(" to ").map(|(from, _)| from.to_string()))
            && self.data.as_ref().is_some_and(|d| d.refs.local.iter().any(|b| !b.is_head && b.name == from))
        {
            let target = from.clone();
            menu = menu.item(act(repo.clone(), format!("Switch Back to {from}"), move |s, w, cx| {
                s.run("Checkout", Git::Checkout { target: target.clone(), remote: false, auto_stash: true }, w, cx);
            }));
        }
        if entry.available {
            menu = menu.separator();
            let visible = self.data.as_ref().is_some_and(|d| d.graph.rows.iter().any(|r| r.id == id));
            if visible {
                let jump = id.clone();
                menu = menu.item(act(repo.clone(), "Show in Graph", move |s, w, cx| s.inspect(jump.clone(), false, w, cx)));
            } else {
                menu = menu.item(PopupMenuItem::new("Show in Graph").disabled(true));
            }
            if let Some(head) = self.data.as_ref().and_then(|d| d.status.head_id.clone()) && head != id {
                let from = id.clone();
                menu = menu.item(act(repo.clone(), "Compare with HEAD", move |s, w, cx| {
                    s.compare_from_reflog(from.clone(), head.clone(), w, cx);
                }));
            }
            if let Some(previous) = entry.previous.clone() {
                let to = id.clone();
                menu = menu.item(act(repo.clone(), "Show Changes from Previous Entry", move |s, w, cx| {
                    s.compare_from_reflog(previous.clone(), to.clone(), w, cx);
                }));
            }
        }
        menu = menu.item(copy_item(repo.clone(), "Copy Commit SHA", id.clone()));
        menu = menu.item(copy_item(repo.clone(), "Copy Reflog Reference", format!("{name}@{{{}}}", entry.index)));
        if entry.available {
            menu = menu.separator();
            let tag = id.clone();
            menu = menu.item(act(repo.clone(), "Create Tag Here…", move |s, w, cx| s.new_tag(&tag, w, cx)));
            let checkout = id.clone();
            menu = menu.item(act(repo.clone(), "Check Out Commit (Detached HEAD)…", move |s, w, cx| {
                s.run("Checkout", Git::Checkout { target: checkout.clone(), remote: false, auto_stash: true }, w, cx);
            }));
            let cherry = id.clone();
            menu = menu.item(act(repo.clone(), "Cherry-pick Commit", move |s, w, cx| {
                s.run("Cherry-pick", Git::CherryPick { id: cherry.clone(), no_commit: false }, w, cx);
            }));
            let restore = id.clone();
            menu = menu.item(act(repo.clone(), "Restore Files from Here…", move |s, w, cx| {
                s.open_reflog_restore(restore.clone(), w, cx);
            }));
            menu = menu.separator();
            let reset_repo = repo.clone();
            menu = menu.submenu("Reset Current Branch to Here", w, cx, move |menu, _, _| {
                let mut menu = menu;
                for (title, mode) in [
                    ("Soft — Keep Changes Staged", "soft"),
                    ("Mixed — Unstage Changes", "mixed"),
                    ("Hard — Discard Changes…", "hard"),
                ] {
                    let id = id.clone();
                    menu = menu.item(act(reset_repo.clone(), title, move |s, w, cx| {
                        s.run("Reset", Git::Reset { target: id.clone(), mode: mode.into() }, w, cx);
                    }));
                }
                menu
            });
        }
        menu
    }
}
