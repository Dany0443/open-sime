#requires -Version 7.0
param(
    [Parameter(Mandatory, Position = 0)][string]$Binary,
    [Parameter(Mandatory)][string]$Output
)

$ErrorActionPreference = 'Stop'
$build = Join-Path (Split-Path -Parent $PSScriptRoot) 'package-windows-installer.ps1'
$work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
$installed = Join-Path $env:LOCALAPPDATA 'Programs/Open SIME Native'
$program = Join-Path $installed 'Open SIME Desktop.exe'
$previousProgram = Join-Path $installed 'Open SIME Native.exe'
$uninstaller = Join-Path $installed 'Uninstall.exe'
$registryKey = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\OpenSIMENative'
$shortcutName = 'Open SIME Desktop.lnk'
$shortcuts = @(
    (Join-Path ([Environment]::GetFolderPath('DesktopDirectory')) $shortcutName),
    (Join-Path ([Environment]::GetFolderPath('Programs')) $shortcutName)
)
$previousShortcuts = $shortcuts | ForEach-Object { Join-Path (Split-Path -Parent $_) 'Open SIME Native.lnk' }
$preferences = Join-Path $env:APPDATA 'open-sime-native'
$session = Join-Path $env:LOCALAPPDATA 'open-sime-native'
foreach ($path in @($installed, $registryKey, $preferences, $session) + $shortcuts + $previousShortcuts) {
    if (Test-Path -LiteralPath $path) { throw "Installer tests need a clean Windows profile." }
}

function Invoke-Gui($path, $argument, $expected = 0) {
    $process = Start-Process -FilePath $path -ArgumentList $argument -Wait -PassThru
    if ($process.ExitCode -ne $expected) { throw "$path $argument returned $($process.ExitCode), expected $expected." }
}

function Test-InstalledStartup($program) {
    $stderr = Join-Path $work 'smoke-stderr.txt'
    $process = Start-Process -FilePath $program -ArgumentList '--smoke-test' `
        -WorkingDirectory (Split-Path -Parent $program) `
        -RedirectStandardError $stderr -PassThru
    try {
        if (!$process.WaitForExit(30000)) {
            $process.Kill()
            [void]$process.WaitForExit(5000)
            throw "The installed Windows executable timed out running --smoke-test."
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) {
            $details = [IO.File]::ReadAllText($stderr).Trim()
            throw "The installed Windows executable failed running --smoke-test with exit code $($process.ExitCode).`n$details"
        }
    } finally {
        $process.Dispose()
    }
}

[void][IO.Directory]::CreateDirectory($work)
try {
    $old = Join-Path $work 'Old.exe'
    $oldBinary = Join-Path $work 'old-app.exe'
    Copy-Item -LiteralPath $Binary -Destination $oldBinary
    Add-Content -LiteralPath $oldBinary -Value 'synthetic previous build'
    & $build $oldBinary $old -Version '0.0.0'
    & $build $Binary $Output

    Invoke-Gui $old '/S'
    if ((Get-FileHash $program).Hash -ne (Get-FileHash $oldBinary).Hash) { throw 'First installation failed.' }
    [void][IO.Directory]::CreateDirectory($preferences)
    [void][IO.Directory]::CreateDirectory($session)
    $markers = @((Join-Path $preferences 'preferences.json'), (Join-Path $session 'session.enc'))
    foreach ($file in $markers) { [IO.File]::WriteAllText($file, 'synthetic local data') }

    Move-Item -LiteralPath $program -Destination $previousProgram
    for ($i = 0; $i -lt $shortcuts.Count; $i++) {
        Move-Item -LiteralPath $shortcuts[$i] -Destination $previousShortcuts[$i]
    }
    Invoke-Gui $Output '/S'
    foreach ($path in @($previousProgram) + $previousShortcuts) {
        if (Test-Path -LiteralPath $path) { throw "Upgrade left an old program or shortcut: $path" }
    }
    if ((Get-FileHash $program).Hash -ne (Get-FileHash $Binary).Hash) { throw 'Upgrade did not replace the executable.' }
    $shell = New-Object -ComObject WScript.Shell
    foreach ($link in $shortcuts) {
        if (!(Test-Path -LiteralPath $link) -or $shell.CreateShortcut($link).TargetPath -ne $program) {
            throw "Missing or incorrect shortcut: $link"
        }
    }
    Invoke-Gui $old '/S' 1
    Test-InstalledStartup $program
    Invoke-Gui $uninstaller '/S'
    foreach ($path in @($installed, $registryKey) + $shortcuts) {
        if (Test-Path -LiteralPath $path) { throw "Uninstall left an entry: $path" }
    }
    foreach ($file in $markers) {
        if ([IO.File]::ReadAllText($file) -ne 'synthetic local data') { throw 'Local data changed.' }
    }
    Write-Output 'Verified install, upgrade, downgrade rejection, shortcuts, app startup, and uninstall.'
} finally {
    if (Test-Path -LiteralPath $uninstaller) { Invoke-Gui $uninstaller '/S' }
    foreach ($path in @($work, $preferences, $session)) {
        if (Test-Path -LiteralPath $path) { [IO.Directory]::Delete($path, $true) }
    }
}
