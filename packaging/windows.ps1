$ErrorActionPreference = 'Stop'
$iscc = "${env:ProgramFiles(x86)}\Inno Setup 6\ISCC.exe"
$env:PATH = "${env:ProgramFiles(x86)}\Windows Kits\10\bin\10.0.26100.0\x64;$env:PATH"
$pfx = Join-Path $env:RUNNER_TEMP 'leviathan.pfx'
$cert = $null
try {
    $password = ConvertTo-SecureString $env:WINDOWS_PFX_PASSWORD -AsPlainText -Force
    [IO.File]::WriteAllBytes($pfx, [Convert]::FromBase64String($env:WINDOWS_PFX_BASE64))
    $cert = Import-PfxCertificate -FilePath $pfx -CertStoreLocation Cert:\CurrentUser\My -Password $password
    $sign = "signtool.exe sign /sha1 $($cert.Thumbprint) /fd SHA256 /tr http://timestamp.digicert.com /td SHA256 `$f"
    & $iscc "/DVersion=$env:VERSION" "/Sauthenticode=$sign" packaging/windows.iss
    if ($LASTEXITCODE) { throw "Installer build failed" }
    foreach ($file in @("desktop/target/release/leviathan-desktop.exe", "build/desktop/leviathan-desktop-$env:VERSION-x64-setup.exe")) {
        $signature = Get-AuthenticodeSignature $file
        if ($signature.Status -ne 'Valid' -or $signature.SignerCertificate.Thumbprint -ne $cert.Thumbprint -or !$signature.TimeStamperCertificate) {
            throw "Invalid or missing timestamped signature: $file"
        }
    }
} finally {
    Remove-Item $pfx -Force -ErrorAction SilentlyContinue
    if ($cert) { Remove-Item "Cert:\CurrentUser\My\$($cert.Thumbprint)" -DeleteKey }
}
