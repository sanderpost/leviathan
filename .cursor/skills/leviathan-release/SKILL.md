---
name: leviathan-release
description: Builds and verifies Leviathan locally on macOS or publishes a versioned GitHub release with Developer ID signing, Apple notarization and Sparkle updates. Use for local builds, development runs, release preflights and explicit release requests.
disable-model-invocation: true
---

# Leviathan builds and releases

Work from the repository root. Check `Makefile`, `scripts/build.sh` and `.github/workflows/release.yml` for changes before running commands. Default to a local build. A release build or dry run is not permission to publish.

## Local build

Use macOS 14+, Xcode and Rust. Choose one command:

- `make app` builds `build/Leviathan.app` without launching it. Use `make run` instead if asked to open it.
- `./scripts/build.sh debug` builds `build/Leviathan Dev.app`. Use `make dev` to build and launch it. Ask the user to quit an already running Dev instance before relaunching. Dev uses separate preferences, ad-hoc signing and no update checks.
- `UNIVERSAL=1 ./scripts/build.sh release` builds for Apple Silicon and Intel when requested. Both `aarch64-apple-darwin` and `x86_64-apple-darwin` Rust targets are required.

Verify the resulting bundle with `codesign --verify --deep --strict "$app"` and inspect `codesign -dv --verbose=4 "$app"` and `plutil -p "$app/Contents/Info.plist"`, setting `app` to the chosen path. Report path, version, build number and signing identity. A local ad-hoc build is not a signed distribution. Never install over `/Applications` unless asked.

## Release preflight

1. Confirm the requested tag (`vX.Y.Z` or `vX.Y.Z-beta.N`) and target commit. If the version is missing, inspect existing releases with `gh release list -R sanderpost/leviathan`, suggest the next version and ask before tagging. Never promote an older stable version over a newer one.
2. Check `git status --short --branch`, `git rev-parse HEAD`, `git remote get-url --push --all origin` and `git ls-remote origin refs/heads/main "refs/tags/$tag"`. Require a clean checkout of the intended commit, normally the remote `main` tip, and a single push destination `sanderpost/leviathan`. Stop on unexpected differences. Never silently commit, stash, switch branches or push unrelated work.
3. Check local and remote tags and GitHub releases for collisions. Never move or overwrite an existing tag. For a requested retry, inspect the failed run and confirm the tag still points at the intended commit before rerunning it. Rebuilding can replace public assets.
4. Check `gh secret list -R sanderpost/leviathan --json name` against the six secret names in the release workflow. If any are missing, stop and refer to `README.md` → One-time signing setup. Never print, export or regenerate signing keys as part of releasing.
5. Run `make test` and the local release build with `VERSION="${tag#v}" make app`. Verify `dev.leviathan.app`, `SUFeedURL` and `SUPublicEDKey`. Local signing may differ from CI, which requires Developer ID team `T7276ASJRN`. Stop on failure or new working-tree changes. For a dry run, report the intended tag and SHA and stop here.

## Publish and verify

Only for an explicit publish request, set `tag` and `sha` to the validated version and tested commit. Push just that tag:

```sh
git tag "$tag" "$sha" && git push origin "refs/tags/$tag:refs/tags/$tag"
```

If the push fails, check the remote ref before retrying. Do not force-push or dispatch a second run. GitHub Actions builds the universal app from the tag; never upload the local build.

Find the matching `release.yml` run with `gh run list -R sanderpost/leviathan --workflow release.yml --event push --commit "$sha" --json databaseId,headBranch,url,status,conclusion`. Match the tag as well as the SHA. Watch it with `gh run watch "$id" -R sanderpost/leviathan --exit-status`. A signed ZIP can appear before notarization finishes. If the run fails, report the failed step and run link, not a successful release.

After success, use `gh release view "$tag" -R sanderpost/leviathan --json url,isPrerelease,assets` to verify the versioned ZIP and DMG, `SHA256SUMS.txt` and `appcast.xml`. For stable releases check that `https://github.com/sanderpost/leviathan/releases/latest/download/appcast.xml` references the tagged ZIP, expected version and Sparkle signature. For prereleases verify the tag-specific feed and that `latest` did not change. Report the release and workflow links and any unverified checks.

## Examples

- `/leviathan-release` — build locally without launching or publishing.
- `/leviathan-release dry run v1.2.3` — run preflight without creating a tag.
- `/leviathan-release publish v1.2.3-beta.1` — publish a prerelease without promoting it to stable.
