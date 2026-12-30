---
name: leviathan-release
description: Builds and verifies Leviathan locally on macOS, or publishes a versioned GitHub release by signing, notarizing, stapling, creating Sparkle ZIP/DMG/appcast assets, and promoting the update feed. Use for local builds, development runs, release preflights, notarization, Sparkle autoupdates, and explicit GitHub publish requests.
disable-model-invocation: true
---

# Leviathan builds and releases

Work from the repository root. Check `Makefile`, `scripts/build.sh` and `.github/workflows/release.yml` before running commands. Default to a local build. A release build or dry run is not permission to publish.

Published macOS builds are produced locally: Developer ID sign, notarize, staple, then upload the Sparkle assets to GitHub. Do not wait for GitHub Actions to build the app. If a `release.yml` run is queued or in progress for the same tag, stop and ask before publishing, so two publishers cannot race.

Never print, export, copy into the repo, or regenerate signing keys. Never install over `/Applications` unless asked.

## Local build

Linux and Windows desktop packages are not published by this skill. Local builds, when the tools below work, land in `build/desktop/`.

- Linux on Apple Silicon: install Docker, then run `scripts/build-desktop-linux.sh amd64`. The script builds inside `ubuntu:22.04` and writes the AppImage, tarball, deb, and Velopack files to `build/desktop/`. Use `arm64` only when Docker can run `linux/arm64` containers. The release packages CI publishes are amd64.
- Windows: `scripts/build-desktop-windows.sh` needs Rust, `clang`, `lld`, `cargo-xwin`, and `vpk`. It cross-compiles `x86_64-pc-windows-msvc` and packs with `vpk [win]`. A release GPUI build compiles shaders with `fxc.exe`, and GPUI 0.2.2 runs that step only on a Windows host. Until that changes, use the Windows CI job for a release `.exe`. Inno Setup and Authenticode signing also stay on Windows.
- `vpk [win] pack` and `vpk [linux] pack` can package an already built app from macOS. They do not replace the macOS Sparkle build.

Use macOS 14+, Xcode and Rust. Choose one command:

- `make app` builds `build/Leviathan.app` without launching it. Use `make run` instead if asked to open it.
- `./scripts/build.sh debug` builds `build/Leviathan Dev.app`. Use `make dev` to build and launch it. Ask the user to quit an already running Dev instance before relaunching. Dev uses separate preferences, ad-hoc signing and no update checks.
- `UNIVERSAL=1 ./scripts/build.sh release` builds for Apple Silicon and Intel when requested. Both `aarch64-apple-darwin` and `x86_64-apple-darwin` Rust targets are required.

Verify the resulting bundle with `codesign --verify --deep --strict "$app"` and inspect `codesign -dv --verbose=4 "$app"` and `plutil -p "$app/Contents/Info.plist"`, setting `app` to the chosen path. Report path, version, build number and signing identity. A local ad-hoc build is not a signed distribution.

## Release preflight

1. Confirm the requested tag (`vX.Y.Z` or `vX.Y.Z-beta.N`) and target commit. If the version is missing, inspect existing releases with `gh release list -R sanderpost/leviathan`, suggest the next version and ask before tagging. Never promote an older stable version over a newer one.
2. Check `git status --short --branch`, `git rev-parse HEAD`, `git remote get-url --push --all origin` and `git ls-remote origin refs/heads/main "refs/tags/$tag"`. Require a single push destination `sanderpost/leviathan`. The published commit is normally the remote `main` tip. Stop on unexpected differences. Never silently commit, stash, switch branches or push unrelated work.
3. Check local and remote tags and GitHub releases for collisions. Never move or overwrite an existing tag. If the tag already exists and still points at the intended commit, and no complete GitHub release exists, that is a retry: reuse the tag. Rebuilding can replace public assets, so confirm a retry before uploading.
4. Confirm the local credentials needed to publish:
   - `security find-identity -v -p codesigning` contains `Developer ID Application: Sander Post (T7276ASJRN)`.
   - `$HOME/apple-signing/AuthKey_<KEYID>.p8` exists. Use `<KEYID>` from the filename. Read the issuer from `APPLE_API_ISSUER_ID` if set; otherwise ask. Do not search the home directory for issuer IDs.
   - After a release build, `app/.build/artifacts/sparkle/Sparkle/bin/generate_keys --account dev.leviathan.app -p` matches `SUPublicEDKey` in the app. The Sparkle private key stays in the login Keychain under account `dev.leviathan.app`.
5. Read the current feed with `curl -fsSL https://github.com/sanderpost/leviathan/releases/latest/download/appcast.xml`. Set `BUILD_NUMBER` to one higher than `sparkle:version`. Local `scripts/build.sh` defaults to `1`, which Sparkle will ignore. Keep the sequence monotonic.
6. Run `make test`. For a dry run, report the intended tag, SHA, next `BUILD_NUMBER` and credential checks, then stop.

## Local signed release build

Create the local tag on the intended commit if it does not exist yet. Build from that tagged commit, not from a dirty working tree. Prefer a temporary export:

```sh
git rev-parse "$tag^{commit}" >/dev/null 2>&1 || git tag "$tag" "$sha"
workdir="$(mktemp -d /tmp/leviathan-release.XXXXXX)"
git archive "$tag" | tar -x -C "$workdir"
cd "$workdir"
```

Then:

```sh
VERSION="${tag#v}" BUILD_NUMBER="$BUILD_NUMBER" UNIVERSAL=1 ./scripts/build.sh release
```

Verify all of the following before notarizing:

- `lipo build/Leviathan.app/Contents/MacOS/Leviathan -verify_arch arm64 x86_64`
- `codesign --verify --deep --strict build/Leviathan.app`
- `codesign -dv --verbose=4` shows the Developer ID identity, team `T7276ASJRN`, hardened runtime and a timestamp
- `CFBundleIdentifier` is `dev.leviathan.app`
- `CFBundleShortVersionString` is `${tag#v}`
- `CFBundleVersion` is `$BUILD_NUMBER`
- `SUFeedURL` is `https://github.com/sanderpost/leviathan/releases/latest/download/appcast.xml`
- `SUPublicEDKey` matches the Keychain public key

Stop if signing fell back to ad hoc.

## Notarize and staple

Create and sign the disk image, then submit that DMG. Notarizing the DMG covers the app inside it.

```sh
stage="$(mktemp -d ./stage.XXXXXXXX)"
ditto build/Leviathan.app "$stage/Leviathan.app"
ln -s /Applications "$stage/Applications"
hdiutil create -volname "Leviathan ${tag#v}" -srcfolder "$stage" -ov -format UDZO "build/Leviathan-${tag#v}.dmg"
codesign --timestamp --sign "Developer ID Application: Sander Post (T7276ASJRN)" "build/Leviathan-${tag#v}.dmg"
xcrun notarytool submit "build/Leviathan-${tag#v}.dmg" \
  --key "$HOME/apple-signing/AuthKey_<KEYID>.p8" \
  --key-id "<KEYID>" \
  --issuer "$APPLE_API_ISSUER_ID" \
  --wait --timeout 2h --output-format json | tee notary.json
```

Require `status` `Accepted`. If Apple rejects the submission, fetch the log with the same `--key`, `--key-id` and `--issuer` flags and stop. Do not upload an unnotarized build as latest.

After acceptance, staple both artifacts and rebuild the ZIP from the stapled app:

```sh
for item in build/Leviathan.app "build/Leviathan-${tag#v}.dmg"; do
  xcrun stapler staple "$item"
  xcrun stapler validate "$item"
  codesign --verify --deep --strict "$item"
done
mkdir -p dist feed
ditto -c -k --sequesterRsrc --keepParent build/Leviathan.app "dist/Leviathan-${tag#v}.zip"
ditto -x -k "dist/Leviathan-${tag#v}.zip" notarized-check
xcrun stapler validate notarized-check/Leviathan.app
spctl -a -vv -t execute notarized-check/Leviathan.app
cp "build/Leviathan-${tag#v}.dmg" dist/
(cd dist && shasum -a 256 "Leviathan-${tag#v}.zip" "Leviathan-${tag#v}.dmg" > SHA256SUMS.txt)
```

`spctl` must report `accepted` and `source=Notarized Developer ID`. The Sparkle ZIP has to be created after stapling, or installed copies will fail Gatekeeper.

## Sparkle assets and signatures

Put only the stapled ZIP in `feed/`. `generate_appcast` must not see the DMG.

```sh
cp "dist/Leviathan-${tag#v}.zip" feed/
app/.build/artifacts/sparkle/Sparkle/bin/generate_appcast \
  --account dev.leviathan.app \
  --download-url-prefix "https://github.com/sanderpost/leviathan/releases/download/$tag/" \
  feed
```

If macOS asks for Keychain access for `generate_appcast` or `sign_update`, wait for the user to allow it. Then verify:

- `feed/appcast.xml` contains `sparkle:edSignature=`
- enclosure URL is `https://github.com/sanderpost/leviathan/releases/download/$tag/Leviathan-${tag#v}.zip`
- `sparkle:version` is `$BUILD_NUMBER`
- `sparkle:shortVersionString` is `${tag#v}`
- `sparkle:bundleIdentifier` is `dev.leviathan.app`
- the file ends with a `sparkle-signatures` block (`SURequireSignedFeed` is true)

```sh
sign=app/.build/artifacts/sparkle/Sparkle/bin/sign_update
"$sign" --account dev.leviathan.app --verify feed/appcast.xml
sig="$(xmllint --xpath 'string(//enclosure/@*[local-name()="edSignature"])' feed/appcast.xml)"
"$sign" --account dev.leviathan.app --verify "feed/Leviathan-${tag#v}.zip" "$sig"
cp feed/appcast.xml dist/appcast.xml
```

Do not edit `appcast.xml` after signing.

## Publish to GitHub

Only for an explicit publish request. Pushing the `v*` tag also starts `.github/workflows/desktop-packages.yml`. That workflow waits until this release exists, then uploads only the Linux and Windows package names. It does not create the release, change prerelease or latest, or replace `appcast.xml`, the zip, the dmg, or `SHA256SUMS.txt`. After the macOS assets are up, verify with `gh release view "$tag" -R sanderpost/leviathan --json isPrerelease,assets` that the Sparkle files are still present and that a `-beta` tag is still a prerelease. Linux and Windows files may appear after CI finishes.

If the tag is not on the remote yet:

```sh
git tag "$tag" "$sha" && git push origin "refs/tags/$tag:refs/tags/$tag"
```

If the push fails, check the remote ref before retrying. Do not force-push.

Create the GitHub release as a prerelease first, with the four Sparkle/install assets. Keep `/releases/latest` on the previous stable build until those assets are uploaded:

```sh
gh release create "$tag" \
  "dist/Leviathan-${tag#v}.zip" \
  "dist/Leviathan-${tag#v}.dmg" \
  dist/SHA256SUMS.txt \
  dist/appcast.xml \
  -R sanderpost/leviathan \
  --verify-tag --prerelease \
  --title "Leviathan ${tag#v}" \
  --generate-notes
```

If the release already exists from a failed retry, upload with `--clobber` only after confirming the tag still points at the intended commit.

For a stable tag, promote only after the uploaded assets verify:

```sh
gh release edit "$tag" -R sanderpost/leviathan --prerelease=false --latest
```

Leave tags with a hyphen (`vX.Y.Z-beta.N`) as prereleases. They must not become `latest`, or Sparkle will replace the stable feed.

## Verify autoupdates

After upload, and again after promoting a stable release:

1. `gh release view "$tag" -R sanderpost/leviathan --json url,isPrerelease,assets` shows `Leviathan-${tag#v}.zip`, `Leviathan-${tag#v}.dmg`, `SHA256SUMS.txt` and `appcast.xml`.
2. Download the tagged ZIP and `cmp` it with `dist/Leviathan-${tag#v}.zip`.
3. Verify the downloaded ZIP against the enclosure signature with `sign_update --verify`.
4. Verify the downloaded `appcast.xml` with `sign_update --verify`.
5. For a stable release, `gh api repos/sanderpost/leviathan/releases/latest --jq .tag_name` is `$tag`, and `https://github.com/sanderpost/leviathan/releases/latest/download/appcast.xml` matches the signed feed.
6. For a prerelease, the tag-specific feed is valid and `latest` is unchanged.

Report the release URL, version, build number, notarization status and whether the live update feed points at this ZIP. Existing Sparkle installs pick up a stable release from **Leviathan → Check for Updates…**.

## Examples

- `/leviathan-release` — build locally without launching or publishing.
- `/leviathan-release dry run v1.2.3` — run preflight without creating a tag or GitHub release.
- `/leviathan-release publish v1.2.3` — build, notarize, sign Sparkle assets and publish a stable GitHub release.
- `/leviathan-release publish v1.2.3-beta.1` — publish a prerelease without promoting it to stable.
