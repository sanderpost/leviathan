//! One journal per open worktree. Only completed mutations enter the journal.
use crate::{action::Action, error::{Error, Result}, ops::OpOutput};
use std::collections::VecDeque;

struct Entry {
    label: String,
    action: Action,
    inverse: Vec<Action>,
    next: usize,
}

pub struct Journal {
    path: String,
    undo: VecDeque<Entry>,
    redo: Vec<Entry>,
}

impl Journal {
    pub fn new(path: String) -> Self {
        Self { path, undo: VecDeque::new(), redo: Vec::new() }
    }

    pub fn undo_label(&self) -> Option<&str> {
        self.undo.back().map(|e| e.label.as_str())
    }

    pub fn redo_label(&self) -> Option<&str> {
        self.redo.last().map(|e| e.label.as_str())
    }

    pub fn run(&mut self, action: Action, label: String, inverse: Vec<Action>) -> Result<OpOutput> {
        self.execute(Entry { label, action, inverse, next: 0 })
    }

    fn execute(&mut self, mut entry: Entry) -> Result<OpOutput> {
        let previous = if matches!(entry.action, Action::Commit { .. }) {
            crate::open(&self.path)?.head().ok().and_then(|h| h.target()).map(|id| id.to_string())
        } else {
            None
        };
        let out = entry.action.clone().run(&self.path)?;
        // Rebuild these inverses after every redo, especially the new backup ID.
        if let Some(backup) = &out.backup {
            entry.inverse = [Action::BackupRestore { backup: backup.clone() }].into();
        } else if let (Some(target), Action::Commit { amend, message, .. }) = (previous, &entry.action) {
            entry.inverse = [Action::Reset { target, mode: "soft".into() }].into();
            if !amend {
                if let Some(parent) = out.parents.as_ref().and_then(|p| p.get(1)) {
                    entry.inverse.push(Action::MergeResume { target: parent.clone(), message: Some(message.clone()) });
                }
            }
        }
        if !entry.inverse.is_empty() {
            // Only a newly recorded undoable action invalidates redo.
            self.redo.clear();
            self.undo.push_back(entry);
            if self.undo.len() > 50 { self.undo.pop_front(); }
        }
        Ok(out)
    }

    pub fn undo(&mut self) -> Result<OpOutput> {
        let entry = self.undo.back_mut().ok_or_else(|| Error::msg("Nothing to undo"))?;
        let mut out = OpOutput::default();
        // If an inverse fails, resume at the failed step, not the first one.
        while let Some(step) = entry.inverse.get(entry.next) {
            out = step.clone().run(&self.path)?;
            entry.next += 1;
        }
        entry.next = 0;
        self.redo.push(self.undo.pop_back().unwrap());
        Ok(out)
    }

    pub fn redo(&mut self) -> Result<OpOutput> {
        let entry = self.redo.last().ok_or_else(|| Error::msg("Nothing to redo"))?;
        let out = self.execute(Entry {
            label: entry.label.clone(),
            action: entry.action.clone(),
            inverse: entry.inverse.clone(),
            next: 0,
        })?;
        self.redo.pop();
        Ok(out)
    }
}
