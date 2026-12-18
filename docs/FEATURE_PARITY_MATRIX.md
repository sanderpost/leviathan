# Leviathan — GitKraken Local Repo Management Feature Parity Matrix

Target baseline: **GitKraken Desktop v12.8.0** (`com.axosoft.gitkraken`, `app.asar` SHA-256 `3c288d3beaa3b443f49dd337581ac8b32a07454790cc1829dc4f813ec1be3de3`), analyzed statically with **REA `rea-agents@7.2.0`** (`ev_1abd4ae9...`, `ev_d7bc1a7b...`, `ev_f6d0f065...`).

Status Legend:
- `ALREADY_PRESENT`: Already implemented in Leviathan prior to this branch with equivalent behavior.
- `IMPLEMENTED`: Scheduled for implementation on `feat/gitkraken-parity` (updated to `IMPLEMENTED` upon code + test verification).
- `IMPLEMENTED`: Implemented on `feat/gitkraken-parity` and verified by Rust unit/e2e tests and macOS app build.
- `SKIPPED`: Deliberately skipped with documented rationale.
- `BLOCKED`: Blocked by external or platform constraint with documented rationale.

Priority Order: **P0 Worktrees** → **P1 Missing High-Value Features** → **P2 Meaningful Improvements to Existing Features**.

---

## 1. Worktrees (Priority 0 — Missing Entirely)

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **WT-01** | List worktrees (main + linked) | `git worktree list --porcelain -z` parsed into `workdir`, `head`, `branch`, `detached`, `bare`, `isMain`, `locked` (+reason), `prunable` (+reason), `mainRepoWorkdir` (`ev_d7bc1a7b...`, `render.bundle.js` @10582537) | Missing | P0 | Rust `worktree.list` (`core/src/worktree.rs`) + Sidebar `Worktrees` section (`WorktreeViews.swift`) | `IMPLEMENTED` |
| **WT-02** | Create worktree (new branch, existing branch, detached) | `git worktree add [-b <branch>] [--no-track] [--detach] <dest> [<ref>]`, default path `<mainRepo>.worktrees/<branch>`, offer open in tab (`ev_d7bc1a7b...`, `main.bundle.js` @1135090, `render.bundle.js` @9645037, @11260904) | Missing | P0 | Rust `worktree.add` + `CreateWorktreeSheet` (prefillable from sidebar `+`, branch menu, or commit menu) | `IMPLEMENTED` |
| **WT-03** | Open worktree in tab / Finder | Opens linked worktree as repository tab (focusing existing tab if open) + Reveal in Finder (`ev_d7bc1a7b...`, `render.bundle.js` @11252500) | Missing | P0 | Integrates with `OpenRepos` & `openInNewTab` + double-click / context menu | `IMPLEMENTED` |
| **WT-04** | Lock & unlock worktree (with reason) | `git worktree lock [--reason <msg>] <path>` and `git worktree unlock <path>` from main workdir; disabled on main worktree (`ev_d7bc1a7b...`, `main.bundle.js` @1135417, `render.bundle.js` @10294590, @11254800) | Missing | P0 | Rust `worktree.lock` / `worktree.unlock` + Lock prompt sheet + lock icon & reason tooltip | `IMPLEMENTED` |
| **WT-05** | Prune stale worktrees | `git worktree prune` from main workdir; surfaced on prunable rows and section menu (`ev_d7bc1a7b...`, `main.bundle.js` @1135586, `render.bundle.js` @10293702) | Missing | P0 | Rust `worktree.prune` + Sidebar section menu, prunable row menu, and Repository menu | `IMPLEMENTED` |
| **WT-06** | Remove worktree (+ force fallback & delete branch) | `git worktree remove <path>`; on locked/dirty/submodule error prompts Force Remove using `--force --force`; also "Remove Worktree & Delete Branch" (`ev_d7bc1a7b...`, `main.bundle.js` @1135685, `render.bundle.js` @11256000–11260900) | Missing | P0 | Rust `worktree.remove` (supports `force`, `delete_branch`) + SwiftUI confirmation & force-retry flow | `IMPLEMENTED` |
| **WT-07** | Branch-checked-out-in-worktree indicators & safe checkout/delete | Marks branches checked out in linked worktrees in sidebar & graph pills; Checkout opens that worktree instead of failing; Delete offers Remove Worktree (`ev_d7bc1a7b...`, `render.bundle.js` @341794–342900, @346534) | Missing | P0 | Enrich `refs` (`worktree_path`) & `graph` `RefLabel` (`worktree_path`); BranchRow/RefPills badge & smart open/remove menus | `IMPLEMENTED` |
| **WT-08** | Worktree-aware file watching | Watches common `.git` dir (`refs/`, `packed-refs`, `config`) in addition to worktree workdir so linked worktree tabs stay in sync (`ev_d7bc1a7b...`, `render.bundle.js` @261763–266289) | Missing | P0 | Expose `common_git_dir` in `repo.open` / `worktree.list` and watch both workdir & common `.git` in `FSWatcher` | `IMPLEMENTED` |

---

## 2. Commit Graph

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **GR-01** | Lane layout, colored lanes, merge nodes, author avatars | Topological grouped lanes with distinct lane colors, merge nodes, avatars (`ev_d7bc1a7b...`, `render.bundle.js` @1735401) | Already present | — | `core/src/graph.rs` + `GraphView.swift` | `ALREADY_PRESENT` |
| **GR-02** | Branch, tag, remote & HEAD labels + WIP row | Combined local/remote pills, tag pills, detached HEAD pill, dashed `// WIP` row | Already present | — | `GraphView.swift` (`RefPills`, `WIPRow`) — enhanced by **WT-07** for worktree pills | `ALREADY_PRESENT` |
| **GR-03** | Graph filtering: Solo & Hide branches/remotes | Context menu Solo / Hide per branch or remote, plus Show All reset (`ev_d7bc1a7b...`, `render.bundle.js` @343300, @9960401) | Missing | P1 | Optional `include_refs` / `exclude_refs` params on `graph` + Sidebar Solo/Hide actions + Graph Filter banner | `IMPLEMENTED` |
| **GR-04** | Commit search & large-repo paging | Search by message, author, email, SHA; incremental commit loading (`limit`) | Already present | — | `core/src/insight.rs` (`search`), `graph` (`limit` + Load more) | `ALREADY_PRESENT` |
| **GR-05** | Draggable & toggleable graph columns + Pin to Left | Resizable & hideable Branch/Tag, Graph, Author, Date, SHA columns + Pin branch to lane 0 (`ev_d7bc1a7b...`, `render.bundle.js` @1735401, @6093057) | Responsive fixed widths | P1 | Persisted draggable `ColumnResizeHandle`s, header column selector menu, and `pin_ref` lane-0 pinning in `graph.rs` & `GraphView.swift` | `IMPLEMENTED` |

---

## 3. Working Tree, Staging & Diffs

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **ST-01** | Unstaged / staged / conflicted file lists & stage/unstage/discard file | Stage/unstage single or all files, discard with undo backup | Already present | — | `core/src/status.rs` + `WorkingTreePanel` | `ALREADY_PRESENT` |
| **ST-02** | Hunk-level stage / unstage / discard | Per-hunk Stage, Unstage, Discard buttons in diff view | Already present | — | `core/src/diff.rs` (`apply_hunk`) + `DiffView.swift` | `ALREADY_PRESENT` |
| **ST-03** | Line-level stage / unstage / discard | Stage, unstage, or discard individual or selected +/- lines inside a hunk (`ev_d7bc1a7b...`, `render.bundle.js` @11511159–11512800) | Missing | P1 | Rust `lines.stage` / `lines.unstage` / `lines.discard` via minimal unified patch + `git apply` (with discard backup) + selectable line controls in `DiffView` | `IMPLEMENTED` |
| **ST-04** | Unified & Split diff views, syntax highlighting, rename & binary/LFS handling | Inline and side-by-side diffs, rename detection, binary placeholder, LFS pointer banner (`ev_d7bc1a7b...`, `render.bundle.js` @2094119) | Already present | — | `core/src/diff.rs` + `DiffView.swift` + `CodeView.swift` | `ALREADY_PRESENT` |
| **ST-05** | Ignore Whitespace diff toggle | Toggle whitespace-insensitive diffing (`ev_d7bc1a7b...`, `render.bundle.js` @2092904) | Missing | P2 | `ignore_whitespace: bool` param on `diff.workdir`, `diff.commit`, `diff.compare_file` + toolbar toggle in `DiffView` | `IMPLEMENTED` |

---

## 4. Committing

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **CM-01** | Summary + description, 72-char counter, amend prefill | Summary + description composer, amend toggle prefills HEAD message, real `git commit` for hooks | Already present | — | `ops::commit` + `CommitComposer` | `ALREADY_PRESENT` |
| **CM-02** | Skip Git Hooks (`--no-verify`) & GPG/SSH Signing toggle (`-S` / `--no-gpg-sign`) | Reads `commit.gpgSign` default; per-commit `--no-verify` and signing override (`ev_d7bc1a7b...`, `render.bundle.js` @1436391, @1536440, @3392041) | Missing | P1 | Extend `status` with `gpg_sign_default`; extend `commit` with `no_verify` & `sign` (`Option<bool>`); add compact options popover in `CommitComposer` | `IMPLEMENTED` |
| **CM-03** | Commit & Push action | Single action to commit staged changes and push current branch (`ev_d7bc1a7b...`, `render.bundle.js` @380998, `shared.json` `command-shift-enter`) | Missing | P1 | `commitAndPush()` in `RepoStore` + split/secondary action & `⇧⌘↩` in `CommitComposer` | `IMPLEMENTED` |

---

## 5. Branches, Tags, Remotes & Stash

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **BR-01** | Branch create, checkout (double-click graph/sidebar + auto-stash/unstash), rename, delete (local, remote, or both), set upstream, ahead/behind | Full local/remote branch management; auto-stash & reapply on dirty checkout; delete local+remote in one step; context-dependent graph ref menu (`ev_d7bc1a7b...`, `render.bundle.js` @342675, @8514500) | Partial | P1 | `ops::checkout` (`auto_stash`), `ops::branch_delete_both`, double-click `RefPills` + context-dependent `RefPillMenu`, `ops::create_patch`/`apply_patch`, `ops::drop_commit` | `IMPLEMENTED` |
| **BR-02** | Tag create (lightweight/annotated), checkout, push, delete | Full local tag lifecycle + push to remote | Already present | — | `ops::tag_create`, `tag.delete`, `tag.push` | `ALREADY_PRESENT` |
| **BR-03** | Remotes: fetch all (prune), pull (merge/ff-only/rebase), push (auto `-u`, force-with-lease), add/remove | Standard remote lifecycle & network ops via `git` CLI | Already present | — | `ops::pull`, `ops::push`, `fetch`, `remote.add`, `remote.remove` | `ALREADY_PRESENT` |
| **BR-04** | Fetch single remote & Edit remote URL | Per-remote fetch (`git fetch --prune <remote>`) and URL edit (`git remote set-url`) (`ev_d7bc1a7b...`, `render.bundle.js` @11261800) | Missing | P2 | Rust `fetch` optional `remote` param + `remote.set_url` method + `RemoteGroup` context menu | `IMPLEMENTED` |
| **BR-05** | Stash save (message/untracked), apply, pop, drop | Full stash list, preview in inspector, apply/pop/drop with undo | Already present | — | `ops::stash_save`, `ops::stash_op`, `SidebarView.swift` | `ALREADY_PRESENT` |
| **BR-06** | Create branch from stash | `git stash branch <name> stash@{n}` (`ev_d7bc1a7b...`, `render.bundle.js` @7661849) | Missing | P2 | Rust `stash.branch` + Stash context menu "Create Branch from Stash…" | `IMPLEMENTED` |

---

## 6. Merge, Rebase, Interactive Rebase, Cherry-Pick, Revert, Reset & Conflicts

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **MR-01** | Merge into current branch (default, `--ff-only`, `--no-ff`, `--squash`) | Merge preference options (`--ff-only`, `--no-ff`, `--squash`) (`ev_d7bc1a7b...`, `render.bundle.js` @335425–336300, @1544229) | Present (default merge only) | P2 | Extend `merge` with optional `mode` (`default`/`ff-only`/`no-ff`/`squash`) + submenu in branch & commit menus | `IMPLEMENTED` |
| **MR-02** | Rebase current branch onto target | `git rebase <onto>` with undo | Already present | — | `rebase` in `lib.rs` + `RepoStore.rebase` | `ALREADY_PRESENT` |
| **MR-03** | Interactive rebase (reorder, pick/reword/squash/fixup/drop, edit messages) | Sequence-editor driven interactive rebase (`ev_d7bc1a7b...`, `GitSequenceEditorClient.js`) | Already present | — | `core/src/rebase.rs` + `RebaseSheet.swift` | `ALREADY_PRESENT` |
| **MR-04** | Cherry-pick & Revert (standard + `--no-commit`) | Standard commit or stage-only `--no-commit` (`ev_d7bc1a7b...`, `render.bundle.js` @347500) | Present (commit only) | P2 | Add optional `no_commit: bool` to `cherry_pick` and `revert` + menu items | `IMPLEMENTED` |
| **MR-05** | Reset Soft / Mixed / Hard | `git reset --soft / --mixed / --hard` with undo | Already present | — | `ops::reset` + `CommitMenu` / `CommitDetailPanel` | `ALREADY_PRESENT` |
| **MR-06** | Conflict resolution banner & 3-way merge editor | Continue/Abort banner, Ours/Theirs/Both/Base per-conflict, editable output, Save & Mark Resolved (`⌘S`) | Already present | — | `core/src/conflict.rs` + `MergeEditorView.swift` + `OperationBanner` | `ALREADY_PRESENT` |

---

## 7. History Inspection

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **HI-01** | Commit details (metadata, parents, path/tree file browser) | Full commit metadata, clickable parents, Path/Tree toggle, +/- stats | Already present | — | `diff::commit_detail` + `CommitDetailPanel` | `ALREADY_PRESENT` |
| **HI-02** | Blame (authorship, age heatmap, jump to commit) | Per-hunk author/date/summary, age heatmap, syntax highlighting | Already present | — | `insight::blame` + `BlameView` | `ALREADY_PRESENT` |
| **HI-03** | File history (follows renames + diff per revision) | `git log --follow` + per-commit diff view | Already present | — | `insight::file_history` + `HistoryView` | `ALREADY_PRESENT` |
| **HI-04** | Compare two revisions (commits / branches / tags) | Multi-select two commits or compare branch/ref against HEAD/target, listing changed files & per-file diff (`ev_d7bc1a7b...`, `render.bundle.js` @3894480) | Missing | P1 | Rust `compare` + `diff.compare_file` (`diff_tree_to_tree` with rename detection & `ignore_whitespace`) + Graph ⌘-click two commits / "Compare with…" + `ComparePanel` | `IMPLEMENTED` |

---

## 8. Submodules & Git LFS

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **EX-01** | Submodules (list, state, init/update/sync/add, open in tab) | Full local submodule status, recursive update, sync, add, open | Already present | — | `core/src/extras.rs` + `SubmoduleSection` | `ALREADY_PRESENT` |
| **EX-02** | Git LFS (patterns, track/untrack, pull/fetch/prune/install, pointer banners) | Local LFS tracking, object fetch/pull/prune, pointer diff banners | Already present | — | `core/src/extras.rs` + `LFSSection` + `LFSBanner` | `ALREADY_PRESENT` |

---

## 9. Repo Management, Tabs, Shortcuts, Undo & Drag-and-Drop

| ID | Feature | GitKraken Behavior & REA Evidence | Pre-Branch State | Priority | Target Leviathan Design | Status |
| --- | --- | --- | --- | --- | --- | --- |
| **UX-01** | Repo open / clone / init, recent repos, native tabs, FSEvents refresh | Open/Clone/Init sheets, recents, one-tab-per-repo, relaunch restore, FSEvents | Already present | — | `WelcomeView.swift`, `LeviathanApp.swift`, `FSWatcher` (enhanced by **WT-08**) | `ALREADY_PRESENT` |
| **UX-02** | Undo / Redo of destructive Git actions | Journaled undo/redo for commit, amend, merge, rebase, pull, cherry-pick, revert, checkout, deletes, stash drop, discards (7-day backup) | Already present | — | `RepoStore.undoStack`/`redoStack` + `core/src/backup.rs` (extended to line discard) | `ALREADY_PRESENT` |
| **UX-03** | Keyboard shortcuts aligned with GitKraken (`shared.json`) | `⌘⇧M` focus commit message, `⌘⇧U` unstage all, `⌥⌘F` sidebar filter, `⌘J` toggle sidebar, `⌘⇧↩` commit & push, plus existing `⌘T`, `⌘O`, `⌘R`, `⌘⇧F/P/U/B/S/A`, `⌥⌘Z` (`ev_d7bc1a7b...`, `src/keyBindings/shared.json`) | Partial | P2 | Add missing shortcuts in `RepoCommands`, `SidebarView`, `InspectorView` without conflicting with macOS text editing (`⌘Z` stays text undo, `⌥⌘Z` git undo) | `IMPLEMENTED` |
| **UX-04** | Drag-and-drop on branches & graph | Drag branch onto another branch → Merge/Rebase/Fast-Forward prompt; drag local branch onto remote → Push (`ev_d7bc1a7b...`, `render.bundle.js` @2260388, @4038001) | Missing | P2 | SwiftUI `.draggable` / `.dropDestination` on `BranchRow`, `RemoteGroup`, and `RefPills` with action confirmation menu | `IMPLEMENTED` |
| **UX-05** | External merge/diff tool launch & GitKraken CLI (`gk`) | GitKraken bundles its own `gk` CLI & external mergetool config | Deliberately skipped | — | Leviathan focuses on its built-in 3-way merge editor & native diff viewer; users already have `open -a Leviathan <path>` and native `git` CLI | `SKIPPED` |
| **UX-06** | GitFlow wizard & commit templates (`commit.template`) | GitKraken includes GitFlow init/start/finish and `.gitmessage` template prefill | Deliberately skipped (low priority vs core local workflows) | — | Standard branch prefixes (`feature/`, `hotfix/`) and manual commit messages cover the workflow cleanly; can be added later if desired | `SKIPPED` |
