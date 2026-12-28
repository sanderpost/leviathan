<p align="center"><img src="assets/icon-1024.png" width="160" alt="Leviathan icon"></p>

# Leviathan

A fast Git client with a visual commit graph and built-in code insight.
**SwiftUI** on macOS, **GPUI** on Windows and Linux, shared **Rust** engine (libgit2 via `git2`, plus the system `git` CLI).

```
core/       Rust crate `leviathan-core` with typed Git operations
bindings/   UniFFI crate that exposes the core to Swift
app/        Swift package: SwiftUI app linking the generated bindings
desktop/    GPUI app for Windows and Linux (also builds on macOS for development)
scripts/build.sh   builds the macOS app and assembles build/Leviathan.app
```

## Build & run

Requires Xcode 15+ (macOS 14+) and Rust (`rustup`).

```sh
make dev        # build Rust + Swift in debug mode and open build/Leviathan Dev.app
make run        # build core + app, assemble build/Leviathan.app, open it
make test       # Rust unit + end-to-end workflow tests and Swift binding smoke test
make desktop-dev  # GPUI client, including on macOS for development
open build/Leviathan.app --args /path/to/repo   # open a repo directly
```

The dev app uses ad-hoc signing, separate preferences, and no Sparkle updates. Quit it before rerunning `make dev` so macOS launches the new build.

## Updates and releases

Install the first Sparkle-enabled build in `/Applications` once. Leviathan checks for updates automatically, or use **Leviathan → Check for Updates…**. Older builds without Sparkle cannot update themselves.

To release a committed version, push a new tag to `sanderpost/leviathan`:

```sh
git tag v0.2.0
git push origin v0.2.0
```

GitHub Actions tests the core, builds for Apple Silicon and Intel, and publishes the Developer ID-signed ZIP as a prerelease. After Apple accepts the submission, it uploads the stapled ZIP and DMG, checksums, and signed `appcast.xml`. Only stable tags become `latest`; tags like `v0.2.0-beta.1` stay out of the update feed. If notarization fails, the previous stable feed stays available.

### One-time signing setup

Set these [Actions secrets](https://github.com/sanderpost/leviathan/settings/secrets/actions) from the same Apple signing material as Sharaza:

- `APPLE_CERTIFICATE_P12_BASE64` and `APPLE_CERTIFICATE_PASSWORD`: base64-encoded Developer ID Application `.p12` for team `T7276ASJRN` and its password.
- `APPLE_API_KEY_ID`, `APPLE_API_ISSUER_ID` and `APPLE_API_KEY_P8_BASE64`: App Store Connect key ID, issuer ID and base64-encoded `.p8` for notarization.

`SPARKLE_ED_PRIVATE_KEY` is **specific to Leviathan**. On the Mac with the original `dev.leviathan.app` Sparkle key in Keychain, run this after `make app`. Keep a secure backup of this key; replacing it breaks updates for existing installations.

```sh
(
  set -e
  dir="$(mktemp -d)"
  trap 'rm -f "$dir/key"; rmdir "$dir"' EXIT
  keys=app/.build/artifacts/sparkle/Sparkle/bin/generate_keys
  test "$("$keys" --account dev.leviathan.app -p)" = "$(plutil -extract SUPublicEDKey raw build/Leviathan.app/Contents/Info.plist)"
  "$keys" --account dev.leviathan.app -x "$dir/key"
  gh secret set SPARKLE_ED_PRIVATE_KEY -R sanderpost/leviathan < "$dir/key"
)
```

## Features

| Area | What's there |
| --- | --- |
| Repos | Open, clone, init, recent list, auto-refresh via FSEvents (worktree-aware: watches common `.git` dir too) |
| Worktrees | List main & linked worktrees, create (new branch, existing branch, or detached HEAD), open in tab, lock with reason / unlock, prune stale worktrees, remove (with double-force fallback for locked/dirty worktrees & optional delete branch), branch-checked-out-in-worktree badges on sidebar & graph pills |
| Commit graph | Lane layout computed in Rust, colored lanes, merge nodes, author initials, branch/tag/remote/worktree pills, `// WIP` row, Solo / Hide branch filtering, ⌘-click two commits to compare, keyboard ↑/↓, load more |
| Staging | Unstaged / staged lists, stage/unstage/discard file, **hunk & line-level stage / unstage / discard** (click/shift-click gutter lines), stage all, unstage all |
| Commit | Summary + description, 72-char counter, amend (prefills message), skip hooks (`--no-verify`), GPG/SSH signing status & override (`-S` / `--no-gpg-sign`), Commit (`⌘↩`) and Commit & Push (`⇧⌘↩`) |
| Diffs | Unified and split views, ignore-whitespace toggle, line numbers, binary/large-file handling, rename detection |
| Branches | Create (at HEAD/any commit), checkout (double-click; remote branches auto-track; branches checked out in another worktree open that worktree), rename, delete (local / remote, force fallback), set upstream, ahead/behind counts, drag-and-drop onto branches (merge/ff/rebase) or remotes (push) |
| Merge / rebase | Merge into current (default, `--ff-only`, `--no-ff`, `--squash`), rebase current onto, cherry-pick & revert (with `--no-commit` option), reset soft/mixed/hard |
| Conflicts | Banner for in-progress merge/rebase/cherry-pick/revert with Continue/Abort; per-file Ours/Theirs/Mark resolved |
| Remotes | Fetch all (prune) or fetch single remote, pull (merge / ff-only / rebase), push (auto `-u` for new branches, force-with-lease), add / edit URL / remove remotes |
| Stash & tags | Stash (with message / untracked), apply, pop, drop, create branch from stash; create lightweight/annotated tags, push, delete |
| Code insight | **Blame** with per-hunk author/date/summary and an age heatmap, **file history** (follows renames) with diff per revision, **compare two revisions** (commits or branches), commit **search** by message/author/SHA |
| Interactive rebase | Right-click a commit → *Interactive Rebase from Here…*: drag to reorder, pick / reword / squash / fixup / drop, edit messages, validation before start (autostash) |
| Undo / redo | ⌥⌘Z / ⇧⌥⌘Z and toolbar buttons for commit, amend, merge commits, merge, rebase, pull, cherry-pick, revert, checkout, branch/tag delete, stash drop and discards (discarded files are backed up for 7 days in `~/Library/Application Support/Leviathan/backups`) |
| Pull requests | GitHub via `gh`, GitLab via `glab` (detected from the remote, uses their existing login): list with draft/review state, PR badges on branches, check out, open in browser, create (pushes first) |
| 3-way merge editor | Opens for conflicted files: per-conflict Ours / Theirs / Both / Base, editable result, Save or Save & Mark Resolved (⌘S) |
| Submodules & LFS | Submodule list with state, init/update/sync/add, open in a new tab; LFS patterns, track/untrack, pull/fetch/prune, pointer-file banners in diffs, install hint when git-lfs is missing |
| Tabs | Native macOS window tabs (⌘T), `open -a Leviathan <folder>` opens a tab, a repo is only ever open once, tabs restore on relaunch |
| Avatars & highlighting | GitHub/Gravatar avatars in graph and inspector; syntect syntax highlighting in diffs and blame (plus fallbacks for Swift, Kotlin, TS, Dart, Zig, TOML). Both toggleable in Settings (⌘,) |

## Architecture notes

- Reads (graph, status, diffs, blame, search) and index edits (staging, hunks) use libgit2: fast and no subprocesses.
- Network and history-rewriting commands shell out to `git`, so SSH agents, credential helpers (osxkeychain), hooks, LFS and signing behave exactly like in the terminal. `LEVIATHAN_GIT` overrides the git binary.
- Swift talks to the core through generated UniFFI bindings. The GPUI client calls the same typed Rust operations directly.
- Each repository tab keeps its own undo/redo journal in the core.
- Developer aid: `LEVIATHAN_SNAPSHOT=/tmp/shot.png` renders the window to a PNG after launch.
- Experimental Windows and Linux packages are described in [packaging/README.md](packaging/README.md).

## License

MIT, see [LICENSE](LICENSE).
