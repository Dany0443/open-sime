#requires -Version 7.0
param(
    [Parameter(Mandatory, Position = 0)][string]$Binary,
    [Parameter(Mandatory, Position = 1)][string]$Output,
    [string]$Version
)

$ErrorActionPreference = 'Stop'
if (!$Version) {
    $versionLine = Select-String -LiteralPath (Join-Path $PSScriptRoot 'Cargo.toml') -Pattern '^version = "([^"]+)"$'
    $Version = $versionLine.Matches[0].Groups[1].Value
}
if ($Version -notmatch '^\d+\.\d+\.\d+$') { throw "Expected a numeric app version." }
$executable = (Get-Item -LiteralPath $Binary).FullName
$destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
if ([IO.Path]::GetExtension($destination) -ne '.exe' -or (Test-Path -LiteralPath $destination)) {
    throw "Expected an unused .exe output path: $destination"
}
$compiler = (Get-Command makensis.exe -ErrorAction SilentlyContinue).Source
if (!$compiler) { $compiler = Join-Path ${env:ProgramFiles(x86)} 'NSIS/makensis.exe' }
if (!(Test-Path -LiteralPath $compiler)) { throw 'Install NSIS to build the Windows installer.' }

$temporary = Join-Path ([IO.Path]::GetDirectoryName($destination)) "$([Guid]::NewGuid()).exe"
$compilerArgs = @('/V2', "/DAPP_VERSION=$Version", "/DBINARY=$executable", "/DOUTPUT=$temporary",
    (Join-Path $PSScriptRoot 'windows-installer.nsi'))
try {
    & $compiler @compilerArgs
    if ($LASTEXITCODE -ne 0) { throw "NSIS failed with exit code $LASTEXITCODE." }
    [IO.File]::Move($temporary, $destination)
} finally {
    [IO.File]::Delete($temporary)
}
Write-Output $destination
