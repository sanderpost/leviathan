# Build the unsigned Windows desktop packages: zip and Inno Setup installer.
$ErrorActionPreference = 'Stop'
$version = $env:VERSION
if (-not $version) { throw 'VERSION is required' }

$exe = 'desktop/target/release/leviathan-desktop.exe'
if (-not (Test-Path $exe)) { throw "Missing $exe; build the desktop client first." }

$out = 'build/desktop'
New-Item -ItemType Directory -Force -Path $out | Out-Null

$stage = Join-Path $env:RUNNER_TEMP "leviathan-desktop-$version-windows-x86_64"
if (Test-Path $stage) { Remove-Item $stage -Recurse -Force }
New-Item -ItemType Directory -Force -Path $stage | Out-Null
Copy-Item $exe (Join-Path $stage 'leviathan-desktop.exe')
Copy-Item LICENSE (Join-Path $stage 'LICENSE')
$zip = Join-Path $out "leviathan-desktop-$version-windows-x86_64.zip"
if (Test-Path $zip) { Remove-Item $zip -Force }
Compress-Archive -Path (Join-Path $stage '*') -DestinationPath $zip

$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
if (-not (Test-Path $iscc)) { throw "Inno Setup compiler not found at $iscc" }
& $iscc "/DVersion=$version" packaging/windows-unsigned.iss
if ($LASTEXITCODE) { throw 'Installer build failed' }

$vpk = Get-Command vpk -ErrorAction SilentlyContinue
if ($vpk) {
    $pack = Join-Path $env:RUNNER_TEMP 'velopack-pack'
    if (Test-Path $pack) { Remove-Item $pack -Recurse -Force }
    New-Item -ItemType Directory -Force -Path $pack | Out-Null
    Copy-Item $exe (Join-Path $pack 'leviathan-desktop.exe')
    $notes = Join-Path $env:RUNNER_TEMP 'velopack-notes.md'
    Set-Content -Path $notes -Value "Leviathan $version"
    $velo = 'build/velopack'
    New-Item -ItemType Directory -Force -Path $velo | Out-Null
    & vpk pack -u dev.leviathan.desktop -v $version -p $pack -e leviathan-desktop.exe --packTitle Leviathan --packAuthors 'Rico &amp; Sander' --channel win --runtime win-x64 --releaseNotes $notes -o $velo
    if ($LASTEXITCODE) { throw 'Velopack pack failed' }
    Copy-Item (Join-Path $velo '*') $out -Force
} else {
    Write-Warning 'vpk is not installed; skipped Velopack Windows packages.'
}
