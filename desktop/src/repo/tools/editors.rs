use super::*;
use leviathan_core::{conflict::{self, Segment}, rebase};

pub(in crate::repo) struct Merge {
    path: String,
    original: String,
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
                let Segment::Conflict { ours, base, theirs, .. } = segments.into_iter().next()? else { return None };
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
            let file = ops::workdir(r)?.join(path);
            if !file.symlink_metadata()?.is_file() { return Err(Error::msg("Only regular files can be edited.")); }
            let text = std::fs::read_to_string(file)?;
            if text.contains('\0') { return Err(Error::msg("Use Ours or Theirs for a binary file.")); }
            Ok(text)
        }, move |s, original, w, cx| {
            let result = cx.new(|cx| InputState::new(w, cx).multi_line(true).line_number(true)
                .soft_wrap(false).default_value(original.clone()));
            cx.subscribe(&result, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) { cx.notify(); }
            }).detach();
            s.screen = Screen::Merge(Merge { path: file, original, result });
        });
    }

    pub(in crate::repo) fn save_merge(&mut self, stage: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Screen::Merge(editor) = &self.screen else { return };
        let content = editor.result.read(cx).value().to_string();
        if stage && content.lines().any(|l| l.starts_with("<<<<<<<") || l.starts_with(">>>>>>>")) {
            self.notice = Some(("Resolve every conflict marker before staging.".into(), AMBER));
            return;
        }
        let path = editor.path.clone();
        let original = editor.original.clone();
        self.read("Checking current file", w, cx, move |r| {
            let target = ops::workdir(r)?.join(&path);
            if !target.symlink_metadata()?.is_file() || std::fs::read_to_string(target)? != original {
                return Err(Error::msg("The file changed on disk. Reopen it before saving."));
            }
            Ok(path)
        }, move |s, file, w, cx| {
            s.run("Save result", Git::ConflictSave { file, content, stage, delete_orig: false }, w, cx);
        });
    }

    pub(super) fn editor_view(&self, editor: &Merge, cx: &Context<Self>) -> Div {
        let text = editor.result.read(cx).value();
        let (segments, _) = conflict::parse_text(&text);
        let mut conflicts = col().w(px(370.)).flex_none().gap_2().p_2().id("conflicts").overflow_y_scroll();
        let mut index = 0;
        for segment in segments {
            let Segment::Conflict { ours, base, theirs, ours_label, theirs_label } = segment else { continue };
            let mut choices = row();
            for choice in ["Ours", "Theirs", "Both", "Base"] {
                if choice == "Base" && base.is_none() { continue; }
                choices = choices.child(button(cx, choice, move |s, w, cx| {
                    if let Screen::Merge(editor) = &s.screen {
                        editor.result.update(cx, |input, cx| {
                            if let Some(next) = resolve(&input.value(), index, choice) {
                                input.set_value(next, w, cx);
                            }
                        });
                    }
                }));
            }
            let mut block = col().id(index).flex_none().gap_2().bg(rgb(PANEL)).p_2().child(choices)
                .child(label(format!("Ours · {ours_label}"), GREEN)).child(ours.join("\n"));
            if let Some(base) = base { block = block.child(label("Base", DIM)).child(base.join("\n")); }
            conflicts = conflicts.child(block.child(label(format!("Theirs · {theirs_label}"), BLUE)).child(theirs.join("\n")));
            index += 1;
        }
        col().flex_1().child(bar().child(label(format!("{} · {index} unresolved", editor.path), TEXT).flex_1())
            .child(button(cx, "Save", |s, w, cx| s.save_merge(false, w, cx)))
            .child(button(cx, "Save & mark resolved", |s, w, cx| s.save_merge(true, w, cx)).text_color(rgb(GREEN))))
            .child(div().flex().flex_1().min_h_0().child(conflicts)
                .child(div().flex_1().min_w_0().p_2().child(Input::new(&editor.result).h_full())))
    }

    pub(super) fn plan(&mut self, base: Option<String>, w: &Window, cx: &mut Context<Self>) {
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
            self.notice = Some(("Keep at least one commit. The first kept commit cannot be squashed or fixed up.".into(), AMBER));
            return;
        }
        if self.data.as_ref().and_then(|d| d.status.head_id.as_ref()) != Some(&plan.head) {
            self.notice = Some(("HEAD changed. Reopen the rebase plan.".into(), RED));
            return;
        }
        let mut steps = vec![];
        for todo in &plan.steps {
            let message = (todo.action == "reword").then(|| todo.message.read(cx).value().to_string());
            if message.as_ref().is_some_and(|s| s.trim().is_empty()) {
                self.notice = Some(("A reworded message cannot be empty.".into(), RED));
                return;
            }
            steps.push(rebase::Step { action: todo.action.into(), id: todo.id.clone(), message });
        }
        self.run("Interactive rebase", Git::RebaseInteractive { base: plan.base.clone(), steps }, w, cx);
    }

    pub(super) fn plan_view(&self, plan: &Plan, cx: &Context<Self>) -> Div {
        let mut list = col().id("rebase").overflow_y_scroll().p_3().gap_2();
        for (i, step) in plan.steps.iter().enumerate() {
            let mut actions = row().child(label(format!("⠿  {}", &step.id[..7]), BLUE).id("handle").cursor_move()
                .on_drag(DragStep(i, step.id[..7].into()), |drag, _, _, cx| cx.new(|_| DragLabel(drag.1.clone()))));
            for (title, to) in [("↑", i.saturating_sub(1)), ("↓", (i + 1).min(plan.steps.len() - 1))] {
                actions = actions.child(button(cx, title, move |s, _, _| {
                    if let Screen::Plan(p) = &mut s.screen { p.steps.swap(i, to); }
                }));
            }
            for action in ["pick", "reword", "edit", "squash", "fixup", "drop"] {
                actions = actions.child(button(cx, action, move |s, _, _| {
                    if let Screen::Plan(p) = &mut s.screen { p.steps[i].action = action; }
                }).when(step.action == action, |s| s.bg(rgb(ACTIVE)).text_color(rgb(BLUE))));
            }
            list = list.child(row().id(i).flex_none().child(actions)
                .drag_over::<DragStep>(|s, _, _, _| s.bg(rgb(ACTIVE)))
                .on_drop(cx.listener(move |s, drag: &DragStep, _, cx| {
                    if let Screen::Plan(plan) = &mut s.screen && drag.0 < plan.steps.len() {
                        let step = plan.steps.remove(drag.0);
                        plan.steps.insert(i, step);
                        cx.notify();
                    }
                }))
                .child(if step.action == "reword" { Input::new(&step.message).h(px(66.)).into_any_element() }
                    else { label(step.message.read(cx).value(), TEXT).flex_1().into_any_element() }));
        }
        col().flex_1().child(bar().child(label("Interactive rebase · oldest first · automatic stash", TEXT).flex_1())
            .child(button(cx, "Start rebase", Self::run_plan).text_color(rgb(AMBER)))).child(list)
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
