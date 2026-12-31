//! Working-tree file tree used by the WIP inspector. Folders auto-collapse
//! above `AUTO_COLLAPSE` files so huge untracked trees stay responsive.

use leviathan_core::{diff::FileStat, status::FileEntry};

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

#[derive(Clone, Debug)]
pub struct CommitNode {
    pub name: String,
    pub path: String,
    pub file: Option<FileStat>,
    pub children: Vec<CommitNode>,
    pub file_count: usize,
}

#[derive(Clone, Debug)]
pub enum CommitVisible {
    Folder { path: String, name: String, depth: usize, expanded: bool, file_count: usize },
    File { file: FileStat, depth: usize },
}

pub fn build_commit(files: &[FileStat]) -> Vec<CommitNode> {
    let mut root = CommitNode { name: String::new(), path: String::new(), file: None, children: vec![], file_count: 0 };
    for file in files {
        insert_commit(&mut root, file);
    }
    freeze_commit(&mut root);
    root.children
}

fn insert_commit(node: &mut CommitNode, file: &FileStat) {
    insert_commit_parts(node, file, &file.path.split('/').filter(|p| !p.is_empty()).collect::<Vec<_>>());
}

fn insert_commit_parts(node: &mut CommitNode, file: &FileStat, parts: &[&str]) {
    if parts.is_empty() { return; }
    if parts.len() == 1 {
        node.children.push(CommitNode {
            name: parts[0].to_string(), path: file.path.clone(), file: Some(file.clone()), children: vec![], file_count: 1,
        });
        return;
    }
    let name = parts[0];
    let path = if node.path.is_empty() { name.to_string() } else { format!("{}/{}", node.path, name) };
    if let Some(i) = node.children.iter().position(|c| c.file.is_none() && c.name == name) {
        insert_commit_parts(&mut node.children[i], file, &parts[1..]);
    } else {
        let mut dir = CommitNode { name: name.to_string(), path, file: None, children: vec![], file_count: 0 };
        insert_commit_parts(&mut dir, file, &parts[1..]);
        node.children.push(dir);
    }
}

fn freeze_commit(node: &mut CommitNode) {
    for child in &mut node.children {
        freeze_commit(child);
    }
    node.children.sort_by(|a, b| {
        let ad = a.file.is_none();
        let bd = b.file.is_none();
        if ad != bd { return bd.cmp(&ad); }
        a.name.to_lowercase().cmp(&b.name.to_lowercase())
    });
    node.file_count = if node.file.is_some() { 1 } else { node.children.iter().map(|c| c.file_count).sum() };
}

pub fn directory_paths(files: &[FileStat]) -> std::collections::HashSet<String> {
    let mut dirs = std::collections::HashSet::new();
    for file in files {
        let parts: Vec<&str> = file.path.split('/').filter(|p| !p.is_empty()).collect();
        let mut path = String::new();
        for part in parts.iter().take(parts.len().saturating_sub(1)) {
            path = if path.is_empty() { (*part).to_string() } else { format!("{path}/{part}") };
            dirs.insert(path.clone());
        }
    }
    dirs
}

pub fn default_commit_expanded(files: &[FileStat]) -> std::collections::HashSet<String> {
    if files.len() > AUTO_COLLAPSE { Default::default() } else { directory_paths(files) }
}

pub fn visible_commit_rows(nodes: &[CommitNode], expanded: &std::collections::HashSet<String>) -> Vec<CommitVisible> {
    let mut rows = Vec::new();
    walk_commit(nodes, 0, expanded, &mut rows);
    rows
}

fn walk_commit(nodes: &[CommitNode], depth: usize, expanded: &std::collections::HashSet<String>, rows: &mut Vec<CommitVisible>) {
    for node in nodes {
        if let Some(file) = &node.file {
            rows.push(CommitVisible::File { file: file.clone(), depth });
        } else {
            let open = expanded.contains(&node.path);
            rows.push(CommitVisible::Folder {
                path: node.path.clone(), name: node.name.clone(), depth, expanded: open, file_count: node.file_count,
            });
            if open {
                walk_commit(&node.children, depth + 1, expanded, rows);
            }
        }
    }
}

pub fn folder_ids(root: &Folder) -> Vec<String> {
    root.folders.iter().flat_map(|f| f.all_folder_ids()).collect()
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

    fn stat(path: &str) -> FileStat {
        FileStat { path: path.into(), old_path: None, status: "modified".into(), additions: 1, deletions: 0 }
    }

    #[test]
    fn commit_tree_groups_nested_paths() {
        let nodes = build_commit(&[stat("src/a.rs"), stat("README.md")]);
        assert_eq!(nodes.len(), 2);
        assert!(nodes[0].file.is_none());
        assert_eq!(nodes[0].name, "src");
        let expanded = default_commit_expanded(&[stat("src/a.rs"), stat("README.md")]);
        let rows = visible_commit_rows(&nodes, &expanded);
        assert!(matches!(rows[0], CommitVisible::Folder { ref name, .. } if name == "src"));
        assert!(matches!(rows[1], CommitVisible::File { ref file, .. } if file.path == "src/a.rs"));
    }

    fn depth_of_commit(row: &CommitVisible) -> usize {
        match row {
            CommitVisible::Folder { depth, .. } | CommitVisible::File { depth, .. } => *depth,
        }
    }

    fn depth_of_wip(row: &VisibleRow) -> usize {
        match row {
            VisibleRow::Folder { depth, .. } | VisibleRow::File { depth, .. } => *depth,
        }
    }

    #[test]
    fn nested_tree_siblings_share_depth() {
        let files = [
            stat("desktop/src/repo/tools/editors.rs"),
            stat("desktop/src/repo/tools/actions.rs"),
            stat("desktop/src/repo/tools/automation.rs"),
            stat("desktop/src/repo.rs"),
            stat("docs/parity/macos-vs-desktop.md"),
        ];
        let expanded = default_commit_expanded(&files);
        let rows = visible_commit_rows(&build_commit(&files), &expanded);
        let depths: Vec<_> = rows.iter().map(|row| {
            let name = match row {
                CommitVisible::Folder { name, .. } => name.clone(),
                CommitVisible::File { file, .. } => file.path.rsplit('/').next().unwrap_or(&file.path).to_string(),
            };
            (name, depth_of_commit(row))
        }).collect();
        assert_eq!(depths, vec![
            ("desktop".into(), 0),
            ("src".into(), 1),
            ("repo".into(), 2),
            ("tools".into(), 3),
            ("actions.rs".into(), 4),
            ("automation.rs".into(), 4),
            ("editors.rs".into(), 4),
            ("repo.rs".into(), 2),
            ("docs".into(), 0),
            ("parity".into(), 1),
            ("macos-vs-desktop.md".into(), 2),
        ]);

        let wip_files = [
            file("desktop/src/repo/tools/editors.rs"),
            file("desktop/src/repo/tools/actions.rs"),
            file("desktop/src/repo.rs"),
            file("docs/parity/macos-vs-desktop.md"),
        ];
        let root = build(&wip_files, false);
        let wip_rows = visible_rows(&root, &Default::default());
        let wip_depths: Vec<_> = wip_rows.iter().map(|row| {
            let name = match row {
                VisibleRow::Folder { name, .. } => name.clone(),
                VisibleRow::File { file, .. } => file.path.rsplit('/').next().unwrap_or(&file.path).to_string(),
            };
            (name, depth_of_wip(row))
        }).collect();
        // WIP lists folders first, then files at the same folder depth.
        assert_eq!(wip_depths, vec![
            ("desktop".into(), 0),
            ("src".into(), 1),
            ("repo".into(), 2),
            ("tools".into(), 3),
            ("actions.rs".into(), 4),
            ("editors.rs".into(), 4),
            ("repo.rs".into(), 2),
            ("docs".into(), 0),
            ("parity".into(), 1),
            ("macos-vs-desktop.md".into(), 2),
        ]);
    }
}
