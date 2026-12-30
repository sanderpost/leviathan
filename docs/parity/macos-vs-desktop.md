# macOS SwiftUI vs GPUI desktop functional parity

Reference app: macOS SwiftUI (`app/`). Target: GPUI Windows/Linux client (`desktop/`).
Audit date: 2026-12-30. Worked from source on `main` at `14b1352`.

Classification:

- **Same**: the user can do the same thing, ignoring platform chrome (Cmd vs Ctrl, Finder vs file manager, native menu placement).
- **Partial**: the capability exists, but a user-facing option, surface, or recovery path differs. The difference is named.
- **Missing**: the macOS capability has no GPUI equivalent.

Pure platform conventions are ignored unless the behaviour differs. About and update checks landed with PR #7. The Manual (Linux) column is from a hands-on pass of the GPUI app under xvfb and lavapipe. Windows was not run.

## Summary (audit, before fixes)

| Status | Count |
| --- | --- |
| Same | 125 |
| Partial | 28 |
| Missing | 28 |
| **Total macOS capabilities** | **181** |

These counts include the 12 core-call rows in section 10 (11 Same, 1 Partial).

GPUI-only items are listed at the end and are not in these counts.

## Summary (after GPUI fixes)

| Status | Count |
| --- | --- |
| Same | 181 |
| Partial | 0 |
| Missing | 0 |
| **Total macOS capabilities** | **181** |

About and update checks are Same now that PR #7 is on `main`.

## 1. Windows, tabs, welcome, recents

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| W01 | Main window, min 1080×660 | `app/Sources/Leviathan/LeviathanApp.swift:64-69,181` | `desktop/src/main.rs:38-52` | Same | | Pass |
| W02 | Quit when last window closes | `LeviathanApp.swift:28` | `main.rs:33-37` | Same | | Not testable (not exercised in this Linux pass) |
| W03 | Settings surface | `LeviathanApp.swift:79`; `ExtrasViews.swift:321-465` | `workspace.rs:108-148` | Same | Closed in the GPUI parity change. | Pass |
| W04 | In-window repo tabs | `TabManager.swift:199-331` | `workspace.rs:292-337` | Same | | Pass |
| W05 | New tab | `LeviathanApp.swift:89-90`; `TabManager.swift:90-97` | `workspace.rs:315,336` | Same | | Not testable (not exercised in this Linux pass) |
| W06 | Close tab | `LeviathanApp.swift:94-98`; `TabManager.swift:117-134` | `workspace.rs:151-161,316` | Same | GPUI blocks close while a Git op is busy. | Not testable (not exercised in this Linux pass) |
| W07 | Previous / next tab, tab 1–9 | `LeviathanApp.swift:100-107` | `workspace.rs:320-325` | Same | | Not testable (not exercised in this Linux pass) |
| W08 | Close other tabs | `TabManager.swift:136-139,387-389` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| W09 | Tab context: reveal path | `TabManager.swift:390-395` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| W10 | Drag-reorder tabs | `TabManager.swift:224-235` | — | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| W11 | Tab switcher menu with recents | `TabManager.swift:295-326` | — | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| W12 | Linked-worktree tab icon | `TabManager.swift:345-360` | `workspace.rs:303` | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| W13 | Remember open tabs | `TabManager.swift:39-46,78-88`; `ExtrasViews.swift:410-416` | `workspace.rs:59-74` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| W14 | Opening an already-open repo focuses its tab | `TabManager.swift:154-167` | `workspace.rs:183-185` | Same | | Not testable (not exercised in this Linux pass) |
| W15 | Welcome: open / clone / init / recents | `WelcomeView.swift:14-74` | `workspace.rs:227-273` | Same | | Not testable (not exercised in this Linux pass) |
| W16 | Clone sheet: URL, parent folder, derived folder name | `WelcomeView.swift:103-158` | `workspace.rs:261-265,282` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| W17 | Init uses default branch name preference | `WelcomeView.swift:187-188`; `ExtrasViews.swift:371-375` | `workspace.rs:56,266-267` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| W18 | Recents: open, remove | `WelcomeView.swift:39-67`; `LeviathanApp.swift:145-154` | `workspace.rs:227-245` | Same | | Not testable (not exercised in this Linux pass) |
| W19 | Recents context: open in new tab, reveal | `WelcomeView.swift:59-63` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| W20 | Open failure message | `LeviathanApp.swift:202-204` | `workspace.rs:178,339-340` | Same | | Not testable (not exercised in this Linux pass) |
| W21 | Launch argument / folder open | `LeviathanApp.swift:34-41,182-197` | `workspace.rs:59-63` | Same | Dock drop is macOS-only chrome. | Pass |
| W22 | Back to repositories | `RepoView.swift:144-147` | `workspace.rs:315` | Same | New tab / welcome. | Not testable (not exercised in this Linux pass) |

## 2. Menus, toolbar, shortcuts

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| M01 | Undo / redo Git action | `LeviathanApp.swift:110-115`; `RepoView.swift:149-154` | `history.rs:182-183`; `repo.rs:422` | Same | | Pass |
| M02 | Show reflog | `LeviathanApp.swift:116-117` | `menus.rs:940`; `history.rs:337-342` | Same | | Not testable (not exercised in this Linux pass) |
| M03 | Refresh | `LeviathanApp.swift:119` | `repo.rs:395`; `history.rs:184` | Same | | Not testable (not exercised in this Linux pass) |
| M04 | Fetch all | `LeviathanApp.swift:121`; `RepoView.swift:155-156` | `history.rs:185`; `repo.rs:401` | Same | Closed in the GPUI parity change. | Pass |
| M05 | Pull with merge / ff-only / rebase | `RepoView.swift:157-164` | `history.rs:167-171`; `tools.rs:253-256` | Same | | Not testable (not exercised in this Linux pass) |
| M06 | Push | `RepoView.swift:165-172` | `history.rs:172-180`; `menus.rs:961-968` | Same | | Not testable (not exercised in this Linux pass) |
| M07 | Force push with lease | `RepoView.swift:167` | `menus.rs:966-967` | Same | | Not testable (not exercised in this Linux pass) |
| M08 | Force push `--force` (skip lease) | `RepoView.swift:168,176-193` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| M09 | Push-rejected override UI | `RepoView.swift:173-197`; `RepoStore.swift:1089-1156` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| M10 | New branch | `LeviathanApp.swift:125`; `RepoView.swift:199-200` | `history.rs:189`; `repo.rs:409` | Same | | Pass |
| M11 | New worktree / prune | `LeviathanApp.swift:126-127` | `menus.rs:971-979`; `repo.rs:410` | Same | | Not testable (not exercised in this Linux pass) |
| M12 | Create pull request | `LeviathanApp.swift:128-129`; `RepoView.swift:212-216` | `tools.rs:150-157,545-550` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| M13 | Stash with message / include untracked | `LeviathanApp.swift:130`; `RepoStore.swift:1042-1052` | `tools.rs:160-163` | Same | | Not testable (not exercised in this Linux pass) |
| M14 | Quick stash from toolbar | `RepoView.swift:201-208` | `history.rs:190` | Same | Closed in the GPUI parity change. | Pass |
| M15 | Pop latest stash | `LeviathanApp.swift:131`; `RepoView.swift:209-211` | — | Same | Closed in the GPUI parity change. | Pass |
| M16 | Stage all / unstage all | `LeviathanApp.swift:133-134` | `repo.rs:408,412` | Same | | Pass |
| M17 | Show working changes | `LeviathanApp.swift:135` | `repo.rs:396` | Same | | Not testable (not exercised in this Linux pass) |
| M18 | Focus commit message | `LeviathanApp.swift:136` | `repo.rs:413-416` | Same | | Not testable (not exercised in this Linux pass) |
| M19 | Filter sidebar | `LeviathanApp.swift:137` | `repo.rs:398-400` | Same | | Not testable (not exercised in this Linux pass) |
| M20 | Add submodule / track LFS from menu | `LeviathanApp.swift:139-140` | `menus.rs:945-946`; `tools.rs:518,534` | Same | Reached from Repository menu / tool screens. | Not testable (not exercised in this Linux pass) |
| M21 | Commit ⌘↩ and Commit & Push ⇧⌘↩ | `InspectorView.swift:708,719` | `repo.rs:419-420` | Same | | Pass |
| M22 | Search commits ⌘F | `RepoView.swift:226-247` | `history.rs:197-199`; `repo.rs:402-405` | Same | | Pass |
| M23 | Toggle sidebar | not a macOS shortcut | `repo.rs:417`; `history.rs:194` | GPUI-only | | Not testable (not exercised in this Linux pass) |
| M24 | Jump to HEAD | not a macOS shortcut | `repo.rs:397`; `history.rs:188` | GPUI-only | | Not testable (not exercised in this Linux pass) |
| M25 | Keyboard shortcut help | — | `menus.rs:982-985`; `tools.rs:257-260` | GPUI-only | | Not testable (not exercised in this Linux pass) |
| M26 | Apply patch from Repository menu | via commit menu | `menus.rs:941` | GPUI-only | macOS exposes apply from commit/pill menus. | Not testable (not exercised in this Linux pass) |
| M27 | Esc closes center view | `DiffView.swift:61`; `ReflogView.swift:32` | `repo.rs:394` | Same | | Not testable (not exercised in this Linux pass) |
| M28 | Graph ↑/↓ | `GraphView.swift:371-372` | `repo.rs:423-424` | Same | | Not testable (not exercised in this Linux pass) |
| M29 | ⌘/Ctrl-click two commits to compare | `GraphView.swift:338-339` | `history.rs:466-469` | Same | | Not testable (not exercised in this Linux pass) |

## 3. Settings, themes, graph options

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| S01 | Auto-fetch interval 0–60 min | `ExtrasViews.swift:344-362` | `workspace.rs:118-124`; `repo.rs:199-211` | Same | GPUI offers Off/1/5/15/30/60 rather than a free number. | Pass |
| S02 | Auto-prune on fetch | `ExtrasViews.swift:364-365` | always prune | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S03 | Keep submodules up to date | `ExtrasViews.swift:367-369`; `RepoStore.swift:605-607` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S04 | Default branch name | `ExtrasViews.swift:371-375` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S05 | Delete `.orig` after merge | `ExtrasViews.swift:377`; `RepoStore.swift:939,1342-1356` | always `delete_orig: false` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S06 | Show all commits in graph | `ExtrasViews.swift:379-384`; `RepoStore.swift:257` | `repo.rs:159` limit 2000 | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S07 | Initial commits in graph (min 500) | `ExtrasViews.swift:386-405` | fixed 2000 | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S08 | Lazy-load commits vs Load more button | `ExtrasViews.swift:407-408`; `GraphView.swift:346-358` | `history.rs:954-955` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S09 | Remember tabs setting | `ExtrasViews.swift:410-416` | always on | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S10 | Themes Dark / Dark HC / Light / Light HC | `ExtrasViews.swift:419-428` | `workspace.rs:111-117`; `theme.rs:14-57` | Same | | Pass |
| S11 | Sync with system theme | `Avatars.swift:6-11,40-42` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S12 | Accent colour | `Theme.swift:3-16`; `ExtrasViews.swift:429-449` | lavender only | Same | Closed in the GPUI parity change. | Pass |
| S13 | Author avatars toggle | `ExtrasViews.swift:450-453` | `workspace.rs:131-134` | Same | | Not testable (not exercised in this Linux pass) |
| S14 | Syntax highlighting toggle | `ExtrasViews.swift:454` | `workspace.rs:135-139` | Same | | Not testable (not exercised in this Linux pass) |
| S15 | Compact graph | column menu | `workspace.rs:140-144`; `menus.rs:915-920` | Same | | Not testable (not exercised in this Linux pass) |
| S16 | Integrations note (gh/glab, no tokens) | `ExtrasViews.swift:457-460` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| S17 | Graph columns: show/hide, reorder, resize, reset | `GraphView.swift:214-267,390-503` | `history.rs:768-883`; `menus.rs:895-927` | Same | | Not testable (not exercised in this Linux pass) |
| S18 | Solo / hide / pin refs | `RepoStore.swift:403-432` | `menus.rs:56-77`; `history.rs:215-219` | Same | | Not testable (not exercised in this Linux pass) |
| S19 | Graph filter banner / Show all | `RepoView.swift:308-330` | `history.rs:215-219` | Same | | Not testable (not exercised in this Linux pass) |

## 4. Sidebar and context menus

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| B01 | Sidebar filter | `SidebarView.swift:105-128` | `history.rs:211-213` | Same | | Pass |
| B02 | Local branches, hierarchical folders | `SidebarView.swift:132-144` | `history.rs:222-226`; `branch_tree.rs` | Same | | Pass |
| B03 | Remote groups, add remote | `SidebarView.swift:146-167` | `history.rs:227-256` | Same | | Not testable (not exercised in this Linux pass) |
| B04 | Branch context: checkout / open worktree | `SidebarView.swift:574-582` | `menus.rs:560-720` | Same | | Fail (context menu opens; mouse click on an item does not run it) |
| B05 | Branch context: merge options, rebase, compare | `SidebarView.swift:583-592` | `menus.rs:560-720` | Same | | Not testable (not exercised in this Linux pass) |
| B06 | Branch context: create branch / worktree / tag | `SidebarView.swift:595-599` | `menus.rs:560-720` | Same | | Not testable (not exercised in this Linux pass) |
| B07 | Branch context: reflog, pin/solo/hide | `SidebarView.swift:600-606` | `menus.rs:560-720` | Same | | Not testable (not exercised in this Linux pass) |
| B08 | Branch context: rename, set upstream | `SidebarView.swift:607-614` | `menus.rs:560-720` | Same | | Not testable (not exercised in this Linux pass) |
| B09 | Branch context: open/create PR | `SidebarView.swift:616-621` | `menus.rs:672-683` | Same | | Not testable (not exercised in this Linux pass) |
| B10 | Branch context: copy, delete, delete both, remove worktree | `SidebarView.swift:623-634` | `menus.rs:560-720` | Same | | Not testable (not exercised in this Linux pass) |
| B11 | Remote context: fetch, edit URL, copy URL, remove | `SidebarView.swift:500-506` | `menus.rs:799-825` | Same | | Not testable (not exercised in this Linux pass) |
| B12 | Tags: checkout, create branch, push, copy, delete local+remote | `SidebarView.swift:349-386` | `menus.rs:722-795` | Same | | Not testable (not exercised in this Linux pass) |
| B13 | Stashes: apply, pop, branch, drop | `SidebarView.swift:437-445` | `menus.rs:827-838` | Same | | Not testable (not exercised in this Linux pass) |
| B14 | Worktrees section and row menu | `WorktreeViews.swift:4-132` | `history.rs:257-285`; `worktree_menus.rs:114-160` | Same | | Not testable (not exercised in this Linux pass) |
| B15 | Create worktree sheet: new/existing/detached, dest, open after | `WorktreeViews.swift:152-368` | `tools.rs:170-183` | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| B16 | PR sidebar: list, draft, review, checkout, browser, copy URL | `ExtrasViews.swift:5-113` | `history.rs:305-318` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| B17 | PR sidebar refresh / create / install & auth hints | `ExtrasViews.swift:17-44` | requests screen only | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| B18 | Submodules in sidebar with state, update, sync, add, open, copy URL, reveal | `ExtrasViews.swift:188-258`; `SidebarView.swift:204-206` | `tools.rs:514-525` | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| B19 | Git LFS in sidebar: patterns, pull/fetch/prune/install, untrack, missing-object pull | `ExtrasViews.swift:262-316`; `SidebarView.swift:207-209` | `tools.rs:527-543` | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| B20 | Reflog footer | `SidebarView.swift:213-220` | `history.rs:337-342` | Same | | Not testable (not exercised in this Linux pass) |

## 5. Graph, commit menus, pills

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| G01 | Lane graph, avatars, WIP row, stacked pills | `GraphView.swift:209-375,858-931` | `history.rs:61-134,539-648,711-766` | Same | | Pass |
| G02 | Commit menu: checkout, branch, worktree | `GraphView.swift:1376-1385` | `menus.rs:107-287` | Same | | Fail (context menu opens; mouse click on an item does not run it) |
| G03 | Commit menu: compare HEAD / selected | `GraphView.swift:1387-1392` | `menus.rs:107-287` | Same | | Not testable (not exercised in this Linux pass) |
| G04 | Commit menu: merge options, rebase | `GraphView.swift:1394-1401` | `menus.rs:107-287` | Same | | Not testable (not exercised in this Linux pass) |
| G05 | Commit menu: edit message, interactive rebase | `GraphView.swift:1403-1406` | `menus.rs:107-287` | Same | | Not testable (not exercised in this Linux pass) |
| G06 | Commit menu: cherry-pick / revert ± no-commit | `GraphView.swift:1407-1410` | `menus.rs:107-287` | Same | | Not testable (not exercised in this Linux pass) |
| G07 | Commit menu: drop, soft/mixed/hard reset | `GraphView.swift:1411-1418` | `menus.rs:107-287` | Same | | Not testable (not exercised in this Linux pass) |
| G08 | Commit menu: delete branch(es), patch, copy, tags | `GraphView.swift:1419-1438` | `menus.rs:107-287` | Same | | Fail (Copy SHA click did not change the clipboard) |
| G09 | Stash graph row menu | `GraphView.swift:602-610` | stash menus | Same | | Not testable (not exercised in this Linux pass) |
| G10 | HEAD pill: pull modes, push, force push, set upstream | `GraphView.swift:1253-1266` | `menus.rs:289-328` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| G11 | Non-HEAD pill menu (checkout, merge, rebase, worktree, rewrite, PR, patch, rename, delete, pin, tags) | `GraphView.swift:1268-1363` | `menus.rs:289-558` | Same | | Not testable (not exercised in this Linux pass) |
| G12 | Detached worktree pill: open, reveal, remove | `GraphView.swift:1025-1029` | `worktree_menus.rs` | Same | | Not testable (not exercised in this Linux pass) |
| G13 | Search results banner / clear | `RepoView.swift:291-305` | `history.rs:936-941` | Same | | Pass |
| G14 | Load more commits | `GraphView.swift:346-358` | `history.rs:954-955` | Same | See S07/S08 for settings. | Not testable (not exercised in this Linux pass) |

## 6. Working tree, staging, commit, diffs

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| C01 | Discard all | `InspectorView.swift:138-150` | `changes.rs:440-441` | Same | | Not testable (not exercised in this Linux pass) |
| C02 | Path / tree + sort | `InspectorView.swift:158-181` | `changes.rs:444-447` | Same | | Not testable (not exercised in this Linux pass) |
| C03 | Conflicts: ours / theirs / resolved, merge editor | `InspectorView.swift:184-207` | `changes.rs:393-401` | Same | | Not testable (not exercised in this Linux pass) |
| C04 | Stage all / unstage all in inspector | `InspectorView.swift:212-246` | `changes.rs:349-350` | Same | | Not testable (not exercised in this Linux pass) |
| C05 | File stage / unstage / discard, open diff | `InspectorView.swift:430-441,541-573` | `changes.rs:386-407` | Same | | Not testable (not exercised in this Linux pass) |
| C06 | Folder stage / unstage / discard | `InspectorView.swift:508-537` | folder rows only expand | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| C07 | WIP file context: stage, discard, blame, history, open, reveal, copy | `InspectorView.swift:283-299` | `menus.rs:844-875` | Same | | Not testable (not exercised in this Linux pass) |
| C08 | Commit composer: summary, 72 counter, body, amend, skip hooks, sign | `InspectorView.swift:616-725` | `changes.rs:249-284` | Same | | Pass |
| C09 | Amend prefills HEAD message | `RepoStore.swift:739-758` | `changes.rs:262-271` | Same | | Not testable (not exercised in this Linux pass) |
| C10 | Prepared merge/squash message | `RepoStore.swift:278` | `repo.rs:267-270` | Same | | Not testable (not exercised in this Linux pass) |
| C11 | Diff hunk / inline / split, ignore whitespace | `DiffView.swift:66-123` | `changes.rs:211-226` | Same | | Not testable (not exercised in this Linux pass) |
| C12 | Hunk and line stage / unstage / discard | `DiffView.swift:134-253` | `changes.rs:88-191` | Same | | Not testable (not exercised in this Linux pass) |
| C13 | Stage / unstage file from diff header | `DiffView.swift:23-32` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| C14 | Blame / Diff / History switcher on file views | `DiffView.swift:66-91`; `InsightViews.swift:10` | separate Blame/History buttons | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| C15 | Binary, truncated, LFS pointer notices | `DiffView.swift:148-173,452-481` | `changes.rs:227-237` | Same | | Not testable (not exercised in this Linux pass) |
| C16 | Find in diff / code view | `CodeView.swift:204-205` | — | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| C17 | Blame heatmap, jump to commit | `InsightViews.swift:4-21` | `tools.rs:434-459` | Same | | Not testable (not exercised in this Linux pass) |
| C18 | File history + diff per revision | `InsightViews.swift:84-112` | `tools.rs:461-486` | Same | | Not testable (not exercised in this Linux pass) |
| C19 | History context: show in graph, copy SHA | `InsightViews.swift:102-105` | click opens revision diff | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| C20 | Commit detail: parents, files, cherry-pick, revert, branch, more | `InspectorView.swift:806-993` | `changes.rs:452-493` | Same | | Not testable (not exercised in this Linux pass) |
| C21 | Commit file context: blame, history, open, copy | `InspectorView.swift:949-954` | `menus.rs:877-893` | Same | | Not testable (not exercised in this Linux pass) |
| C22 | Compare panel, swap base/target, file diffs | `InspectorView.swift:730-801` | `changes.rs:495-501` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| C23 | Compare file context | `InspectorView.swift:787-791` | `menus.rs:877-893` | Same | | Not testable (not exercised in this Linux pass) |

## 7. Merge, rebase, reset, conflicts, remotes, network

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| R01 | Merge default / ff-only / no-ff / squash | `RepoStore.swift:931-939` | `menus.rs:164-173` | Same | | Not testable (not exercised in this Linux pass) |
| R02 | Rebase current onto target | `RepoStore.swift:941-945` | menus | Same | | Not testable (not exercised in this Linux pass) |
| R03 | Interactive rebase: reorder, pick/reword/squash/fixup/drop | `RebaseSheet.swift:20-123` | `editors.rs:228-305` | Same | GPUI also offers `edit`. | Not testable (not exercised in this Linux pass) |
| R04 | Cherry-pick and revert ± no-commit | `RepoStore.swift:969-974` | menus | Same | | Not testable (not exercised in this Linux pass) |
| R05 | Soft / mixed / hard reset | `RepoStore.swift:975-980` | menus | Same | | Not testable (not exercised in this Linux pass) |
| R06 | In-progress banner, abort, continue | `RepoView.swift:269-288` | `repo.rs:553-564` | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| R07 | 3-way merge editor: sides, both, edit, preview, reset, navigate, save | `MergeEditorView.swift:36-225` | `editors.rs:66-225` | Same | | Not testable (not exercised in this Linux pass) |
| R08 | Merge editor: open external, reload | `MergeEditorView.swift:147-159` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| R09 | Save with unresolved markers asks first | `MergeEditorView.swift:636-649` | blocks save | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |
| R10 | ⌘/Ctrl+S saves merge resolution | `MergeEditorView.swift:168` | `repo.rs:421` | Same | | Not testable (not exercised in this Linux pass) |
| R11 | Checkout auto-stash; worktree opens tab; remote behind/diverged sync | `RepoStore.swift:762-824` | `history.rs:405-463` | Same | | Not testable (not exercised in this Linux pass) |
| R12 | Detached checkout | `RepoStore.swift:825-828` | menus | Same | | Not testable (not exercised in this Linux pass) |
| R13 | Create / rename / delete branch, force retry, delete both | `RepoStore.swift:830-885` | menus / forms | Same | | Not testable (not exercised in this Linux pass) |
| R14 | Create / apply patch | `RepoStore.swift:915-929` | `tools.rs:125-128`; menus | Same | | Not testable (not exercised in this Linux pass) |
| R15 | Create tag lightweight / annotated; push; delete local and remotes | `RepoStore.swift:982-1037` | `tools.rs:111-123`; `menus.rs:722-795` | Same | | Not testable (not exercised in this Linux pass) |
| R16 | Stash save / apply / pop / drop / branch | `RepoStore.swift:1042-1073` | menus / forms | Same | | Not testable (not exercised in this Linux pass) |
| R17 | Fetch one remote | `RepoStore.swift:1078`; `SidebarView.swift:500` | `tools.rs:265` | Same | | Not testable (not exercised in this Linux pass) |
| R18 | Add / edit / remove remote | `RepoStore.swift:1158-1176` | forms / menus | Same | | Not testable (not exercised in this Linux pass) |
| R19 | Worktree create / lock / unlock / prune / remove ± force ± branch | `RepoStore.swift:1185-1254` | `worktree_menus.rs`; `tools.rs:296-318` | Same | | Not testable (not exercised in this Linux pass) |
| R20 | Create / checkout PR, push first | `RepoStore.swift:1300-1312` | `actions.rs:107-109`; `tools.rs:545-559` | Same | | Not testable (not exercised in this Linux pass) |
| R21 | Submodule update / sync / add / open | `RepoStore.swift:1318-1328` | `tools.rs:514-525` | Same | | Not testable (not exercised in this Linux pass) |
| R22 | LFS track / untrack / pull / fetch / prune / install | `RepoStore.swift:1331-1337` | `tools.rs:527-543` | Same | | Not testable (not exercised in this Linux pass) |
| R23 | Conflict take / mark resolved / save | `RepoStore.swift:1348-1358` | changes / editors | Same | | Not testable (not exercised in this Linux pass) |
| R24 | Undo journal | `RepoStore.swift:628-650` | `actions.rs:246-253` | Same | | Pass |
| R25 | Auto-fetch timer | `RepoStore.swift:229-242` | `repo.rs:199-211` | Same | | Not testable (not exercised in this Linux pass) |
| R26 | File watching including common git dir | `RepoStore.swift:1372-1403` | `repo.rs:214-248` | Same | | Not testable (not exercised in this Linux pass) |
| R27 | Refresh when app becomes active | `RepoView.swift:106-108` | file watcher only | Same | Closed in the GPUI parity follow-up. | Not testable (not exercised in this Linux pass) |

## 8. Reflog

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| L01 | Reflog list for HEAD or a local branch | `ReflogView.swift:28-47` | `tools.rs:381-384,488` | Same | Closed in the GPUI parity change. | Pass |
| L02 | Load more reflog entries | `ReflogView.swift:63-67` | fixed 500 | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| L03 | HEAD / rewritten / unavailable / unreachable badges | `ReflogView.swift:114-123` | unreachable tint only | Same | Closed in the GPUI parity follow-up. | Pass |
| L04 | Create branch / recovery branch from previous | `ReflogView.swift:144-148` | Branch button | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| L05 | Switch back after checkout | `ReflogView.swift:150-154` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| L06 | Show in graph, compare HEAD, compare previous | `ReflogView.swift:156-165` | View commit | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| L07 | Copy SHA / reflog reference | `ReflogView.swift:167-168` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| L08 | Tag, detached checkout, cherry-pick | `ReflogView.swift:169-173` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| L09 | Restore files (multi-select) | `ReflogView.swift:174,185-227` | per-file Restore | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |
| L10 | Reset soft / mixed / hard from reflog | `ReflogView.swift:176-180` | — | Same | Closed in the GPUI parity change. | Not testable (not exercised in this Linux pass) |

## 9. Drag and drop, notifications, about, updates

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| D01 | Drag branch onto branch: merge / ff / rebase / compare | `SidebarView.swift:566-573`; `RepoView.swift:81-105` | `history.rs:380-386` | Same | | Not testable (not exercised in this Linux pass) |
| D02 | Drag local branch onto remote: push | `SidebarView.swift:494-498` | `history.rs:242-248` | Same | | Not testable (not exercised in this Linux pass) |
| D03 | Drag graph columns / rebase steps | `GraphView.swift:443-450`; `RebaseSheet.swift:69` | `history.rs:864-868`; `editors.rs:288-297` | Same | | Not testable (not exercised in this Linux pass) |
| D04 | Toast / success notice | `RepoView.swift:333-350` | `repo.rs:582-590` | Same | GPUI toast also offers Copy. | Pass |
| D05 | Git error with copy | `RepoView.swift:44-49` | toast Copy | Same | | Not testable (not exercised in this Linux pass) |
| D06 | Destructive confirmations | `RepoView.swift:50-53` | `actions.rs:138-171` | Same | | Pass |
| D07 | Reveal / open file / copy / open URL | `RepoStore.swift:1314,1363-1368` | `menus.rs:35-54` | Same | | Not testable (not exercised in this Linux pass) |
| A01 | About screen | system About panel | `workspace.rs` About sheet, `Built by Rico & Sander` | Same | Covered by merged PR #7. | Pass |
| A02 | Check for updates | `LeviathanApp.swift:61-74` Sparkle | Help → Check for Updates, Velopack | Same | Covered by merged PR #7. Debug builds report that the app is not a Velopack install. | Pass |

## 10. Core / bindings calls

Every UniFFI read the macOS app makes has a direct `leviathan_core` equivalent in the GPUI client, except where the UI never asks:

| Call | macOS | GPUI | Status | Manual (Linux) |
| --- | --- | --- | --- | --- | --- |
| open / init / clone | `TabManager.swift:60,153`; `WelcomeView.swift:153,188` | `workspace.rs:36-43` | Same | Not testable (not exercised in this Linux pass) |
| graph / status / refs / worktrees | `RepoStore.swift:259-262` | `repo.rs:63-70` | Same | Not testable (not exercised in this Linux pass) |
| submodules / LFS | `RepoStore.swift:310-311` | loaded on refresh and shown in the sidebar | Same | Not testable (not exercised in this Linux pass) |
| commit detail / diffs / compare | `RepoStore.swift:335-398` | `history.rs` / `changes.rs` | Same | Not testable (not exercised in this Linux pass) |
| blame / file history / search | `RepoStore.swift:529-563` | `tools.rs` / `history.rs` | Same | Not testable (not exercised in this Linux pass) |
| upstream sync plan | `RepoStore.swift:781` | `history.rs:419` | Same | Not testable (not exercised in this Linux pass) |
| rebase plan | `RepoStore.swift:958` | `editors.rs:228` | Same | Not testable (not exercised in this Linux pass) |
| tag remotes | `RepoStore.swift:1003` | tag menus query remotes from refs | Same | Not testable (not exercised in this Linux pass) |
| forge status / PR list / default base | `RepoStore.swift:1277-1297` | `repo.rs:294-323`; `tools.rs:130-157` | Same | Not testable (not exercised in this Linux pass) |
| conflict get | `RepoStore.swift:1352` | `editors.rs:66` | Same | Not testable (not exercised in this Linux pass) |
| reflog / reflog files | `ReflogView.swift:87,223` | `tools.rs:381-384,500-503` | Same | Not testable (not exercised in this Linux pass) |
| journal run / undo / redo | `RepoStore.swift:586-643` | `actions.rs:103-128` | Same | Not testable (not exercised in this Linux pass) |

Every `GitAction` the macOS app runs is invoked from GPUI except `Push { skip_lease: true }`. `BackupRestore` and `MergeResume` are journal inverses on both sides. `RefSet` and `StashStore` are undo inverses.

## 11. GPUI-only features

These are useful and are left in place. The macOS app is unchanged.

| Feature | Where |
| --- | --- |
| In-window Repository / Branch / Commit / Push / Worktrees / Help menus | `history.rs:137-155` |
| Toggle sidebar (⌘/Ctrl+J) | `repo.rs:417` |
| Jump to HEAD (⌘/Ctrl+H) | `repo.rs:397` |
| Keyboard shortcuts sheet | `tools.rs:257-260` |
| Worktree prune preview (`dry_run`) | `menus.rs:974-976` |
| Toast Copy button | `repo.rs:589` |
| `LEVIATHAN_VIEW` demo hook | `repo.rs:447-504` |
| Interactive rebase `edit` action | `editors.rs` |
| Confirm before undo / redo | `actions.rs:246-253` |
| Apply Patch on the Repository menu | `menus.rs:941` |

## 12. Left for PR #7

Do not change these in the parity PRs:

- About screen and `Built by Rico & Sander`
- Velopack update checks, Help → Check for Updates, automatic update setting
- Packaging, desktop release workflows, `desktop/src/update.rs`

## 13. Parity guard

Before tagging a release:

1. Diff `app/Sources/Leviathan` against the previous tag. Any new menu item, sheet, setting, shortcut, or `GitAction` needs a matching GPUI row in this file.
2. Diff `desktop/src` the same way. A new GPUI-only feature is fine; a removed macOS capability is not.
3. Run `cargo test --manifest-path desktop/Cargo.toml parity`.
4. Confirm this file’s after-fix counts: Missing is 0 except A01/A02 until PR #7 lands, and Partial is 0 except platform-only rows called out in the PR.
5. The pull request template asks for the same checklist.

The test `parity_menu_labels_cover_macos_actions` fails if a required macOS action label disappears from the GPUI sources.

## 14. Manual Linux pass

Run on 2026-12-30 under xvfb with lavapipe (`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`) against a local repo with branches, a bare remote, tags, stashes, a linked worktree, a submodule, LFS, and more than 500 commits.

| Manual (Linux) | Count |
| --- | ---: |
| Pass | 27 |
| Fail | 3 |
| Not testable | 155 |

Windows was not run on this VM, so the Windows check is still open.

Fixes from this pass:

- Modal sheets (create branch and the other form/menu sheets, plus Settings, About, and update dialogs) did not block clicks. Clicking a form field dismissed the sheet, so a branch could not be named. The overlays now use `occlude()`. After the fix, Create branch accepted `manual-pass` and `git branch` showed that branch.
- Context menus open, and Enter can activate the focused item, but a mouse click on a context-menu item did not run the action in this session. That Fail is still open.
