use super::*;
use crate::merge::{self, OutputSource, Side};
use gpui_component::IconNamed;
use leviathan_core::{conflict::{self, ConflictFile}, rebase};
use std::collections::HashMap;

pub(in crate::repo) struct Merge {
    path: String,
    original: String,
    data: ConflictFile,
    selections: HashMap<usize, Vec<Side>>,
    current: usize,
    manual: bool,
    result: Entity<InputState>,
}

struct Todo {
    id: String,
    action: &'static str,
    message: Entity<InputState>,
}

struct DragStep(usize, String);

pub(in crate::repo) struct Plan {
    base: Option<String>,
    head: String,
    steps: Vec<Todo>,
}

fn resolve(text: &str, index: usize, choice: &str) -> Option<String> {
    let mut lines = text.split_inclusive('\n');
    let mut offset = 0;
    let mut found = 0;
    while let Some(line) = lines.next() {
        let start = offset;
        offset += line.len();
        if !line.starts_with("<<<<<<<") { continue; }
        for line in lines.by_ref() {
            offset += line.len();
            if !line.starts_with(">>>>>>>") { continue; }
            if found == index {
                let (segments, newline) = conflict::parse_text(&text[start..offset]);
                let conflict::Segment::Conflict { ours, base, theirs, .. } = segments.into_iter().next()? else { return None };
                let picked = match choice {
                    "Ours" => ours,
                    "Theirs" => theirs,
                    "Both" => [ours, theirs].concat(),
                    "Base" => base?,
                    _ => return None,
                };
                let mut output = text[..start].to_string();
                output.push_str(&picked.join("\n"));
                if newline && !picked.is_empty() { output.push('\n'); }
                output.push_str(&text[offset..]);
                return Some(output);
            }
            found += 1;
            break;
        }
    }
    None
}

impl Repo {
    pub(in crate::repo) fn merge_editor(&mut self, file: String, w: &Window, cx: &mut Context<Self>) {
        let path = file.clone();
        self.read("Reading conflict", w, cx, move |r| {
            let work = ops::workdir(r)?.join(&path);
            if !work.symlink_metadata()?.is_file() { return Err(Error::msg("Only regular files can be edited.")); }
            let text = std::fs::read_to_string(&work)?;
            if text.contains('\0') { return Err(Error::msg("Use Ours or Theirs for a binary file.")); }
            let data = conflict::get(r, &path)?;
            Ok((text, data))
        }, move |s, (original, data), w, cx| {
            let (_, assembled) = merge::assemble(&data, &HashMap::new());
            let result = cx.new(|cx| InputState::new(w, cx).multi_line(true)
                .soft_wrap(false).default_value(assembled));
            cx.subscribe(&result, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) { cx.notify(); }
            }).detach();
            s.screen = Screen::Merge(Merge {
                path: file, original, data, selections: HashMap::new(), current: 0, manual: false, result,
            });
        });
    }

    fn refresh_merge_output(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Screen::Merge(editor) = &self.screen else { return };
        if editor.manual { return; }
        let (_, text) = merge::assemble(&editor.data, &editor.selections);
        editor.result.update(cx, |input, cx| input.set_value(text, w, cx));
    }

    pub(in crate::repo) fn save_merge(&mut self, stage: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Screen::Merge(editor) = &self.screen else { return };
        let content = editor.result.read(cx).value().to_string();
        if stage && !self.merge_markers_confirm && content.lines().any(|l| l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>")) {
            self.merge_markers_confirm = true;
            self.form_warning = Some("Unresolved conflicts remain. Save again to mark the file resolved anyway.".into());
            cx.notify();
            return;
        }
        self.merge_markers_confirm = false;
        self.form_warning = None;
        let path = editor.path.clone();
        let original = editor.original.clone();
        self.read("Checking current file", w, cx, move |r| {
            let target = ops::workdir(r)?.join(&path);
            if !target.symlink_metadata()?.is_file() || std::fs::read_to_string(target)? != original {
                return Err(Error::msg("The file changed on disk. Reopen it before saving."));
            }
            Ok(path)
        }, move |s, file, w, cx| {
            s.run("Save result", Git::ConflictSave { file, content, stage, delete_orig: crate::prefs::delete_orig() }, w, cx);
        });
    }

    fn merge_side_pane(&self, editor: &Merge, ours: bool, cx: &Context<Self>) -> Div {
        let accent = if ours { MERGE_A } else { MERGE_B };
        let badge = if ours { "A" } else { "B" };
        let branch = if ours {
            editor.data.ours_branch.clone().unwrap_or_else(|| "HEAD".into())
        } else {
            editor.data.theirs_branch.clone().unwrap_or_else(|| "theirs".into())
        };
        let commit = if ours { editor.data.ours_commit.clone() } else { editor.data.theirs_commit.clone() };
        let rows = merge::side_rows(&editor.data, ours);
        let mut list = col().id(if ours { "ours-pane" } else { "theirs-pane" }).overflow_y_scroll().flex_1();
        for (i, row_data) in rows.iter().enumerate() {
            let selected = row_data.conflict.is_some_and(|seg| editor.selections.get(&seg).is_some_and(|s| s.contains(&if ours { Side::Ours } else { Side::Theirs })));
            let current = row_data.ordinal == Some(editor.current);
            let conflict = row_data.conflict;
            let ordinal = row_data.ordinal;
            let mut line = row().id(i).h(px(DIFF_ROW)).w_full()
                .child(div().w(px(3.)).h_full().bg(rgb(if conflict.is_some() { accent } else { SURFACE() })))
                .child(label(row_data.line_number.map(|n| n.to_string()).unwrap_or_default(), DIM()).w(px(36.)).text_xs().font_family(mono_font()))
                .child(label(if row_data.placeholder { "(no lines on this side)".into() } else { row_data.text.clone() }, if row_data.placeholder { DIM() } else { TEXT() })
                    .font_family(mono_font()).text_xs().flex_1());
            if conflict.is_some() {
                line = line.bg(rgb(mix(SURFACE(), accent, if selected { 0.25 } else if current { 0.17 } else { 0.12 })))
                    .cursor_pointer()
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if let Screen::Merge(editor) = &mut s.screen {
                            if let Some(seg) = conflict {
                                merge::toggle(&mut editor.selections, seg, if ours { Side::Ours } else { Side::Theirs });
                                if let Some(ord) = ordinal { editor.current = ord; }
                            }
                        }
                        s.refresh_merge_output(w, cx);
                        cx.notify();
                    }));
            }
            if row_data.first && conflict.is_some() {
                line = line.child(label(if selected { "☑" } else { "☐" }, accent).text_xs().px_1());
            }
            list = list.child(line);
        }
        col().flex_1().min_w_0()
            .child(row().flex_none().h(px(32.)).px_2().gap_2().bg(rgb(PANEL())).border_b_1().border_color(rgb(LINE()))
                .child(div().px_1().rounded_sm().border_1().border_color(rgb(accent)).text_color(rgb(accent)).text_xs().font_weight(FontWeight::BOLD).child(badge))
                .child(label(commit.map(|c| format!("Commit {c} on")).unwrap_or_else(|| format!("Side {badge}")), DIM()).text_xs())
                .child(label(branch, accent).text_xs().font_weight(FontWeight::SEMIBOLD)))
            .child(list)
    }

    pub(super) fn editor_view(&self, editor: &Merge, cx: &Context<Self>) -> Div {
        let conflicts = merge::conflict_indices(&editor.data);
        let unresolved = conflicts.iter().filter(|i| editor.selections.get(i).is_none_or(|s| s.is_empty())).count();
        let (output_rows, _) = merge::assemble(&editor.data, &editor.selections);
        let mut output = col().id("merge-output").overflow_y_scroll().flex_1();
        if editor.manual {
            output = col().id("merge-output-edit").flex_1().p_2().child(Input::new(&editor.result).h_full());
        } else {
            for (i, row_data) in output_rows.iter().enumerate() {
                let accent = match row_data.source {
                    OutputSource::Common => None,
                    OutputSource::Ours => Some(MERGE_A),
                    OutputSource::Theirs => Some(MERGE_B),
                    OutputSource::Unresolved => Some(MERGE_UNRESOLVED),
                };
                output = output.child(row().id(("out", i)).h(px(DIFF_ROW)).w_full()
                    .when_some(accent, |s, c| s.bg(rgb(mix(SURFACE(), c, if row_data.source == OutputSource::Unresolved { 0.26 } else { 0.18 }))))
                    .child(div().w(px(3.)).h_full().bg(rgb(accent.unwrap_or(SURFACE()))))
                    .child(label(row_data.line_number.map(|n| n.to_string()).unwrap_or_default(), DIM()).w(px(40.)).text_xs().font_family(mono_font()))
                    .child(label(if row_data.placeholder { "(unresolved conflict)".into() } else { row_data.text.clone() }, TEXT()).font_family(mono_font()).text_xs().flex_1()));
            }
        }
        col().flex_1().min_h_0()
            .child(bar()
                .child(icon_text_button(cx, "merge-back", gpui_component::IconName::ChevronLeft.path(), "Graph", "Back to graph", |s, w, _| s.back(w)))
                .child(label(file_name(&editor.path).to_string(), TEXT()).font_weight(FontWeight::SEMIBOLD))
                .child(label(format!("({} conflict{})", editor.data.conflicts, if editor.data.conflicts == 1 { "" } else { "s" }), DIM()).text_xs().flex_1())
                .child(button(cx, "Open", {
                    let path = std::path::Path::new(&self.info.path).join(&editor.path).to_string_lossy().into_owned();
                    move |_, _, _| {
                        #[cfg(target_os = "macos")]
                        let _ = std::process::Command::new("open").arg(&path).spawn();
                        #[cfg(target_os = "windows")]
                        let _ = std::process::Command::new("cmd").args(["/C", "start", "", &path]).spawn();
                        #[cfg(not(any(target_os = "macos", target_os = "windows")))]
                        let _ = std::process::Command::new("xdg-open").arg(&path).spawn();
                    }
                }))
                .child(button(cx, "Reload", {
                    let path = editor.path.clone();
                    move |s, w, cx| s.merge_editor(path.clone(), w, cx)
                }))
                .child(button(cx, "Save", |s, w, cx| s.save_merge(true, w, cx)).bg(rgb(mix(SURFACE(), ADDED(), 0.45)))))
            .when_some(self.form_warning.clone(), |s, warning| {
                s.child(plain(warning, AMBER()).px_3().py_1().text_sm())
            })
            .child(div().flex().flex_1().min_h_0()
                .child(self.merge_side_pane(editor, true, cx))
                .child(div().w(px(1.)).bg(rgb(LINE())))
                .child(self.merge_side_pane(editor, false, cx)))
            .child(col().h(px(220.)).flex_none().border_t_1().border_color(rgb(LINE()))
                .child(row().flex_none().h(px(34.)).px_3().gap_2().bg(rgb(PANEL()))
                    .child(label("Output", TEXT()).font_weight(FontWeight::SEMIBOLD).flex_1())
                    .child(label(format!("conflict {} of {} · {unresolved} unresolved", editor.current + 1, conflicts.len().max(1)), MERGE_A).text_xs())
                    .child(button(cx, "↑", |s, _, cx| {
                        if let Screen::Merge(e) = &mut s.screen {
                            let n = merge::conflict_indices(&e.data).len().max(1);
                            e.current = (e.current + n - 1) % n;
                        }
                        cx.notify();
                    }))
                    .child(button(cx, "↓", |s, _, cx| {
                        if let Screen::Merge(e) = &mut s.screen {
                            let n = merge::conflict_indices(&e.data).len().max(1);
                            e.current = (e.current + 1) % n;
                        }
                        cx.notify();
                    }))
                    .child(button(cx, if editor.manual { "Preview" } else { "Edit" }, |s, _, cx| {
                        if let Screen::Merge(e) = &mut s.screen { e.manual = !e.manual; }
                        cx.notify();
                    }))
                    .child(button(cx, "Reset", |s, w, cx| {
                        if let Screen::Merge(e) = &mut s.screen {
                            e.selections.clear();
                            e.manual = false;
                        }
                        s.refresh_merge_output(w, cx);
                        cx.notify();
                    })))
                .child(output))
    }

    pub(in crate::repo) fn plan(&mut self, base: Option<String>, w: &Window, cx: &mut Context<Self>) {
        let start = base.clone();
        self.read("Planning rebase", w, cx, move |r| {
            Ok((r.head()?.peel_to_commit()?.id().to_string(), rebase::plan(r, start.as_deref())?))
        }, move |s, (head, data), w, cx| {
            let steps = data.commits.into_iter().map(|c| Todo {
                id: c.id, action: "pick", message: input(cx, w, "Commit message", &c.message, 2),
            }).collect();
            s.screen = Screen::Plan(Plan { base, head, steps });
        });
    }

    fn run_plan(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Screen::Plan(plan) = &self.screen else { return };
        if !plan.steps.iter().find(|s| s.action != "drop").is_some_and(|s| matches!(s.action, "pick" | "reword" | "edit")) {
            self.form_warning = Some("Keep at least one commit. The first kept commit cannot be squashed or fixed up.".into());
            cx.notify();
            return;
        }
        if self.data.as_ref().and_then(|d| d.status.head_id.as_ref()) != Some(&plan.head) {
            self.show_error("HEAD changed. Reopen the rebase plan.", w, cx);
            return;
        }
        let mut steps = vec![];
        for todo in &plan.steps {
            let message = (todo.action == "reword").then(|| todo.message.read(cx).value().to_string());
            if message.as_ref().is_some_and(|s| s.trim().is_empty()) {
                self.form_warning = Some("A reworded message cannot be empty.".into());
                cx.notify();
                return;
            }
            steps.push(rebase::Step { action: todo.action.into(), id: todo.id.clone(), message });
        }
        self.run("Interactive rebase", Git::RebaseInteractive { base: plan.base.clone(), steps }, w, cx);
    }

    pub(super) fn plan_view(&self, plan: &Plan, cx: &Context<Self>) -> Div {
        let mut list = col().id("rebase").overflow_y_scroll().p_3().gap_1();
        for (i, step) in plan.steps.iter().enumerate() {
            let action_color = match step.action {
                "reword" => RENAMED(),
                "squash" | "fixup" => lane(4),
                "drop" => REMOVED(),
                "edit" => MODIFIED(),
                _ => TEXT(),
            };
            let mut pills = row().gap_1();
            for action in ["pick", "reword", "edit", "squash", "fixup", "drop"] {
                let on = step.action == action;
                pills = pills.child(div().id(SharedString::from(format!("todo-{i}-{action}")))
                    .px_1p5().h(px(20.)).rounded_sm().text_xs().cursor_pointer()
                    .when(on, |s| s.bg(rgb(ACTIVE())).text_color(rgb(action_color)).font_weight(FontWeight::SEMIBOLD))
                    .when(!on, |s| s.text_color(rgb(DIM())).hover(|s| s.bg(rgb(HOVER()))))
                    .child(action)
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if let Screen::Plan(p) = &mut s.screen { p.steps[i].action = action; }
                        cx.notify();
                    })));
            }
            list = list.child(row().id(i).flex_none().h(px(if step.action == "reword" { 72. } else { 32. })).px_2().gap_2()
                .rounded_md().border_1().border_color(rgb(LINE()))
                .when(step.action == "drop", |s| s.opacity(0.55))
                .drag_over::<DragStep>(|s, _, _, _| s.bg(rgb(ACTIVE())))
                .on_drop(cx.listener(move |s, drag: &DragStep, _, cx| {
                    if let Screen::Plan(plan) = &mut s.screen && drag.0 < plan.steps.len() {
                        let step = plan.steps.remove(drag.0);
                        plan.steps.insert(i, step);
                        cx.notify();
                    }
                }))
                .child(label("⠿", DIM()).id(SharedString::from(format!("handle-{i}"))).cursor_move()
                    .on_drag(DragStep(i, step.id[..7].into()), |drag, _, _, cx| cx.new(|_| DragLabel(drag.1.clone()))))
                .child(label(step.id[..7.min(step.id.len())].to_string(), ACCENT()).font_family(mono_font()).text_xs().w(px(62.)).flex_none())
                .child(pills)
                .child(if step.action == "reword" { Input::new(&step.message).h(px(66.)).flex_1().into_any_element() }
                    else { label(step.message.read(cx).value(), TEXT()).flex_1().into_any_element() }));
        }
        col().flex_1().child(bar().child(label("Interactive rebase · oldest first · drag to reorder · automatic stash", TEXT()).flex_1())
            .child(button(cx, "Start rebase", Self::run_plan).text_color(rgb(AMBER()))))
            .when_some(self.form_warning.clone(), |s, warning| {
                s.child(plain(warning, AMBER()).px_3().py_1().text_sm())
            })
            .child(list)
    }
}

#[cfg(test)]
mod tests {
    use super::resolve;

    #[test]
    fn resolve_preserves_manual_edits_and_final_newline() {
        let original = "edit\n<<<<<<< A\na\n||||||| base\nb\n=======\nc\n>>>>>>> B\nend";
        assert_eq!(resolve(original, 0, "Base").unwrap(), "edit\nb\nend");
        assert_eq!(resolve(original, 0, "Both").unwrap(), "edit\na\nc\nend");
        assert_eq!(resolve("<<<<<<< A\n=======\nc\n>>>>>>> B\n", 0, "Ours").unwrap(), "");
    }
}
