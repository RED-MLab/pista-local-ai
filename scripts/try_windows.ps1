# Installs the finished Windows download, opens the app, takes a picture of it and removes it
# again. Used by .github/workflows/release.yml on a computer that is thrown away afterwards.
$ErrorActionPreference = "Stop"
$setup = Get-ChildItem dist\*-setup.exe | Select-Object -First 1
$done = Start-Process $setup.FullName "/VERYSILENT /SUPPRESSMSGBOXES /NORESTART" -Wait -PassThru
if ($done.ExitCode -ne 0) { throw "The installer ended with $($done.ExitCode)." }
$folder = "$env:LOCALAPPDATA\Programs\Pista Local AI"
if (-not (Test-Path "$folder\pista-local-ai.exe")) { throw "The app is not in $folder." }
if (-not (Test-Path "$env:APPDATA\Microsoft\Windows\Start Menu\Programs\Pista Local AI.lnk")) {
    throw "The app is not in the Start menu."
}

$app = Start-Process "$folder\pista-local-ai.exe" -PassThru
Start-Sleep 12
$app.Refresh()
if ($app.HasExited) { throw "The app ended with $($app.ExitCode)." }
"Title: $($app.MainWindowTitle)"
"Memory: $([math]::Round($app.WorkingSet64 / 1MB)) MB"
Add-Type -AssemblyName System.Drawing, System.Windows.Forms
$screen = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$picture = New-Object System.Drawing.Bitmap $screen.Width, $screen.Height
[System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
$picture.Save("$PWD\windows.png")
# The background, the sidebar and the orange lines must be there, otherwise the window is empty.
$wanted = @{ "12,12,13" = "background"; "20,20,22" = "sidebar"; "240,140,58" = "orange lines" }
$seen = @{}
for ($y = 0; $y -lt $screen.Height; $y += 1) {
    for ($x = 0; $x -lt $screen.Width; $x += 3) {
        $c = $picture.GetPixel($x, $y)
        $seen["$($c.R),$($c.G),$($c.B)"] += 1
    }
}
foreach ($color in $wanted.Keys) {
    "$($wanted[$color]): $([int]$seen[$color]) points"
    if ([int]$seen[$color] -lt 50) { throw "The window doesn't show the $($wanted[$color])." }
}
"Different colors: $($seen.Count)"
$app.CloseMainWindow() | Out-Null
if (-not $app.WaitForExit(15000)) { throw "The app did not close." }
if (-not (Test-Path "$env:LOCALAPPDATA\pista-local-ai")) { "It saved nothing yet, which is fine." }

$done = Start-Process "$folder\unins000.exe" "/VERYSILENT /SUPPRESSMSGBOXES" -Wait -PassThru
Start-Sleep 2
if (Test-Path "$folder\pista-local-ai.exe") { throw "The app is still there after uninstalling." }
"Installing, opening, closing and uninstalling all work."
