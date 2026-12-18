# Leviathan — GitKraken Desktop Reverse-Engineering Knowledge Base

This knowledge base pins the analyzed **GitKraken Desktop** release, records the **REA (`rea-agents@7.2.0`)** static inspection and extraction evidence ledger, summarizes Leviathan's pre-existing baseline, and documents the behavioral specifications recovered for in-scope local Git repository management features.

> **Scope & Clean-Room Rules:** Analysis is strictly read-only against `/Applications/GitKraken.app` (never modified). Out-of-scope features (Launchpad, AI features/agents, cloud/account flows, licensing/activation, telemetry, team/org features, issue trackers, chat) were excluded and never analyzed. Implementations in Leviathan are clean-room native Rust + SwiftUI designs; no GitKraken source code, assets, icons, or trademarks are copied.

---

## 1. Pinned Target Identity & Environment

| Property | Observed Value |
| --- | --- |
| **Application** | GitKraken Desktop (`/Applications/GitKraken.app`) |
| **Bundle Identifier** | `com.axosoft.gitkraken` (`Info.plist`) |
| **Version (`CFBundleShortVersionString`)** | `12.8.0` |
| **Minimum macOS (`LSMinimumSystemVersion`)** | `13.0` |
| **`Info.plist` SHA-256** | `cae1d147a8b1271dded5d6cf3ce1f12a93d25a1b2db9b7f9a10f84d0c1e00f9e` |
| **`app.asar` Path & Size** | `/Applications/GitKraken.app/Contents/Resources/app.asar` (312,749,302 bytes) |
| **`app.asar` SHA-256** | `3c288d3beaa3b443f49dd337581ac8b32a07454790cc1829dc4f813ec1be3de3` |
| **REA Toolkit** | `rea-agents@7.2.0` (`https://github.com/morluto/rea`) |
| **Node.js Runtime for REA** | `v24.22.3` |
| **Base Leviathan Branch** | `feat/gitkraken-parity` (branched from `main`) |

---

## 2. REA Static Evidence Ledger

All static archive inventories, targeted extractions, and JavaScript application analyses were performed using `npx -y rea-agents@latest` against `/Applications/GitKraken.app/Contents/Resources/app.asar` with `--integrity-policy record-and-continue`.

> **Recorded Integrity Note:** 23 unpacked native binaries in `app.asar.unpacked` (including `git/bin/git`, `gkcli/gk`, and native `.node` addons) carry macOS post-packaging code signatures that differ from their pre-signing ASAR block digests. REA explicitly recorded these 23 entries as `observed-untrusted` (`hash_status: "mismatched"`). All 8 extracted JavaScript/JSON application files passed extraction with **0 integrity contradictions**.

| Operation | Scope | Primary Evidence ID | Summary / Linked Evidence ID | Key Observations & Limitations |
| --- | --- | --- | --- | --- |
| `inspect_artifact` | Complete `app.asar` container inventory (`agm_547676e7b9e700509522b822b33017fc9fd2851f4f37371625fa1cd24b0ec693`) | `ev_1abd4ae97f5500b175d8be5b0b80e4b542d423234d9c464a7939ac42411a1ddf` | Inventory: `ev_0a88237fce6e648557484bb3acf92a834ebc714ab9fb009403942107eb05371d`<br>Summary: `ev_9aa11738732aa200b21ae7365af8743e511ef6178d48183f3cebc9cf989da46c`<br>Occurrences view: `ev_f0d38dd16db279ce8ee0afa09566a6ff800290f41419e13d74a79ab842e5053b` | `source_complete: true`; 37,180 nodes, 55,142 occurrences, 55,025 edges; 23 unpacked Mach-O digest contradictions recorded; static inventory only. |
| `extract_artifact` | 8 selected regular occurrences (`aex_3101e49125870c2cc83d6742d4932bb9434d0dd15d1117f40f5a6a41efb7bc1b`) | `ev_d7bc1a7bc0661e40a21574dcd26a11e0059a601b358e51cc69a39024e9dc3384` | Summary: `ev_b4db045cbbf975cd7c95aa0da67375445b9e8113d6666b1bf8eeb3840c83c8d5` | 8 files (21,814,049 bytes), 0 integrity contradictions: `package.json`, `src/keyBindings/{shared,darwin}.json`, `src/js/redux/domain/Rebase/GitSequenceEditorClient.js`, `src/main/static/main.bundle.js`, `src/render/static/entryPoints/main/render.bundle.js`, `src/render/static/entryPoints/worker/worker.bundle.js`, `src/main/static/defaultThemes/dark.jsonc-default`. |
| `analyze_javascript_application` | 5 core JS/manifest sources (`--semantic-analysis structure-only`, 2048 MiB worker heap) | `ev_f6d0f065574a56286a1529eecb354c97a0d1e2a766547f2485a9d66e8506a89f` | Summary: `ev_0549f53c9745d3b06047cdd80bc5fe98d542e5faa8fddeda9e6b7c3309730753` | Inert static AST parse (never executed); 44,086 unselected vendor/asset files outside scope; semantic unknowns capped at 100,000. |

### Selected Extracted Occurrence IDs (from `ev_0a88237f...`)

- `package.json`: `occ_f74ac3680f9001cc2e9b3698633d6dac20a69bed68de905de7163ef5832038df`
- `src/keyBindings/shared.json`: `occ_7cb38fea1d87319bee35c3a2e1ce70cf5b611a0c820bf745101b7e77de4636b`
- `src/keyBindings/darwin.json`: `occ_a447a85ac46e8e711b8a7f5d4a809b38d892ee179591d54839b17fecec179d3f`
- `src/js/redux/domain/Rebase/GitSequenceEditorClient.js`: `occ_9072b1f4ae34a4e510cd2d592f3563be90ae845d4659ee96672e613736f95926`
- `src/main/static/main.bundle.js`: `occ_01cea737b29fc8df17eb3d3a1e3f00277f0afa5f0d9e9e0b77111e58a03dadbc`
- `src/render/static/entryPoints/main/render.bundle.js`: `occ_8abd55ca2a37b0bd4e023895d15b5d6cb91a0381858b334d8162d132bc8a647b`
- `src/render/static/entryPoints/worker/worker.bundle.js`: `occ_da5e8ccba271ef55db68d37d28ab5fb801731d8467adbb257b773f68c117760e`

---

## 3. Recovered Behavioral Specifications (GitKraken v12.8.0)

### 3.1 Worktrees (Priority 1 — Missing in Leviathan)

**Evidence:** `ev_d7bc1a7b...` (`main.bundle.js` @1135090–1135951; `render.bundle.js` @341794–347500, @2065692, @7867501, @9643297–9645200, @10293702–10294710, @10582537, @11252000–11265500)

1. **Git CLI Primitives:**
   - **List:** `git worktree list --porcelain -z` (NUL-separated fields). Parsed fields per entry:
     - `worktree <path>` → normalized working tree path
     - `HEAD <sha>` → current commit OID (nullable for unborn/bare)
     - `branch <refs/heads/...>` → checked-out local branch full ref
     - `detached` → detached HEAD (`branch = "HEAD"` / `detached = true`)
     - `bare` → bare repository entry (`bare = true`)
     - `locked` / `locked <reason>` → locked state + optional reason string
     - `prunable` / `prunable <reason>` → prunable state + optional reason string
     - The first entry is always the main worktree (`isMain = true`), and its path is recorded as `mainRepoWorkdir` for all linked entries.
   - **Add / Create:** `git worktree add [-b <newBranch>] [--no-track] [--detach] <destPath> [<commitish>]`
     - Default destination path convention (`buildWorktreeWorkdir`): `<mainRepoWorkdir>.worktrees/<branchName>` (sibling `.worktrees` directory outside the working tree so it never appears as untracked files).
     - Supports creating from an existing local branch (only if not already checked out in any worktree), a remote branch (auto-tracking local branch or `--no-track`), a new branch from any commit/ref (`-b <name> <base>`), or a detached worktree (`--detach <commit>`).
     - After creation, prompts/allows opening immediately in a new tab (or current tab).
   - **Lock / Unlock:**
     - `git worktree lock [--reason <reason>] <path>` (executed from `mainRepoWorkdir`; unavailable on main worktree or already-locked worktrees).
     - `git worktree unlock <path>` (executed from `mainRepoWorkdir`; shown when locked).
   - **Prune:** `git worktree prune` (executed from `mainRepoWorkdir`; clears stale metadata for deleted worktree directories).
   - **Remove:**
     - `git worktree remove <path>` (refused on main worktree).
     - If removal fails with `"cannot remove a locked working tree"`, `"contains modified or untracked files"`, or `"working trees containing submodules cannot be moved or removed"`, prompts the user and retries with **double force**: `git worktree remove --force --force <path>` (required by Git to remove locked or submodule-containing worktrees).
     - **Remove Worktree and Delete Branch:** removes the linked worktree first, then runs `git branch -D <shortName>` on `mainRepoWorkdir` (omitted when detached).
2. **Cross-Worktree Branch Awareness & Checkout UX:**
   - Local branches checked out in another worktree are marked with a worktree indicator in both the sidebar and commit graph ref pills.
   - Attempting to check out a branch already checked out in another worktree does **not** invoke a failing `git checkout`; instead, the UI offers **Open Worktree** (opening or focusing that worktree's tab).
   - Attempting to delete a branch checked out in a linked worktree replaces "Delete Branch" with **Remove Worktree** and **Remove Worktree & Delete Branch**.
   - **File-system watching for worktrees (`render.bundle.js` @261763–266289):** linked worktrees have a `.git` file pointing into `<commonGitDir>/worktrees/<name>`. Shared refs (`refs/`, `packed-refs`, `config`) live in `commonGitDir`, while `HEAD`, `index`, and `config.worktree` are per-worktree. Watching both the worktree directory and the common git dir keeps tabs synchronized.

### 3.2 Commit Graph, Filtering & Comparison

**Evidence:** `ev_d7bc1a7b...` (`render.bundle.js` @342400–343500, @1735401, @9960401)

- **Columns:** Ref labels, Graph lanes, Commit Message, Author, Date, SHA (with responsive hiding/configuration).
- **Solo & Hide Branch Filtering:** Every local/remote branch and remote group supports `toggleShown` (Hide) and `toggleSoloed` (Solo), plus a `showAll` reset action, filtering the revwalk to include only soloed refs or exclude hidden refs.
- **Multi-Commit Comparison:** Selecting two commits or choosing "Compare with…" diffs `tree(A)` against `tree(B)` showing all changed files, +/- stats, and per-file unified/split diffs.
- **Graph Search:** Searches message, author, email, SHA prefix, and ref names.

### 3.3 Working Tree, Staging, Line Staging & Diffs

**Evidence:** `ev_d7bc1a7b...` (`render.bundle.js` @2092904–2097262, @11511159–11512800)

- **Granular Staging:** File-level, Hunk-level, AND **Line-level** (`stageLine` / `stageSelection`, `unstageLine` / `unstageSelection`, `discardLine` / `discardSelection`). Implemented cleanly via synthesized minimal unified patches applied via `git apply --cached` (stage), `git apply --cached -R` (unstage), or `git apply -R` (discard, with backup for undo).
- **Diff View Modes:** Unified (Inline) and Split (Side-by-side), plus **Ignore Whitespace** toggle (`git diff -w` / `DiffOptions::ignore_whitespace(true)`), rename detection, binary & LFS pointer banners.

### 3.4 Committing

**Evidence:** `ev_d7bc1a7b...` (`render.bundle.js` @380998, @1435640–1436928, @1536440, @3392041, @3406870)

- Supports `git commit --file=-` with optional flags:
  - `--amend` (prefills HEAD commit summary & description)
  - `--no-verify` (Skip Git Hooks)
  - `-S` / `--no-gpg-sign` (respects `commit.gpgSign` default from git config, allows per-commit override)
  - **Commit & Push** (`⌘⇧↩`): commits and immediately pushes the current branch.

### 3.5 Branches, Merge, Rebase, Stash, Remotes & Drag-and-Drop

**Evidence:** `ev_d7bc1a7b...` (`render.bundle.js` @335425–336300, @1544229, @2260388, @4038001, @7661849, `src/keyBindings/{shared,darwin}.json`)

- **Merge Preferences:** Default merge, Fast-Forward Only (`--ff-only`), Create Merge Commit (`--no-ff`), Squash Merge (`--squash`).
- **Cherry-pick & Revert:** Standard commit or `--no-commit` (stages changes without committing).
- **Stash:** Save (message + untracked), Apply, Pop, Drop, and **Create Branch from Stash** (`git stash branch <name> stash@{n}`).
- **Remotes:** Fetch All (`--all --prune`), Fetch Single Remote (`git fetch --prune <remote>`), Add Remote, **Edit Remote URL** (`git remote set-url <name> <url>`), Remove Remote.
- **Drag-and-Drop:** Dragging one branch onto another branch (in Sidebar or Graph) presents contextual Merge / Rebase / Fast-Forward actions; dragging a local branch onto a remote pushes it.
- **Keyboard Shortcuts (`src/keyBindings/shared.json`):** `⌘B` new branch, `⌘F` commit search, `⌥⌘F` sidebar filter, `⌘J` toggle sidebar, `⌘⇧S` stage all, `⌘⇧U` unstage all, `⌘⇧M` focus commit message, `⌘↩` commit, `⌘⇧↩` commit & push, `⌘S` save & resolve merge editor, `⌥⌘Z` / `⇧⌥⌘Z` git undo/redo (preserving macOS native text undo on `⌘Z`).

---

## 4. Leviathan Pre-Existing Baseline Summary

Before this branch, Leviathan (`core/` Rust + `app/` SwiftUI) already implemented:
- Commit graph (`graph.rs`, `GraphView.swift`): topological branch grouping, colored lanes, merge nodes, ref pills (local+remote merged), WIP row, avatars, keyboard ↑/↓, search, load more.
- Working tree & diffs (`status.rs`, `diff.rs`, `InspectorView.swift`, `DiffView.swift`): file & hunk stage/unstage/discard, unified & split diff, syntect highlighting, binary/LFS banners, rename detection.
- Committing (`ops.rs`): summary/description, 72-char counter, amend prefill, real `git commit` CLI.
- Branches/Tags/Remotes/Stash (`refs.rs`, `ops.rs`, `SidebarView.swift`): create/checkout/rename/delete/upstream, ahead/behind, fetch all, pull (merge/ff-only/rebase), push (auto `-u`, force-with-lease), add/remove remote, stash save/apply/pop/drop, tag create/push/delete.
- History rewriting & conflicts (`rebase.rs`, `conflict.rs`, `RebaseSheet.swift`, `MergeEditorView.swift`): merge, rebase, interactive rebase (drag reorder, pick/reword/squash/fixup/drop), cherry-pick, revert, reset (soft/mixed/hard), conflict banner + 3-way merge editor.
- Code insight & extras (`insight.rs`, `extras.rs`, `backup.rs`): blame with age heatmap, file history (`--follow`), submodules, Git LFS, PR integration (`gh`/`glab`), undo/redo journal with 7-day discard backups, native macOS window tabs, FSEvents watcher.

**Major Gaps Identified:**
1. **Worktrees (P0):** Completely absent (list, add, open, lock/unlock, prune, remove, remove+delete branch, branch-in-worktree indicators & safe checkout/delete handling, common `.git` watcher).
2. **Line-level staging/unstaging/discarding (P1):** Only hunk-level existed.
3. **Compare two commits / branches (P1):** Missing.
4. **Graph branch filtering — Solo & Hide (P1):** Missing.
5. **Commit options — Skip hooks (`--no-verify`), Signing indicator/toggle, Commit & Push (P1):** Missing.
6. **Merge options (`--no-ff`, `--ff-only`, `--squash`) & Cherry-pick/Revert `--no-commit` (P2):** Only default merge/cherry-pick/revert existed.
7. **Drag-and-drop on branches (P2):** Missing.
8. **Diff ignore-whitespace toggle, Create branch from stash, Fetch single remote, Edit remote URL, GitKraken-aligned shortcuts (P2):** Missing.
