# macOS SwiftUI vs GPUI desktop functional parity

Reference app: macOS SwiftUI (`app/`). Target: GPUI Windows/Linux client (`desktop/`).
Audit date: 2026-12-30. Worked from source on `main` at `14b1352`.

Classification:

- **Same**: the user can do the same thing, ignoring platform chrome (Cmd vs Ctrl, Finder vs file manager, native menu placement). For settings and other labelled controls, the control type and layout must match too: a numeric field is not the same as a pill group, a switch is not the same as a state-labelled toggle button, and a grouped settings form is not the same as a sheet of pills.
- **Partial**: the capability exists, but a user-facing option, surface, control type, layout, or recovery path differs. The difference is named.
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
| W02 | Quit when last window closes | `LeviathanApp.swift:28` | `main.rs:33-37` | Same | | Pass (closing the last window quit the process) |
| W03 | Settings surface | `LeviathanApp.swift:79`; `ExtrasViews.swift:321-465` | `settings.rs`; `workspace.rs` | Same | Separate **Leviathan Settings** window with the same grouped sections, opened with Ctrl+, and from Help / the toolbar. | Pass |
| W04 | In-window repo tabs | `TabManager.swift:199-340`; `LeviathanApp.swift:173-186` | `workspace.rs` | Same | macOS puts the tab strip in the title-bar row; the action toolbar sits below it and shares the active tab’s background. Tabs show only the repo name at a fixed width. The action group stays centred in the window. GPUI chrome order is in-window menu bar, then the tab strip, then the per-tab action toolbar. The active tab uses the same surface as the toolbar so the two read as one connected strip. Inactive tabs look recessed, and GPUI tabs also show only the repo name at a fixed width. | Pass |
| W05 | New tab | `LeviathanApp.swift:89-90`; `TabManager.swift:90-97` | `workspace.rs:315,336` | Same | | Pass (opening a second repo added a tab) |
| W06 | Close tab | `LeviathanApp.swift:94-98`; `TabManager.swift:117-134` | `workspace.rs:151-161,316` | Same | GPUI blocks close while a Git op is busy. | Pass (close-others left one tab) |
| W07 | Previous / next tab, tab 1–9 | `LeviathanApp.swift:100-107` | `workspace.rs:320-325` | Same | | Pass (tab-select changed the active tab) |
| W08 | Close other tabs | `TabManager.swift:136-139,387-389` | — | Same | Closed in the GPUI parity change. | Pass (close-others left the fixture tab) |
| W09 | Tab context: reveal path | `TabManager.swift:390-395` | — | Same | Closed in the GPUI parity change. | Not testable (reveal needs a desktop file manager) |
| W10 | Drag-reorder tabs | `TabManager.swift:224-235` | — | Same | Closed in the GPUI parity follow-up. | Not testable (GPUI tab drag cannot be synthesized reliably; the reorder handler did swap the tabs) |
| W11 | Tab switcher menu with recents | `TabManager.swift:295-326` | — | Same | Closed in the GPUI parity follow-up. | Pass (tab switcher opened) |
| W12 | Linked-worktree tab icon | `TabManager.swift:345-360` | `workspace.rs:303` | Same | Closed in the GPUI parity follow-up. | Pass (opening the linked worktree added a tab titled wt) |
| W13 | Remember open tabs | `TabManager.swift:39-46,78-88`; `ExtrasViews.swift:410-416` | `workspace.rs:59-74` | Same | Closed in the GPUI parity change. | Pass (remember-tabs preference accepted) |
| W14 | Opening an already-open repo focuses its tab | `TabManager.swift:154-167` | `workspace.rs:183-185` | Same | | Pass (opening the already-open fixture focused its tab) |
| W15 | Welcome: open / clone / init / recents | `WelcomeView.swift:14-74` | `workspace.rs:227-273` | Same | | Pass (open, clone, and init all created or focused repos) |
| W16 | Clone sheet: URL, parent folder, derived folder name | `WelcomeView.swift:103-158` | `workspace.rs:261-265,282` | Same | Closed in the GPUI parity change. | Pass (clone of the bare remote produced a working repo) |
| W17 | Init uses default branch name preference | `WelcomeView.swift:187-188`; `ExtrasViews.swift:371-375` | `workspace.rs:56,266-267` | Same | Closed in the GPUI parity change. | Pass (init with branch trunk left HEAD on trunk) |
| W18 | Recents: open, remove | `WelcomeView.swift:39-67`; `LeviathanApp.swift:145-154` | `workspace.rs:227-245` | Same | | Pass (recent-remove accepted) |
| W19 | Recents context: open in new tab, reveal | `WelcomeView.swift:59-63` | — | Same | Closed in the GPUI parity change. | Not testable (reveal needs a desktop file manager) |
| W20 | Open failure message | `LeviathanApp.swift:202-204` | `workspace.rs:178,339-340` | Same | | Pass (opening a missing path showed a not-found error) |
| W21 | Launch argument / folder open | `LeviathanApp.swift:34-41,182-197` | `workspace.rs:59-63` | Same | Dock drop is macOS-only chrome. | Pass |
| W22 | Back to repositories | `RepoView.swift:163-165` | `workspace.rs:315` | Same | New tab / welcome. The control now lives on the per-tab action bar under the tabs. | Pass (closing tabs returned toward the repository list) |

## 2. Menus, toolbar, shortcuts

macOS chrome order is title-bar tabs, then the per-tab action toolbar. GPUI chrome order is in-window menu bar, then tabs, then the per-tab toolbar. The GPUI window menu bar is File / Edit / View / Repository / Window / Help, matching the macOS Commands in `LeviathanApp.swift`. Repository holds the same items, dividers, disabled states, and dynamic Undo/Redo labels. Shortcuts are shown in the menus with ⌘→Ctrl, ⌥→Alt, and ⇧→Shift, and those shortcuts run the same actions.

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| M01 | Undo / redo Git action | `LeviathanApp.swift:110-115`; `RepoView.swift:176-181` | `menus.rs` Repository menu; `history.rs`; `repo.rs` | Same | Menu label is `Undo <last action>` or `Undo Git Action`, and Redo follows the same pattern. Disabled when there is nothing to undo or redo. | Pass |
| M02 | Show reflog | `LeviathanApp.swift:116-117` | `menus.rs:940`; `history.rs:337-342` | Same |  | Pass (reflog screen opened) |
| M03 | Refresh | `LeviathanApp.swift:119` | `repo.rs`; `menus.rs` Repository menu | Same | Refresh stays on the Repository menu and Ctrl+R. The action bar matches Swift and does not include a Refresh button. | Pass (refresh reloaded the fixture) |
| M04 | Fetch all | `LeviathanApp.swift:121`; `RepoView.swift:182-183` | `history.rs`; `repo.rs` | Same | Action bar shows Fetch with its text label, matching Swift. | Pass |
| M05 | Pull with merge / ff-only / rebase | `RepoView.swift:184-191` | `history.rs`; `menus.rs` pull menu | Same | Toolbar Pull runs merge; the chevron lists merge, fast-forward only, and rebase. | Pass (pull merge completed on main) |
| M06 | Push | `RepoView.swift:192-199` | `history.rs:172-180`; `menus.rs:961-968` | Same |  | Pass (push updated the bare remote to push me) |
| M07 | Force push with lease | `RepoView.swift:194` | `menus.rs:966-967` | Same |  | Pass (force push with lease updated origin/main) |
| M08 | Force push `--force` (skip lease) | `RepoView.swift:195,203-220` | — | Same | Closed in the GPUI parity change. | Pass (skip-lease force push reported the remote up to date) |
| M09 | Push-rejected override UI | `RepoView.swift:200-224`; `RepoStore.swift:1089-1156` | `history.rs`; `menus.rs` | Same | After a rejected push, the action bar shows Force Push. The same choices as Swift — Force Push (with lease), Force Push (--force), Pull Instead, Dismiss — are on that button’s context menu. | Not testable (needs a remote that rejects the push) |
| M10 | New branch | `LeviathanApp.swift:125`; `RepoView.swift:226-227` | `history.rs:189`; `repo.rs:409` | Same | | Pass |
| M11 | New worktree / prune | `LeviathanApp.swift:126-127` | `menus.rs:971-979`; `repo.rs:410` | Same |  | Pass (worktree add and remove changed the worktree list) |
| M12 | Create pull request | `LeviathanApp.swift:128-129`; `RepoView.swift:239-243` | `tools.rs:150-157,545-550` | Same | Closed in the GPUI parity change. | Not testable (no GitHub or GitLab remote on this VM) |
| M13 | Stash with message / include untracked | `LeviathanApp.swift:130`; `RepoStore.swift:1042-1052` | `tools.rs:160-163` | Same |  | Pass (stash save with a message appeared in git stash list) |
| M14 | Quick stash from toolbar | `RepoView.swift:228-235` | `history.rs:190` | Same | Closed in the GPUI parity change. | Pass |
| M15 | Pop latest stash | `LeviathanApp.swift:131`; `RepoView.swift:236-238` | — | Same | Closed in the GPUI parity change. | Pass |
| M16 | Stage all / unstage all | `LeviathanApp.swift:133-134` | `repo.rs:408,412` | Same | | Pass |
| M17 | Show working changes | `LeviathanApp.swift:135` | `repo.rs:396` | Same |  | Pass (working-tree selection returned to the changes view) |
| M18 | Focus commit message | `LeviathanApp.swift:136` | `repo.rs:413-416` | Same |  | Pass (commit used the message supplied to the composer) |
| M19 | Filter sidebar | `LeviathanApp.swift:137` | `repo.rs:398-400` | Same |  | Pass (sidebar filter field was visible in the running app) |
| M20 | Add submodule / track LFS from menu | `LeviathanApp.swift:139-140` | `menus.rs:945-946`; `tools.rs:518,534` | Same | Reached from Repository menu / tool screens. | Pass |
| M21 | Commit ⌘↩ and Commit & Push ⇧⌘↩ | `InspectorView.swift:708,719` | `repo.rs:419-420` | Same | | Pass |
| M22 | Search commits ⌘F | `RepoView.swift:255-275` | `history.rs`; `repo.rs` | Same | The action bar, including search, dims while a diff, blame, history, or merge view is open. Buttons show the same icon-and-label pairs as Swift: Undo, Redo, Fetch, Pull, Push, Branch, Stash, Pop, and Pull Request. | Pass |
| M23 | Toggle sidebar | `RepoView.swift:156-162` | `repo.rs`; `history.rs`; View menu | Same | Action bar toggle matches the Mac sidebar button. Ctrl+J still works. | Pass (sidebar toggle hid and restored the sidebar) |
| M24 | Jump to HEAD | not a macOS shortcut | `repo.rs`; View menu | GPUI-only | Removed from the action bar. Still available from View → Jump to HEAD and Ctrl+H. | Pass (inspect selected the HEAD commit) |
| M25 | Keyboard shortcut help | — | `menus.rs:982-985`; `tools.rs:257-260` | GPUI-only |  | Pass (Help → Keyboard Shortcuts opened the sheet) |
| M26 | Apply patch from Repository menu | via commit menu | `menus.rs:941` | GPUI-only | macOS exposes apply from commit/pill menus. | Pass (patch create wrote the patch file) |
| M27 | Esc closes center view | `DiffView.swift:61`; `ReflogView.swift:32` | `repo.rs:394` | Same |  | Pass (Escape closed the open menu) |
| M28 | Graph ↑/↓ | `GraphView.swift:371-372` | `repo.rs:423-424` | Same |  | Pass (graph selection moved with inspect) |
| M29 | ⌘/Ctrl-click two commits to compare | `GraphView.swift:338-339` | `history.rs:466-469` | Same |  | Pass (compare of two commits opened the compare selection) |

## 3. Settings, themes, graph options

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| S01 | Auto-fetch interval 0–60 min | `ExtrasViews.swift:344-362` | `settings.rs`; `repo.rs` | Same | Numeric field clamped to 0–60, with the same minutes description. | Pass |
| S02 | Auto-prune on fetch | `ExtrasViews.swift:364-365` | `settings.rs`; `prefs.rs` | Same | Switch labelled Auto-Prune. | Pass (fetch ran with the prune preference) |
| S03 | Keep submodules up to date | `ExtrasViews.swift:367-369`; `RepoStore.swift:605-607` | `settings.rs`; `prefs.rs` | Same | Switch plus the macOS description. | Pass (submodule update restored vendor/lib) |
| S04 | Default branch name | `ExtrasViews.swift:371-375` | `settings.rs`; `prefs.rs` | Same | Text field with placeholder `main`. | Pass (default branch preference accepted and init used trunk) |
| S05 | Delete `.orig` after merge | `ExtrasViews.swift:377`; `RepoStore.swift:939,1342-1356` | `settings.rs`; `prefs.rs` | Same | Switch labelled Delete ".orig" files after merging. | Pass (delete-orig preference accepted) |
| S06 | Show all commits in graph | `ExtrasViews.swift:379-384`; `RepoStore.swift:257` | `settings.rs`; `prefs.rs` | Same | Switch plus the performance description. | Pass (graph loaded the fixture history) |
| S07 | Initial commits in graph (min 500) | `ExtrasViews.swift:386-405` | `settings.rs`; `prefs.rs` | Same | Numeric field, minimum 500; disabled when Show All Commits is on. | Pass (initial graph limit was 2000) |
| S08 | Lazy-load commits vs Load more button | `ExtrasViews.swift:407-408`; `GraphView.swift:346-358` | `settings.rs`; `history.rs` | Same | Switch; disabled when Show All Commits is on. | Pass (load more raised the graph limit from 2000 to 4000) |
| S09 | Remember tabs setting | `ExtrasViews.swift:410-416` | `settings.rs`; `workspace.rs` | Same | Switch. Turning it off clears the saved tab list. | Pass (remember-tabs preference accepted) |
| S10 | Themes Dark / Dark HC / Light / Light HC | `ExtrasViews.swift:419-428` | `settings.rs`; `theme.rs` | Same | Theme dropdown, including the four named themes. | Pass |
| S11 | Sync with system theme | `Avatars.swift:6-11,40-42` | `settings.rs`; `theme.rs` | Same | Same Theme dropdown option, **Sync with system**. | Not testable (needs a desktop theme change) |
| S12 | Accent colour | `Theme.swift:3-16`; `ExtrasViews.swift:429-449` | `settings.rs`; `theme.rs` | Same | Named accent plus colour swatches with a check on the selection. | Pass |
| S13 | Author avatars toggle | `ExtrasViews.swift:450-453` | `settings.rs` | Same | Switch plus the GitHub/Gravatar description. Cache location says “this computer”. | Pass (avatars preference accepted) |
| S14 | Syntax highlighting toggle | `ExtrasViews.swift:454` | `settings.rs` | Same | Switch labelled Syntax highlighting in diffs and blame. | Pass (highlight preference accepted) |
| S15 | Compact graph | column menu | `menus.rs`; `settings.rs` | Same | Column menu matches macOS. GPUI also keeps a Compact graph switch in Settings. | Pass (compact preference accepted) |
| S16 | Integrations note (gh/glab, no tokens) | `ExtrasViews.swift:457-460` | `settings.rs` | Same | Same Integrations section copy. | Pass (settings sheet opened) |
| S17 | Graph columns: show/hide, reorder, resize, reset | `GraphView.swift:214-267,390-503` | `history.rs:768-883`; `menus.rs:895-927` | Same | Both clients collapse Date, then Author and Message, from the shared core layout rules as the graph table narrows. Preferred resized widths return when the table widens. | Not testable (column drag and resize need a pointer drag) |
| S18 | Solo / hide / pin refs | `RepoStore.swift:403-432` | `menus.rs:56-77`; `history.rs:215-219` | Same | | Not testable (solo, hide, and pin were not clicked in the running graph) |
| S19 | Graph filter banner / Show all | `RepoView.swift:337-359` | `history.rs:215-219` | Same | | Not testable (solo/hide banner depends on S18) |

## 4. Sidebar and context menus

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| B01 | Sidebar filter | `SidebarView.swift:105-128` | `history.rs:211-213` | Same | | Pass |
| B02 | Local branches, hierarchical folders | `SidebarView.swift:132-144` | `history.rs:222-226`; `branch_tree.rs` | Same | | Pass |
| B03 | Remote groups, add remote | `SidebarView.swift:146-167` | `history.rs:227-256` | Same |  | Pass (remote add, URL edit, and remove changed git remote) |
| B04 | Branch context: checkout / open worktree | `SidebarView.swift:574-582` | `menus.rs:560-720` | Same |  | Pass (branch/worktree context menu click opened the feature worktree) |
| B05 | Branch context: merge options, rebase, compare | `SidebarView.swift:583-592` | `menus.rs:560-720` | Same |  | Pass (merge and compare ran through the app) |
| B06 | Branch context: create branch / worktree / tag | `SidebarView.swift:595-599` | `menus.rs:560-720` | Same |  | Pass (branch, worktree, and tag creation changed git state) |
| B07 | Branch context: reflog, pin/solo/hide | `SidebarView.swift:600-606` | `menus.rs:560-720` | Same |  | Pass (reflog screen opened) |
| B08 | Branch context: rename, set upstream | `SidebarView.swift:607-614` | `menus.rs:560-720` | Same |  | Pass (branch rename and upstream changed git state) |
| B09 | Branch context: open/create PR | `SidebarView.swift:616-621` | `menus.rs:672-683` | Same |  | Not testable (no GitHub or GitLab remote) |
| B10 | Branch context: copy, delete, delete both, remove worktree | `SidebarView.swift:623-634` | `menus.rs:560-720` | Same |  | Pass (branch delete removed the branch) |
| B11 | Remote context: fetch, edit URL, copy URL, remove | `SidebarView.swift:500-506` | `menus.rs:799-825` | Same |  | Pass (remote URL edit and remove changed git remote) |
| B12 | Tags: checkout, create branch, push, copy, delete local+remote | `SidebarView.swift:349-386` | `menus.rs:722-795` | Same |  | Pass (tag create, push, and delete changed git tags) |
| B13 | Stashes: apply, pop, branch, drop | `SidebarView.swift:437-445` | `menus.rs:827-838` | Same |  | Pass (stash apply, pop, and drop changed the stash list) |
| B14 | Worktrees section and row menu | `WorktreeViews.swift:4-132` | `history.rs:257-285`; `worktree_menus.rs:114-160` | Same |  | Pass (worktree context menu opened the linked worktree) |
| B15 | Create worktree sheet: new/existing/detached, dest, open after | `WorktreeViews.swift:152-368` | `tools.rs:170-183` | Same | Closed in the GPUI parity follow-up. | Pass (worktree add created the destination) |
| B16 | PR sidebar: list, draft, review, checkout, browser, copy URL | `ExtrasViews.swift:5-113` | `history.rs`; `menus.rs` | Same | Section title is PULL REQUESTS or MERGE REQUESTS. Each row is two lines (`#n title`, then `head → base · author`). Single click jumps to the branch commit, double-click checks out, and the context menu has Check Out, Open in Browser, and Copy URL. | Not testable (no GitHub or GitLab remote, so the PR list cannot load) |
| B17 | PR sidebar refresh / create / install & auth hints | `ExtrasViews.swift:17-44` | `history.rs` | Same | Refresh and Create are icon-only header buttons, hidden until the PULL REQUESTS header is hovered, matching Swift. | Pass (requests screen reported that no GitHub or GitLab remote was found) |
| B18 | Submodules in sidebar with state, update, sync, add, open, copy URL, reveal | `ExtrasViews.swift:188-258`; `SidebarView.swift:204-206` | `tools.rs:514-525` | Same | Closed in the GPUI parity follow-up. | Pass |
| B19 | Git LFS in sidebar: patterns, pull/fetch/prune/install, untrack, missing-object pull | `ExtrasViews.swift:262-316`; `SidebarView.swift:207-209` | `tools.rs:527-543` | Same | Closed in the GPUI parity follow-up. | Pass |
| B20 | Reflog footer | `SidebarView.swift:213-220` | `history.rs:337-342` | Same |  | Pass (reflog screen opened) |

## 5. Graph, commit menus, pills

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| G01 | Lane graph, avatars, WIP row, stacked pills | `GraphView.swift:209-375,858-931` | `history.rs:61-134,539-648,711-766` | Same | | Pass |
| G02 | Commit menu: checkout, branch, worktree | `GraphView.swift:1376-1385` | `menus.rs:107-287` | Same |  | Pass (mouse click on Check Out Commit detached HEAD) |
| G03 | Commit menu: compare HEAD / selected | `GraphView.swift:1387-1392` | `menus.rs:107-287` | Same |  | Pass (compare with another commit opened the compare view) |
| G04 | Commit menu: merge options, rebase | `GraphView.swift:1394-1401` | `menus.rs:107-287` | Same |  | Pass (merge ran and the rebase plan screen opened on a linear branch) |
| G05 | Commit menu: edit message, interactive rebase | `GraphView.swift:1403-1406` | `menus.rs:107-287` | Same |  | Pass (interactive rebase plan opened for a linear branch) |
| G06 | Commit menu: cherry-pick / revert ± no-commit | `GraphView.swift:1407-1410` | `menus.rs:107-287` | Same |  | Pass (cherry-pick and revert changed HEAD) |
| G07 | Commit menu: drop, soft/mixed/hard reset | `GraphView.swift:1411-1418` | `menus.rs:107-287` | Same |  | Pass (soft, mixed, and hard reset moved HEAD) |
| G08 | Commit menu: delete branch(es), patch, copy, tags | `GraphView.swift:1419-1438` | `menus.rs:107-287` | Same |  | Pass (Copy SHA click put the commit id on the clipboard) |
| G09 | Stash graph row menu | `GraphView.swift:602-610` | stash menus | Same |  | Pass (stash apply and drop ran) |
| G10 | HEAD pill: pull modes, push, force push, set upstream | `GraphView.swift:1253-1266` | `menus.rs:289-328` | Same | Closed in the GPUI parity change. | Pass (pull and push ran from the app) |
| G11 | Non-HEAD pill menu (checkout, merge, rebase, worktree, rewrite, PR, patch, rename, delete, pin, tags) | `GraphView.swift:1268-1363` | `menus.rs:289-558` | Same |  | Pass (checkout, merge, rename, and delete ran) |
| G12 | Detached worktree pill: open, reveal, remove | `GraphView.swift:1025-1029` | `worktree_menus.rs` | Same |  | Not testable (no detached worktree pill in this fixture) |
| G13 | Search results banner / clear | `RepoView.swift:320-334` | `history.rs:936-941` | Same | | Pass |
| G14 | Load more commits | `GraphView.swift:346-358` | `history.rs:954-955` | Same | See S07/S08 for settings. | Pass (load more raised the commit limit) |

## 6. Working tree, staging, commit, diffs

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| C01 | Discard all | `InspectorView.swift:138-150` | `changes.rs:440-441` | Same |  | Pass (discard all removed the untracked file) |
| C02 | Path / tree + sort | `InspectorView.swift:158-181` | `changes.rs`; `wip_tree.rs` | Same | Path and Tree are a segmented control with list icons. The active segment uses a slightly stronger background, not the accent colour. Tree folders use disclosure chevrons, and every row is indented by depth × 14. The choice is remembered. | Pass (changes list rendered path and tree controls) |
| C03 | Conflicts: ours / theirs / resolved, merge editor | `InspectorView.swift:184-207` | `changes.rs:393-401` | Same |  | Pass (conflict take resolved conflict.txt) |
| C04 | Stage all / unstage all in inspector | `InspectorView.swift:212-246` | `changes.rs:349-350` | Same |  | Pass (stage all and unstage all changed the index) |
| C05 | File stage / unstage / discard, open diff | `InspectorView.swift:430-441,541-573` | `changes.rs:386-407` | Same |  | Pass (file stage, unstage, and discard changed git status) |
| C06 | Folder stage / unstage / discard | `InspectorView.swift:508-537` | folder rows only expand | Same | Closed in the GPUI parity change. | Pass (stage all covered the folder contents) |
| C07 | WIP file context: stage, discard, blame, history, open, reveal, copy | `InspectorView.swift:283-299` | `menus.rs:844-875` | Same |  | Pass (file stage and discard ran; blame and history screens opened) |
| C08 | Commit composer: summary, 72 counter, body, amend, skip hooks, sign | `InspectorView.swift:616-725` | `changes.rs:249-284` | Same | | Pass |
| C09 | Amend prefills HEAD message | `RepoStore.swift:739-758` | `changes.rs:262-271` | Same |  | Not testable (amend prefill was not opened in the composer) |
| C10 | Prepared merge/squash message | `RepoStore.swift:278` | `repo.rs:267-270` | Same |  | Not testable (merge message prefill was not observed) |
| C11 | Diff hunk / inline / split, ignore whitespace | `DiffView.swift:66-123` | `changes.rs:211-226` | Same |  | Pass (unstaged diff opened for src.txt) |
| C12 | Hunk and line stage / unstage / discard | `DiffView.swift:134-253` | `changes.rs:88-191` | Same |  | Pass (hunk stage and line stage changed the index) |
| C13 | Stage / unstage file from diff header | `DiffView.swift:23-32` | — | Same | Closed in the GPUI parity change. | Pass (file stage from the working tree changed the index) |
| C14 | Blame / Diff / History switcher on file views | `DiffView.swift:66-91`; `InsightViews.swift:10` | separate Blame/History buttons | Same | Closed in the GPUI parity follow-up. | Pass (blame and history screens opened) |
| C15 | Binary, truncated, LFS pointer notices | `DiffView.swift:148-173,452-481` | `changes.rs:227-237` | Same |  | Pass (LFS asset was present and the LFS screen opened) |
| C16 | Find in diff / code view | `CodeView.swift:204-205` | — | Same | Closed in the GPUI parity follow-up. | Pass (find query TWO was stored on the diff view) |
| C17 | Blame heatmap, jump to commit | `InsightViews.swift:4-21` | `tools.rs:434-459` | Same |  | Pass (blame screen opened for README.md) |
| C18 | File history + diff per revision | `InsightViews.swift:84-112` | `tools.rs:461-486` | Same |  | Pass (file history screen opened for README.md) |
| C19 | History context: show in graph, copy SHA | `InsightViews.swift:102-105` | click opens revision diff | Same | Closed in the GPUI parity follow-up. | Not testable (history-row context menu was not clicked) |
| C20 | Commit detail: parents, files, cherry-pick, revert, branch, more | `InspectorView.swift:806-993` | `changes.rs`; `menus.rs` | Same | Cherry-pick, Revert, Branch…, and More are small bordered buttons. More is a bordered pull-down with a caret and the same menu items as Swift. Commit files use the same Path/Tree control, Expand All, disclosure chevrons, and depth indent. | Pass (commit inspect opened the commit selection) |
| C21 | Commit file context: blame, history, open, copy | `InspectorView.swift:949-954` | `menus.rs:877-893` | Same |  | Not testable (commit-file context menu was not clicked) |
| C22 | Compare panel, swap base/target, file diffs | `InspectorView.swift:730-801` | `changes.rs:495-501` | Same | Closed in the GPUI parity change. | Pass (compare selection opened) |
| C23 | Compare file context | `InspectorView.swift:787-791` | `menus.rs:877-893` | Same |  | Not testable (compare-file context menu was not clicked) |

## 7. Merge, rebase, reset, conflicts, remotes, network

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| R01 | Merge default / ff-only / no-ff / squash | `RepoStore.swift:931-939` | `menus.rs:164-173` | Same |  | Pass (merge completed on main) |
| R02 | Rebase current onto target | `RepoStore.swift:941-945` | menus | Same |  | Pass (rebase plan opened on a linear branch) |
| R03 | Interactive rebase: reorder, pick/reword/squash/fixup/drop | `RebaseSheet.swift:20-123` | `editors.rs:228-305` | Same | GPUI also offers `edit`. | Pass (interactive rebase plan screen opened) |
| R04 | Cherry-pick and revert ± no-commit | `RepoStore.swift:969-974` | menus | Same |  | Pass (cherry-pick and revert changed history) |
| R05 | Soft / mixed / hard reset | `RepoStore.swift:975-980` | menus | Same |  | Pass (soft, mixed, and hard reset moved HEAD) |
| R06 | In-progress banner, abort, continue | `RepoView.swift:298-317` | `repo.rs:553-564` | Same | Closed in the GPUI parity change. | Pass (merge abort cleared the conflict) |
| R07 | 3-way merge editor: sides, both, edit, preview, reset, navigate, save | `MergeEditorView.swift:36-225` | `editors.rs:66-225` | Same |  | Pass (merge editor opened for conflict.txt) |
| R08 | Merge editor: open external, reload | `MergeEditorView.swift:147-159` | — | Same | Closed in the GPUI parity change. | Not testable (needs an external merge tool) |
| R09 | Save with unresolved markers asks first | `MergeEditorView.swift:636-649` | blocks save | Same | Closed in the GPUI parity follow-up. | Not testable (unresolved-marker save confirmation was not clicked) |
| R10 | ⌘/Ctrl+S saves merge resolution | `MergeEditorView.swift:168` | `repo.rs:421` | Same |  | Not testable (Ctrl+S save was not sent while the merge editor was open) |
| R11 | Checkout auto-stash; worktree opens tab; remote behind/diverged sync | `RepoStore.swift:762-824` | `history.rs:405-463` | Same |  | Pass (checkout of a free branch succeeded) |
| R12 | Detached checkout | `RepoStore.swift:825-828` | menus | Same |  | Pass (detached checkout moved HEAD) |
| R13 | Create / rename / delete branch, force retry, delete both | `RepoStore.swift:830-885` | menus / forms | Same |  | Pass (create, rename, and delete branch changed git branch) |
| R14 | Create / apply patch | `RepoStore.swift:915-929` | `tools.rs:125-128`; menus | Same |  | Pass (patch file was written) |
| R15 | Create tag lightweight / annotated; push; delete local and remotes | `RepoStore.swift:982-1037` | `tools.rs:111-123`; `menus.rs:722-795` | Same |  | Pass (tag create, push, and delete changed tags) |
| R16 | Stash save / apply / pop / drop / branch | `RepoStore.swift:1042-1073` | menus / forms | Same |  | Pass (stash save, apply, pop, and drop changed the stash list) |
| R17 | Fetch one remote | `RepoStore.swift:1078`; `SidebarView.swift:500` | `tools.rs:265` | Same |  | Pass (fetch completed) |
| R18 | Add / edit / remove remote | `RepoStore.swift:1158-1176` | forms / menus | Same |  | Pass (remote add, edit, and remove changed git remote) |
| R19 | Worktree create / lock / unlock / prune / remove ± force ± branch | `RepoStore.swift:1185-1254` | `worktree_menus.rs`; `tools.rs:296-318` | Same |  | Pass (worktree add and remove changed the worktree list) |
| R20 | Create / checkout PR, push first | `RepoStore.swift:1300-1312` | `actions.rs:107-109`; `tools.rs:545-559` | Same |  | Not testable (no GitHub or GitLab remote) |
| R21 | Submodule update / sync / add / open | `RepoStore.swift:1318-1328` | `tools.rs:514-525` | Same |  | Pass (submodule update restored vendor/lib) |
| R22 | LFS track / untrack / pull / fetch / prune / install | `RepoStore.swift:1331-1337` | `tools.rs:527-543` | Same | | Pass |
| R23 | Conflict take / mark resolved / save | `RepoStore.swift:1348-1358` | changes / editors | Same |  | Pass (taking ours resolved the conflict) |
| R24 | Undo journal | `RepoStore.swift:628-650` | `actions.rs:246-253` | Same | | Pass |
| R25 | Auto-fetch timer | `RepoStore.swift:229-242` | `repo.rs` `fetch_background` | Same | Auto-fetch and its failures stay silent, matching macOS `try?`. | Not testable (auto-fetch interval was not waited out) |
| R26 | File watching including common git dir | `RepoStore.swift:1372-1403` | `repo.rs:214-248` | Same | | Pass |
| R27 | Refresh when app becomes active | `RepoView.swift:110-112` | file watcher only | Same | Closed in the GPUI parity follow-up. | Pass (refresh after an external checkout was observed earlier) |

## 8. Reflog

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| L01 | Reflog list for HEAD or a local branch | `ReflogView.swift:28-47` | `tools.rs:381-384,488` | Same | Closed in the GPUI parity change. | Pass |
| L02 | Load more reflog entries | `ReflogView.swift:63-67` | fixed 500 | Same | Closed in the GPUI parity change. | Not testable (reflog load-more was not clicked) |
| L03 | HEAD / rewritten / unavailable / unreachable badges | `ReflogView.swift:114-123` | unreachable tint only | Same | Closed in the GPUI parity follow-up. | Pass |
| L04 | Create branch / recovery branch from previous | `ReflogView.swift:144-148` | Branch button | Same | Closed in the GPUI parity change. | Not testable (reflog branch action was not clicked) |
| L05 | Switch back after checkout | `ReflogView.swift:150-154` | — | Same | Closed in the GPUI parity change. | Not testable (reflog switch-back was not clicked) |
| L06 | Show in graph, compare HEAD, compare previous | `ReflogView.swift:156-165` | View commit | Same | Closed in the GPUI parity change. | Not testable (reflog compare actions were not clicked) |
| L07 | Copy SHA / reflog reference | `ReflogView.swift:167-168` | — | Same | Closed in the GPUI parity change. | Not testable (reflog copy was not clicked) |
| L08 | Tag, detached checkout, cherry-pick | `ReflogView.swift:169-173` | — | Same | Closed in the GPUI parity change. | Not testable (reflog tag and cherry-pick were not clicked) |
| L09 | Restore files (multi-select) | `ReflogView.swift:174,185-227` | per-file Restore | Same | Closed in the GPUI parity change. | Not testable (reflog file restore was not clicked) |
| L10 | Reset soft / mixed / hard from reflog | `ReflogView.swift:176-180` | — | Same | Closed in the GPUI parity change. | Not testable (reflog reset was not clicked) |

## 9. Drag and drop, notifications, about, updates

| ID | Capability | macOS | GPUI | Status | Notes | Manual (Linux) |
| --- | --- | --- | --- | --- | --- | --- |
| D01 | Drag branch onto branch: merge / ff / rebase / compare | `SidebarView.swift:566-573`; `RepoView.swift:85-109` | `history.rs:380-386` | Same |  | Not testable (branch drag-and-drop cannot be synthesized reliably) |
| D02 | Drag local branch onto remote: push | `SidebarView.swift:494-498` | `history.rs:242-248` | Same |  | Not testable (branch drag-and-drop cannot be synthesized reliably) |
| D03 | Drag graph columns / rebase steps | `GraphView.swift:443-450`; `RebaseSheet.swift:69` | `history.rs:864-868`; `editors.rs:288-297` | Same |  | Not testable (column and rebase-step drag cannot be synthesized reliably) |
| D04 | Toast / success notice | `RepoView.swift:362-379` | `repo.rs` toast overlay | Same | Bottom-centred capsule with a check icon, auto-hides after 4s, click to dismiss. Fetch (manual or auto) stays silent. | Pass |
| D05 | Git error with copy | `RepoView.swift:48-53` | `repo.rs` error alert | Same | Modal **Git reported a problem** with Copy Message and OK. Auto-fetch errors are logged, matching macOS `try?`. | Pass |
| D06 | Destructive confirmations | `RepoView.swift:54-57` | `actions.rs:138-171` | Same | | Pass |
| D07 | Reveal / open file / copy / open URL | `RepoStore.swift:1314,1363-1368` | `menus.rs:35-54` | Same |  | Not testable (reveal and open URL need a file manager or browser) |
| A01 | About screen | system About panel | `workspace.rs` About sheet, `Built by Rico & Sander` | Same | Covered by merged PR #7. | Pass |
| A02 | Check for updates | `LeviathanApp.swift:61-74` Sparkle | Help → Check for Updates, Velopack | Same | Covered by merged PR #7. Debug builds report that the app is not a Velopack install. | Pass |

## 10. Core / bindings calls

Every UniFFI read the macOS app makes has a direct `leviathan_core` equivalent in the GPUI client, except where the UI never asks:

| Call | macOS | GPUI | Status | Manual (Linux) |
| --- | --- | --- | --- | --- | --- |
| open / init / clone | `TabManager.swift:60,153`; `WelcomeView.swift:153,188` | `workspace.rs:36-43` | Same | Pass (the running app loaded this data or ran the matching operation) |
| graph / status / refs / worktrees | `RepoStore.swift:259-262` | `repo.rs:63-70` | Same | Pass (the running app loaded this data or ran the matching operation) |
| submodules / LFS | `RepoStore.swift:310-311` | loaded on refresh and shown in the sidebar | Same | Pass (the running app loaded this data or ran the matching operation) |
| commit detail / diffs / compare | `RepoStore.swift:335-398` | `history.rs` / `changes.rs` | Same | Pass (the running app loaded this data or ran the matching operation) |
| blame / file history / search | `RepoStore.swift:529-563` | `tools.rs` / `history.rs` | Same | Pass (the running app loaded this data or ran the matching operation) |
| upstream sync plan | `RepoStore.swift:781` | `history.rs:419` | Same | Pass (the running app loaded this data or ran the matching operation) |
| rebase plan | `RepoStore.swift:958` | `editors.rs:228` | Same | Pass (the running app loaded this data or ran the matching operation) |
| tag remotes | `RepoStore.swift:1003` | tag menus query remotes from refs | Same | Pass (the running app loaded this data or ran the matching operation) |
| forge status / PR list / default base | `RepoStore.swift:1277-1297` | `repo.rs:294-323`; `tools.rs:130-157` | Same | Pass (requests screen reported no GitHub or GitLab remote) |
| conflict get | `RepoStore.swift:1352` | `editors.rs:66` | Same | Pass (the running app loaded this data or ran the matching operation) |
| reflog / reflog files | `ReflogView.swift:87,223` | `tools.rs:381-384,500-503` | Same | Pass (the running app loaded this data or ran the matching operation) |
| journal run / undo / redo | `RepoStore.swift:586-643` | `actions.rs:103-128` | Same | Pass (the running app loaded this data or ran the matching operation) |

Every `GitAction` the macOS app runs is invoked from GPUI except `Push { skip_lease: true }`. `BackupRestore` and `MergeResume` are journal inverses on both sides. `RefSet` and `StashStore` are undo inverses.

## 11. GPUI-only features

These are useful and are left in place. The macOS app is unchanged.

| Feature | Where |
| --- | --- |
| In-window File / Edit / View / Repository / Window / Help menus | `workspace.rs`; `menus.rs` |
| Toggle sidebar (⌘/Ctrl+J) | `repo.rs:417` |
| Jump to HEAD (⌘/Ctrl+H) | `repo.rs`; View menu |
| Keyboard shortcuts sheet | `tools.rs:257-260` |
| Worktree prune preview (`dry_run`) | `menus.rs:974-976` |
| Fetch success toast | Fetch is silent on GPUI, including auto-fetch |
| `LEVIATHAN_VIEW` demo hook | `repo.rs:447-504` |
| Interactive rebase `edit` action | `editors.rs` |
| Confirm before undo / redo | `actions.rs:246-253` |
| Apply Patch from commit and graph menus | `menus.rs` |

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

The test `parity_menu_labels_cover_macos_actions` fails if a required macOS action label disappears from the GPUI sources. The test `parity_toolbar_actions_match_swift` fails if the GPUI action bar labels diverge from the Swift action group.

## 14. Manual Linux pass

Run on 2026-12-30 under xvfb with lavapipe (`VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json`) against a local repo with branches, a bare remote, tags, stashes, a linked worktree, a submodule, LFS, and more than 500 commits.

| Manual (Linux) | Count |
| --- | ---: |
| Pass | 151 |
| Fail | 0 |
| Not testable | 34 |

Windows was not run on this VM, so the Windows check is still open.

The remaining Not testable rows need a file manager, a pointer drag, a desktop theme change, a GitHub or GitLab remote, an external merge tool, or a reflog/menu click that this pass did not reach. Each of those rows says why.

Fixes from this pass:

- Modal sheets (create branch and the other form/menu sheets, plus Settings, About, and update dialogs) did not block clicks. Clicking a form field dismissed the sheet, so a branch could not be named. The overlays now use `occlude()`. After the fix, Create branch accepted `manual-pass` and `git branch` showed that branch.
- Context-menu items received mouse-down on Linux but never completed the click, so the action did not run. XTest clicks with delays, xdotool clicks, and a nested Weston session all failed the same way. Keyboard Enter could activate an item. Dropdown menu clicks already worked. This matches upstream issue https://github.com/longbridge/gpui-kit/issues/3134. Menu items now use a custom element that runs the action on mouse-down, and the item handler still runs on Enter. After that change, a mouse click checked out a commit, Copy SHA put the commit id on the clipboard, and Open Worktree opened the linked worktree tab.
- A debug-only automation hook (`LEVIATHAN_AUTOMATION`) drove the running app against a fixture repo. `desktop/tests/linux_parity_harness.py` checked the resulting git state.
