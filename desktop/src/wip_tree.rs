//! Working-tree file tree used by the WIP inspector. Folders auto-collapse
//! above `AUTO_COLLAPSE` files so huge untracked trees stay responsive.

use leviathan_core::status::FileEntry;

pub const AUTO_COLLAPSE: usize = 120;

#[derive(Clone, Debug)]
pub struct Folder {
    pub name: String,
    pub path: String,
    pub folders: Vec<Folder>,
    pub files: Vec<FileEntry>,
    pub file_count: usize,
}

impl Folder {
    pub fn all_folder_ids(&self) -> Vec<String> {
        let mut ids = vec![self.path.clone()];
        for child in &self.folders {
            ids.extend(child.all_folder_ids());
        }
        ids.into_iter().filter(|id| !id.is_empty()).collect()
    }

    pub fn all_files(&self) -> Vec<FileEntry> {
        let mut files = self.files.clone();
        for child in &self.folders {
            files.extend(child.all_files());
        }
        files
    }
}

#[derive(Clone, Debug)]
pub enum VisibleRow {
    Folder { path: String, name: String, depth: usize, expanded: bool, file_count: usize },
    File { file: FileEntry, depth: usize },
}

pub fn build(entries: &[FileEntry], descending: bool) -> Folder {
    let mut root = Folder { name: String::new(), path: String::new(), folders: vec![], files: vec![], file_count: 0 };
    for file in entries {
        insert(&mut root, file);
    }
    freeze(&mut root, descending);
    root
}

fn insert(folder: &mut Folder, file: &FileEntry) {
    let parts: Vec<&str> = file.path.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() <= 1 {
        folder.files.push(file.clone());
        return;
    }
    let mut current = folder;
    let mut acc = String::new();
    for dir in &parts[..parts.len() - 1] {
        acc = if acc.is_empty() { (*dir).to_string() } else { format!("{acc}/{dir}") };
        if let Some(i) = current.folders.iter().position(|f| f.name == *dir) {
            current = &mut current.folders[i];
        } else {
            current.folders.push(Folder {
                name: (*dir).to_string(), path: acc.clone(), folders: vec![], files: vec![], file_count: 0,
            });
            current = current.folders.last_mut().unwrap();
        }
    }
    current.files.push(file.clone());
}

fn freeze(folder: &mut Folder, descending: bool) {
    folder.folders.sort_by(|a, b| cmp(&a.name, &b.name, descending));
    folder.files.sort_by(|a, b| {
        let an = a.path.rsplit('/').next().unwrap_or(&a.path);
        let bn = b.path.rsplit('/').next().unwrap_or(&b.path);
        cmp(an, bn, descending)
    });
    for child in &mut folder.folders {
        freeze(child, descending);
    }
    folder.file_count = folder.files.len() + folder.folders.iter().map(|f| f.file_count).sum::<usize>();
}

fn cmp(a: &str, b: &str, descending: bool) -> std::cmp::Ordering {
    let ord = a.to_lowercase().cmp(&b.to_lowercase());
    if descending { ord.reverse() } else { ord }
}

pub fn default_collapsed(root: &Folder, file_count: usize) -> std::collections::HashSet<String> {
    if file_count > AUTO_COLLAPSE {
        root.all_folder_ids().into_iter().collect()
    } else {
        Default::default()
    }
}

pub fn visible_rows(root: &Folder, collapsed: &std::collections::HashSet<String>) -> Vec<VisibleRow> {
    let mut rows = Vec::new();
    walk(root, 0, collapsed, &mut rows);
    rows
}

fn walk(folder: &Folder, depth: usize, collapsed: &std::collections::HashSet<String>, rows: &mut Vec<VisibleRow>) {
    for child in &folder.folders {
        let expanded = !collapsed.contains(&child.path);
        rows.push(VisibleRow::Folder {
            path: child.path.clone(),
            name: child.name.clone(),
            depth,
            expanded,
            file_count: child.file_count,
        });
        if expanded {
            walk(child, depth + 1, collapsed, rows);
        }
    }
    for file in &folder.files {
        rows.push(VisibleRow::File { file: file.clone(), depth });
    }
}

pub fn sort_files(files: &[FileEntry], descending: bool) -> Vec<FileEntry> {
    let mut out = files.to_vec();
    out.sort_by(|a, b| cmp(&a.path, &b.path, descending));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file(path: &str) -> FileEntry {
        FileEntry { path: path.into(), old_path: None, status: "modified".into() }
    }

    #[test]
    fn tree_groups_nested_paths() {
        let root = build(&[file("src/a.rs"), file("src/b.rs"), file("README.md")], false);
        assert_eq!(root.files.len(), 1);
        assert_eq!(root.folders.len(), 1);
        assert_eq!(root.folders[0].file_count, 2);
        let rows = visible_rows(&root, &Default::default());
        assert!(matches!(rows[0], VisibleRow::Folder { ref name, .. } if name == "src"));
    }

    #[test]
    fn large_lists_start_collapsed() {
        let files: Vec<_> = (0..130).map(|i| file(&format!("pkg/f{i}.rs"))).collect();
        let root = build(&files, false);
        let collapsed = default_collapsed(&root, files.len());
        assert!(collapsed.contains("pkg"));
        let rows = visible_rows(&root, &collapsed);
        assert_eq!(rows.len(), 1);
    }
}
