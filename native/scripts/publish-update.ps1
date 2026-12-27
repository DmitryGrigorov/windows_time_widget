#requires -Version 7.0
# Run after cargo test and cargo build --release. Never upload the signing key.
param(
    [string]$Key = "$env:LOCALAPPDATA\WindowsTimeWidgetSigning\release.pem",
    [string]$OpenSSL = "$env:ProgramFiles\Git\usr\bin\openssl.exe",
    [string]$Server = 'root@5.35.125.244'
)
$ErrorActionPreference = 'Stop'
$exe = Get-Item "$PSScriptRoot\..\target\release\windows-time-widget.exe"
$version = $exe.VersionInfo.ProductVersion
if ($version -notmatch '^\d+\.\d+\.\d+$' -or
    (Get-Content "$PSScriptRoot\..\Cargo.toml") -notcontains "version = `"$version`"") {
    throw 'Build the current release first'
}
$file = "WindowsTimeWidget-$version.exe"
$dir = New-Item -ItemType Directory -Force "$PSScriptRoot\..\..\release\signed-$version"
Copy-Item $exe.FullName "$dir\$file"
$hash = (Get-FileHash "$dir\$file" -Algorithm SHA256).Hash
& $OpenSSL pkey -in $Key -pubout -outform DER -out "$dir\public.der"
if ($LASTEXITCODE) { throw 'Cannot read signing key' }
$public = [Convert]::ToHexString([IO.File]::ReadAllBytes("$dir\public.der")[-32..-1])
if (!(Select-String -Quiet -SimpleMatch $public "$PSScriptRoot\..\src\update.rs")) { throw 'Unexpected signing key' }
[IO.File]::WriteAllText("$dir\message", "WindowsTimeWidget:${version}:$hash")
& $OpenSSL pkeyutl -sign -inkey $Key -rawin -in "$dir\message" -out "$dir\signature"
if ($LASTEXITCODE) { throw 'Signing failed' }
$signature = [Convert]::ToHexString([IO.File]::ReadAllBytes("$dir\signature"))
@{version=$version;sha256=$hash;signature=$signature} | ConvertTo-Json | Set-Content "$dir\latest.json" -Encoding utf8NoBOM
@"
<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Windows Time Widget $version</title>
<style>body{font:18px system-ui;margin:10vh auto;max-width:42rem;padding:1rem;color:#213452}code{overflow-wrap:anywhere}a{color:#154aac}</style>
<h1>Windows Time Widget $version</h1>
<p><a download href="$file">Download $file</a></p>
<p>SHA-256<br><code>$hash</code></p>
<a href="https://github.com/DmitryGrigorov/windows_time_widget">GitHub</a>
"@ | Set-Content "$dir\index.html" -Encoding utf8NoBOM

$sshOptions = @('-o','BatchMode=yes','-o','StrictHostKeyChecking=yes')
$root = '/srv/windows-time-widget'
$previous = ssh @sshOptions $Server "if test -f $root/latest.json; then cat $root/latest.json; fi"
if ($LASTEXITCODE) { throw 'Cannot check current release' }
if ($previous -and [version]($previous | ConvertFrom-Json).version -gt [version]$version) {
    throw 'A newer release is already live'
}
$tmp = "/srv/.wtw-$([guid]::NewGuid().ToString('N'))"
ssh @sshOptions $Server "mkdir -m 700 $tmp"
if ($LASTEXITCODE) { throw 'Cannot create staging directory' }
scp @sshOptions "$dir\$file" "$dir\index.html" "$dir\latest.json" "${Server}:$tmp/"
if ($LASTEXITCODE) { throw 'Upload failed' }
# Publish metadata last. A versioned binary must never change.
ssh @sshOptions $Server "set -e; cd $tmp; echo '$hash  $file' | sha256sum -c -; if test -e $root/$file; then cmp $file $root/$file; fi; chmod 644 $file index.html latest.json; mv $file $root/; mv index.html $root/; mv latest.json $root/; rmdir $tmp"
if ($LASTEXITCODE) { throw 'Publication failed' }
Write-Output "Published $file ($hash)"
