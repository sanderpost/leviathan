//! Commit graph with lane layout.
//!
//! Each row describes the line segments in its top half (entering from the row
//! above into the node) and bottom half (leaving the node towards the row below),
//! so the UI can draw every row independently inside a lazily rendered list.
use crate::error::Result;
use git2::{Oid, Repository, Sort};
use serde::Serialize;
use serde_json::{json, Value};
use std::collections::HashMap;

#[derive(Serialize, Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edge {
    pub from: usize,
    pub to: usize,
    pub color: usize,
}

#[derive(Serialize, Clone, Debug)]
pub struct RefLabel {
    pub name: String,
    /// head | local | remote | tag
    pub kind: String,
    pub is_current: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub worktree_path: Option<String>,
}

#[derive(Serialize, Debug)]
pub struct GraphRow {
    pub id: String,
    pub short_id: String,
    pub summary: String,
    pub author: String,
    pub email: String,
    pub time: i64,
    pub parents: Vec<String>,
    pub refs: Vec<RefLabel>,
    pub column: usize,
    pub color: usize,
    pub top: Vec<Edge>,
    pub bottom: Vec<Edge>,
    pub width: usize,
}

pub fn ref_labels(repo: &Repository) -> Result<HashMap<Oid, Vec<RefLabel>>> {
    let mut map: HashMap<Oid, Vec<RefLabel>> = HashMap::new();
    let wt_map = crate::worktree::branch_worktree_map(repo);
    let head = repo.head().ok();
    let head_name = head.as_ref().and_then(|h| h.name().map(String::from));
    if repo.head_detached().unwrap_or(false) {
        if let Some(oid) = head.as_ref().and_then(|h| h.target()) {
            map.entry(oid).or_default().push(RefLabel { name: "HEAD".into(), kind: "head".into(), is_current: true, worktree_path: None });
        }
    }
    for r in repo.references()? {
        let r = match r { Ok(r) => r, Err(_) => continue };
        let name = match r.name() { Some(n) => n.to_string(), None => continue };
        let (kind, short) = if let Some(s) = name.strip_prefix("refs/heads/") {
            ("local", s.to_string())
        } else if let Some(s) = name.strip_prefix("refs/remotes/") {
            if s.ends_with("/HEAD") { continue; }
            ("remote", s.to_string())
        } else if let Some(s) = name.strip_prefix("refs/tags/") {
            ("tag", s.to_string())
        } else {
            continue;
        };
        let oid = match r.peel_to_commit() { Ok(c) => c.id(), Err(_) => continue };
        let is_current = head_name.as_deref() == Some(name.as_str());
        let worktree_path = if kind == "local" { wt_map.get(&name).cloned() } else { None };
        map.entry(oid).or_default().push(RefLabel { name: short, kind: kind.into(), is_current, worktree_path });
    }
    for v in map.values_mut() {
        let rank = |l: &RefLabel| match (l.is_current, l.kind.as_str()) {
            (true, _) => 0,
            (_, "local") => 1,
            (_, "remote") => 2,
            _ => 3,
        };
        v.sort_by(|a, b| rank(a).cmp(&rank(b)).then(a.name.cmp(&b.name)));
    }
    Ok(map)
}

fn free_slot(lanes: &mut Vec<Option<Oid>>, colors: &mut Vec<usize>, min_slot: usize) -> usize {
    if lanes.len() > min_slot {
        if let Some(rel) = lanes[min_slot..].iter().position(|l| l.is_none()) {
            return min_slot + rel;
        }
    }
    while lanes.len() <= min_slot {
        lanes.push(None);
        colors.push(0);
    }
    if lanes[min_slot].is_none() {
        min_slot
    } else {
        lanes.push(None);
        colors.push(0);
        lanes.len() - 1
    }
}

/// Lays out commits (already in display order) into lanes.
pub fn layout(commits: &[(Oid, Vec<Oid>)]) -> Vec<(usize, usize, Vec<Edge>, Vec<Edge>)> {
    layout_with_primary(commits, &std::collections::HashSet::new())
}

/// Lays out commits in display order while keeping commits in `primary_chain`
/// (e.g. HEAD or a pinned branch's first-parent chain) anchored in lane 0.
pub fn layout_with_primary(
    commits: &[(Oid, Vec<Oid>)],
    primary_chain: &std::collections::HashSet<Oid>,
) -> Vec<(usize, usize, Vec<Edge>, Vec<Edge>)> {
    let mut lanes: Vec<Option<Oid>> = Vec::new();
    let mut colors: Vec<usize> = Vec::new();
    let mut next_color = 0usize;
    let mut out = Vec::with_capacity(commits.len());
    let mut remaining_primary = commits.iter().filter(|(o, _)| primary_chain.contains(o)).count();
    let mut primary_color: Option<usize> = None;

    for (oid, parents) in commits {
        let oid = *oid;
        let is_primary = primary_chain.contains(&oid);
        if is_primary && remaining_primary > 0 {
            remaining_primary -= 1;
        }
        let reserve_zero = remaining_primary > 0 || is_primary;

        let (col, fresh) = if is_primary {
            let existing_zero = lanes.first().copied().flatten() == Some(oid);
            if existing_zero {
                (0, false)
            } else {
                // Ensure lane 0 exists and is available (or holds oid).
                if lanes.is_empty() {
                    lanes.push(None);
                    colors.push(0);
                }
                if lanes[0].is_none() {
                    lanes[0] = Some(oid);
                    let c = *primary_color.get_or_insert_with(|| {
                        let c = next_color;
                        next_color += 1;
                        c
                    });
                    colors[0] = c;
                    (0, true)
                } else if let Some(i) = lanes.iter().position(|l| *l == Some(oid)) {
                    (i, false)
                } else {
                    let i = free_slot(&mut lanes, &mut colors, 0);
                    lanes[i] = Some(oid);
                    colors[i] = next_color;
                    next_color += 1;
                    (i, true)
                }
            }
        } else {
            match lanes.iter().position(|l| *l == Some(oid)) {
                Some(i) => (i, false),
                None => {
                    let min_slot = if reserve_zero { 1 } else { 0 };
                    let i = free_slot(&mut lanes, &mut colors, min_slot);
                    lanes[i] = Some(oid);
                    colors[i] = next_color;
                    next_color += 1;
                    (i, true)
                }
            }
        };
        let color = colors[col];

        let mut top = Vec::new();
        for (i, l) in lanes.iter().enumerate() {
            if let Some(x) = l {
                if *x == oid {
                    if !(i == col && fresh) {
                        top.push(Edge { from: i, to: col, color: colors[i] });
                    }
                } else {
                    top.push(Edge { from: i, to: i, color: colors[i] });
                }
            }
        }
        for i in 0..lanes.len() {
            if i != col && lanes[i] == Some(oid) {
                lanes[i] = None;
            }
        }

        let mut bottom = Vec::new();
        // Lanes whose downward segment is already drawn by an elbow this row.
        let mut occupied: Vec<usize> = Vec::new();
        if parents.is_empty() {
            lanes[col] = None;
        } else {
            lanes[col] = Some(parents[0]);
            bottom.push(Edge { from: col, to: col, color });
            for p in &parents[1..] {
                if let Some(j) = lanes.iter().position(|l| *l == Some(*p)) {
                    if j != col && !occupied.contains(&j) {
                        occupied.push(j);
                        bottom.push(Edge { from: col, to: j, color: colors[j] });
                    }
                } else {
                    let min_slot = if reserve_zero && !primary_chain.contains(p) { 1 } else { 0 };
                    let j = free_slot(&mut lanes, &mut colors, min_slot);
                    lanes[j] = Some(*p);
                    colors[j] = next_color;
                    next_color += 1;
                    occupied.push(j);
                    bottom.push(Edge { from: col, to: j, color: colors[j] });
                }
            }
        }
        for (i, l) in lanes.iter().enumerate() {
            if l.is_some() && i != col && !occupied.contains(&i) {
                bottom.push(Edge { from: i, to: i, color: colors[i] });
            }
        }
        while lanes.last().map_or(false, |l| l.is_none()) {
            lanes.pop();
            colors.pop();
        }
        out.push((col, color, top, bottom));
    }
    out
}

/// Reorders a topologically sorted prefix of history so each branch's commits stay
/// together (like `git log --topo-order`): a depth-first walk that follows first
/// parents and only emits a commit once all of its children are shown. `first_tip`
/// (the checked-out commit) is emitted first so it gets the leftmost lane.
pub fn group_branches(commits: &[(Oid, Vec<Oid>)], first_tip: Option<Oid>) -> Vec<usize> {
    let index: HashMap<Oid, usize> = commits.iter().enumerate().map(|(i, c)| (c.0, i)).collect();
    let mut pending = vec![0usize; commits.len()];
    for (_, parents) in commits {
        for p in parents {
            if let Some(&j) = index.get(p) { pending[j] += 1; }
        }
    }
    // Tips, newest on top of the stack; the checked-out tip goes on top of all.
    let mut stack: Vec<usize> = (0..commits.len()).filter(|&i| pending[i] == 0).rev().collect();
    if let Some(head) = first_tip.and_then(|h| index.get(&h).copied()) {
        if let Some(k) = stack.iter().position(|&i| i == head) {
            stack.remove(k);
            stack.push(head);
        }
    }
    let mut order = Vec::with_capacity(commits.len());
    let mut emitted = vec![false; commits.len()];
    while let Some(i) = stack.pop() {
        if emitted[i] { continue; }
        emitted[i] = true;
        order.push(i);
        // Push later parents first so the first parent is continued next.
        for p in commits[i].1.iter().rev() {
            if let Some(&j) = index.get(p) {
                pending[j] -= 1;
                if pending[j] == 0 { stack.push(j); }
            }
        }
    }
    // Anything left (cannot happen for a closed prefix) keeps its original place at the end.
    order.extend((0..commits.len()).filter(|&i| !emitted[i]));
    order
}

pub fn graph(
    repo: &Repository,
    limit: usize,
    include_refs: &[String],
    exclude_refs: &[String],
    pin_ref: Option<&str>,
) -> Result<Value> {
    let mut walk = repo.revwalk()?;
    walk.set_sorting(Sort::TOPOLOGICAL | Sort::TIME)?;
    if !include_refs.is_empty() {
        for r in include_refs {
            if walk.push_ref(r).is_err() {
                if let Ok(obj) = repo.revparse_single(r) {
                    if let Ok(c) = obj.peel_to_commit() {
                        let _ = walk.push(c.id());
                    }
                }
            }
        }
    } else if exclude_refs.is_empty() {
        let _ = walk.push_head();
        for g in ["refs/heads", "refs/remotes", "refs/tags"] {
            let _ = walk.push_glob(g);
        }
    } else {
        let excluded: std::collections::HashSet<&str> = exclude_refs.iter().map(String::as_str).collect();
        let head_name = repo.head().ok().and_then(|h| h.name().map(String::from));
        if head_name.as_deref().map_or(true, |n| !excluded.contains(n)) {
            let _ = walk.push_head();
        }
        if let Ok(refs) = repo.references() {
            for r in refs.flatten() {
                let Some(name) = r.name() else { continue };
                if !(name.starts_with("refs/heads/") || name.starts_with("refs/remotes/") || name.starts_with("refs/tags/")) {
                    continue;
                }
                if excluded.contains(name) {
                    continue;
                }
                if let Ok(c) = r.peel_to_commit() {
                    let _ = walk.push(c.id());
                }
            }
        }
    }

    let mut commits = Vec::new();
    let mut has_more = false;
    for oid in walk {
        let oid = match oid { Ok(o) => o, Err(_) => continue };
        if commits.len() >= limit {
            has_more = true;
            break;
        }
        let c = repo.find_commit(oid)?;
        commits.push(c);
    }

    // Keep commits in exact topological date-order (Sort::TOPOLOGICAL | Sort::TIME, matching
    // GitKraken's `rev-list --date-order`) so newer commits always appear higher in the graph,
    // while anchoring the pinned branch (or HEAD) first-parent chain in lane 0.
    let shape: Vec<(Oid, Vec<Oid>)> = commits.iter().map(|c| (c.id(), c.parent_ids().collect())).collect();
    let head = repo.head().ok().and_then(|h| h.target());
    let pinned = pin_ref
        .and_then(|r| repo.revparse_single(r).ok())
        .and_then(|o| o.peel_to_commit().ok())
        .map(|c| c.id());
    let primary_tip = pinned.or(head);
    let parent_map: HashMap<Oid, Option<Oid>> = shape.iter().map(|(id, ps)| (*id, ps.first().copied())).collect();
    let mut primary_chain = std::collections::HashSet::new();
    let mut cur = primary_tip;
    while let Some(oid) = cur {
        if !primary_chain.insert(oid) {
            break;
        }
        cur = parent_map.get(&oid).copied().flatten();
    }
    let laid = layout_with_primary(&shape, &primary_chain);
    let refs = ref_labels(repo)?;

    let mut max_width = 1;
    let mut rows = Vec::with_capacity(commits.len());
    for (c, (col, color, top, bottom)) in commits.iter().zip(laid) {
        let width = top
            .iter()
            .chain(bottom.iter())
            .flat_map(|e| [e.from, e.to])
            .chain(std::iter::once(col))
            .max()
            .unwrap_or(0)
            + 1;
        max_width = max_width.max(width);
        let id = c.id().to_string();
        let author = c.author();
        rows.push(GraphRow {
            short_id: id[..7.min(id.len())].to_string(),
            id,
            summary: c.summary().unwrap_or("").to_string(),
            author: author.name().unwrap_or("").to_string(),
            email: author.email().unwrap_or("").to_string(),
            time: c.time().seconds(),
            parents: c.parent_ids().map(|p| p.to_string()).collect(),
            refs: refs.get(&c.id()).cloned().unwrap_or_default(),
            column: col,
            color,
            top,
            bottom,
            width,
        });
    }
    Ok(json!({ "rows": rows, "max_width": max_width, "has_more": has_more }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn oid(n: u8) -> Oid {
        Oid::from_bytes(&[n; 20]).unwrap()
    }

    #[test]
    fn linear_history_stays_in_one_lane() {
        let c = vec![(oid(3), vec![oid(2)]), (oid(2), vec![oid(1)]), (oid(1), vec![])];
        let l = layout(&c);
        assert!(l.iter().all(|r| r.0 == 0));
        assert!(l[0].2.is_empty(), "tip has no incoming edge");
        assert!(l[2].3.is_empty(), "root has no outgoing edge");
    }

    #[test]
    fn merge_opens_and_closes_a_lane() {
        // 4 = merge(3, 2); 3 -> 1; 2 -> 1; 1 root
        let c = vec![
            (oid(4), vec![oid(3), oid(2)]),
            (oid(3), vec![oid(1)]),
            (oid(2), vec![oid(1)]),
            (oid(1), vec![]),
        ];
        let l = layout(&c);
        assert_eq!(l[0].0, 0);
        assert_eq!(l[0].3, vec![Edge { from: 0, to: 0, color: 0 }, Edge { from: 0, to: 1, color: 1 }]);
        assert_eq!(l[1].0, 0);
        assert_eq!(l[2].0, 1);
        // commit 2 keeps its lane; the corner into lane 0 is at the branch point (commit 1)
        assert_eq!(l[2].3, vec![Edge { from: 1, to: 1, color: 1 }, Edge { from: 0, to: 0, color: 0 }]);
        assert_eq!(l[3].0, 0);
        assert_eq!(l[3].2, vec![Edge { from: 0, to: 0, color: 0 }, Edge { from: 1, to: 0, color: 1 }]);
    }

    #[test]
    fn branch_stays_vertical_until_the_branch_point() {
        // main B -> A, feature D -> C -> A. The feature lane runs straight
        // through D and C and only corners into A.
        let c = vec![
            (oid(2), vec![oid(1)]),
            (oid(4), vec![oid(3)]),
            (oid(3), vec![oid(1)]),
            (oid(1), vec![]),
        ];
        let l = layout(&c);
        assert_eq!(l[1].0, 1, "feature tip gets its own lane");
        assert_eq!(l[2].0, 1, "feature commit stays in that lane");
        assert!(l[2].3.iter().any(|e| e.from == 1 && e.to == 1));
        assert_eq!(l[3].0, 0);
        assert_eq!(l[3].2, vec![Edge { from: 0, to: 0, color: 0 }, Edge { from: 1, to: 0, color: 1 }]);
    }

    #[test]
    fn branches_are_grouped_and_children_come_first() {
        // main: 1 - 2 - 5(merge of 4) - 6 ; feature: 2 - 3 - 4 ; input interleaved by date
        let c = vec![
            (oid(6), vec![oid(5)]),
            (oid(5), vec![oid(2), oid(4)]),
            (oid(4), vec![oid(3)]),
            (oid(7), vec![oid(2)]), // another branch tip, dated between
            (oid(3), vec![oid(2)]),
            (oid(2), vec![oid(1)]),
            (oid(1), vec![]),
        ];
        let order: Vec<u8> = group_branches(&c, Some(oid(6))).iter().map(|&i| c[i].0.as_bytes()[0]).collect();
        assert_eq!(order[0], 6, "checked-out tip first");
        let pos = |n: u8| order.iter().position(|&x| x == n).unwrap();
        assert!(pos(4) + 1 == pos(3), "feature commits stay together");
        for (id, parents) in &c {
            for p in parents { assert!(pos(id.as_bytes()[0]) < pos(p.as_bytes()[0]), "child before parent"); }
        }
    }

    #[test]
    fn first_parent_keeps_its_lane() {
        // 5 merges 4 (side) into main; side branch 4 also merged main's 2 earlier via 3.
        // Main: 6 -> 2 -> 1. Side: 5(merge 3,2)... laid out so 2 is expected to the right first.
        let c = vec![
            (oid(9), vec![oid(8), oid(7)]), // main merge
            (oid(7), vec![oid(6), oid(5)]), // side: merges main's 5 into side
            (oid(6), vec![oid(4)]),         // side
            (oid(8), vec![oid(5)]),         // main
            (oid(5), vec![oid(4)]),         // main
            (oid(4), vec![]),
        ];
        let l = layout(&c);
        let col = |id: u8| l[c.iter().position(|x| x.0 == oid(id)).unwrap()].0;
        assert_eq!(col(9), 0);
        assert_eq!(col(8), 0);
        assert_eq!(col(5), 0, "main stays in lane 0 even though 5 was first expected by the side branch");
        assert_eq!(col(4), 0);
    }

    #[test]
    fn rows_connect_bottom_to_top() {
        let c = vec![
            (oid(6), vec![oid(4)]),
            (oid(5), vec![oid(3)]),
            (oid(4), vec![oid(2), oid(3)]),
            (oid(3), vec![oid(2)]),
            (oid(2), vec![oid(1)]),
            (oid(1), vec![]),
        ];
        let l = layout(&c);
        for w in l.windows(2) {
            let mut below: Vec<usize> = w[0].3.iter().map(|e| e.to).collect();
            let mut above: Vec<usize> = w[1].2.iter().map(|e| e.from).collect();
            below.sort();
            below.dedup();
            above.sort();
            above.dedup();
            assert_eq!(below, above);
        }
    }

    #[test]
    fn primary_chain_stays_in_lane_zero_even_below_newer_branch() {
        // Newer feature tip (5) sits above primary chain (4 -> 2 -> 1) in date-order.
        let c = vec![
            (oid(5), vec![oid(2)]), // newer side branch
            (oid(4), vec![oid(2)]), // primary tip (older than 5)
            (oid(2), vec![oid(1)]), // shared base on primary chain
            (oid(1), vec![]),
        ];
        let primary: std::collections::HashSet<Oid> = [oid(4), oid(2), oid(1)].into_iter().collect();
        let l = layout_with_primary(&c, &primary);
        assert_eq!(l[0].0, 1, "newer side branch takes lane 1 while lane 0 is reserved");
        assert_eq!(l[1].0, 0, "primary tip anchors in lane 0");
        assert_eq!(l[2].0, 0, "primary parent stays in lane 0");
        assert_eq!(l[3].0, 0, "root stays in lane 0");
        for w in l.windows(2) {
            let mut below: Vec<usize> = w[0].3.iter().map(|e| e.to).collect();
            let mut above: Vec<usize> = w[1].2.iter().map(|e| e.from).collect();
            below.sort();
            below.dedup();
            above.sort();
            above.dedup();
            assert_eq!(below, above);
        }
    }

    #[test]
    fn primary_tip_with_newer_child_branches_has_no_phantom_top_edge() {
        // Two newer side branches (6, 5) branch directly off primary tip (4 -> 1).
        let c = vec![
            (oid(6), vec![oid(4)]),
            (oid(5), vec![oid(4)]),
            (oid(4), vec![oid(1)]),
            (oid(1), vec![]),
        ];
        let primary: std::collections::HashSet<Oid> = [oid(4), oid(1)].into_iter().collect();
        let l = layout_with_primary(&c, &primary);
        assert_eq!(l[2].0, 0, "primary tip anchors in lane 0");
        assert!(!l[2].2.iter().any(|e| e.from == 0 && e.to == 0), "no phantom top stub on lane 0");
        for w in l.windows(2) {
            let mut below: Vec<usize> = w[0].3.iter().map(|e| e.to).collect();
            let mut above: Vec<usize> = w[1].2.iter().map(|e| e.from).collect();
            below.sort();
            below.dedup();
            above.sort();
            above.dedup();
            assert_eq!(below, above);
        }
    }
}
