# Experimental desktop distribution

Windows x64 and Ubuntu 24.04 amd64 only. Use the **desktop-v** prereleases on
[Releases](https://github.com/sanderpost/leviathan/releases), not `latest`.
Updates are manual: quit Leviathan, verify the newer package, then install it
over the existing version. No background updater or APT repository is installed.

## Install or upgrade

Download your installer, `SHA256SUMS.txt` and `SHA256SUMS.txt.asc` from the
same release. Obtain the maintainer's desktop OpenPGP public key separately,
confirm its fingerprint through a trusted channel and import it into GnuPG.
Require a good signature from that key and a matching hash before installation.

**Linux** (X11 or Wayland, working Vulkan driver):

```sh
file=leviathan-desktop_0.2.0_amd64.deb
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt &&
grep -Fxq "$(sha256sum "$file")" SHA256SUMS.txt &&
sudo apt install "./$file"
```

Run `leviathan-desktop` or open Leviathan (Experimental) in the application menu.

**Windows** (Git for Windows on `PATH`, PowerShell, GnuPG):

```powershell
gpg --verify SHA256SUMS.txt.asc SHA256SUMS.txt
if ($LASTEXITCODE) { throw 'Bad manifest signature' }
$file = 'leviathan-desktop-0.2.0-x64-setup.exe'
if ((Get-Content SHA256SUMS.txt) -notcontains "$((Get-FileHash $file).Hash)  $file") { throw 'Hash mismatch' }
Get-AuthenticodeSignature $file | Format-List Status,SignerCertificate
```

Require `Valid` and the expected publisher, then run the installer as your
normal user. Launch from Start. The fixed Inno Setup `AppId` reuses the
per-user installation and uninstall entry.

## Release maintainers

Protect `desktop-v*` tags against unauthorized creation, movement and deletion.
Restrict the `desktop-experimental` Actions environment to those tags and require
review. Configure these environment secrets, never files in the repository:

- `WINDOWS_PFX_BASE64`, `WINDOWS_PFX_PASSWORD`: base64 of a password-protected
  Authenticode PFX with a trusted code-signing key. This requires an exportable
  key; hardware-only credentials need a different signing provider. Inno Setup 6
  and Windows SDK SignTool timestamp the app, uninstaller and setup program.
- `DESKTOP_GPG_KEY_BASE64`, `DESKTOP_GPG_PASSPHRASE`: base64 of one dedicated
  passphrase-protected OpenPGP secret signing key export and its passphrase.
  Distribute the public key and fingerprint independently before first use.
  The detached signature covers SHA-256 hashes of both installers.

After native CI passes, create a new increasing `desktop-vX.Y.Z` tag on the
tested commit. Dispatch `gh workflow run desktop-release.yml --ref desktop-v0.2.0`
with the actual existing tag. Only the final job has `contents: write`, using
GitHub's built-in token. It creates one prerelease after both packages succeed;
it never replaces an existing release or touches the macOS `v*` tags, Sparkle
feed or `latest`. Pushing a desktop tag alone publishes nothing.

For a local Linux build from the repository root, run `bash packaging/linux-deps.sh`,
`cargo build --release --locked --manifest-path desktop/Cargo.toml`, then
`bash packaging/deb.sh 0.2.0`. The unsigned local package is in `build/desktop/`.

## Windows and Linux packages on the macOS release

Pushing a `v*` tag, the same trigger as the macOS release, also runs
`.github/workflows/desktop-packages.yml`. Linux and Windows jobs do not wait on
the macOS job. They attach versioned packages and Velopack update files
(`releases.linux.json`, `releases.win.json`, full and delta `.nupkg` files) to
that GitHub Release, using only `GITHUB_TOKEN`.

Pull requests and pushes to `main` build the same packages and upload them as
workflow artifacts. Those builds are not published to a release.

Code signing is not enabled. To sign update feeds later, add a repository secret
named `DESKTOP_UPDATE_SIGNING_KEY` containing a minisign secret key, and put the
matching public key in `packaging/update-signing.pub`. Until both are present,
CI prints a warning and publishes unsigned packages. Do not commit the secret key.

## Acceptance checks for each platform

1. On a clean VM, verify and install the previous version. Launch via the
   shortcut, open a disposable repository and quit with its tab open.
2. Verify and install the new version without uninstalling. Confirm one entry in
   Installed Apps or `dpkg-query -W leviathan-desktop`, with the new version.
   Relaunch, check the restored tab and recent list, and make a test commit.
   Repeat on both X11 and Wayland. Check Windows app and uninstaller signatures.
3. Reject a modified package or checksum file before install. Uninstall via
   Installed Apps or `sudo apt remove leviathan-desktop`; confirm the executable
   and launcher disappear and the repository is unchanged.
