# Builds the downloads for Windows: an installer and a zip that works without installing.
# Used by .github/workflows/release.yml. By hand it needs Rust and Inno Setup 6.
param([string]$Tag = "")
$ErrorActionPreference = "Stop"
Set-Location (Join-Path $PSScriptRoot "..")

$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"' | Select-Object -First 1).Matches.Groups[1].Value
if ($Tag -and $Tag -ne "v$version") {
    throw "The tag is $Tag, but Cargo.toml says v$version. Change one of them first."
}

cargo build --release --locked
if ($LASTEXITCODE -ne 0) { throw "The build failed." }
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "target" }
$program = (Resolve-Path "$target\release\pista-local-ai.exe").Path

if (Test-Path dist) { Remove-Item dist -Recurse -Force }
$name = "pista-local-ai-v$version-windows-x86_64"
New-Item -ItemType Directory "dist\$name\licenses" -Force | Out-Null
Copy-Item $program "dist\$name\"
Copy-Item LICENSE "dist\$name\LICENSE.txt"
Copy-Item README.md, CHANGELOG.md "dist\$name\"
Copy-Item assets\fonts\LICENSE-*.txt "dist\$name\licenses\"
Compress-Archive "dist\$name" "dist\$name-portable.zip"
Remove-Item "dist\$name" -Recurse -Force

$compiler = (Get-Command iscc -ErrorAction SilentlyContinue).Source
if (-not $compiler) {
    $compiler = @("$env:LOCALAPPDATA\Programs", ${env:ProgramFiles(x86)}, $env:ProgramFiles) |
        ForEach-Object { Join-Path $_ "Inno Setup 6\ISCC.exe" } |
        Where-Object { Test-Path $_ } | Select-Object -First 1
}
if (-not $compiler) { throw "Inno Setup 6 is missing. Get it from https://jrsoftware.org/isdl.php" }
& $compiler "/Q" "/DVersion=$version" "/DProgram=$program" scripts\windows.iss
if ($LASTEXITCODE -ne 0) { throw "The installer could not be made." }

Get-ChildItem dist -Include *.exe, *.zip -Recurse | ForEach-Object {
    $hash = (Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower()
    [IO.File]::WriteAllText("$($_.FullName).sha256", "$hash  $($_.Name)`n")
}
Get-ChildItem dist | Format-Table Name, Length
