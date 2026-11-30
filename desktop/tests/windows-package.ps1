#requires -Version 7.0
param(
    [Parameter(Mandatory, Position = 0)][string]$Binary,
    [string]$Output
)

$ErrorActionPreference = 'Stop'
$desktop = Split-Path -Parent $PSScriptRoot
$packager = Join-Path $desktop 'package-windows.ps1'
$binaryPath = (Get-Item -LiteralPath $Binary).FullName
$work = Join-Path ([IO.Path]::GetTempPath()) ([Guid]::NewGuid().ToString())
[void][IO.Directory]::CreateDirectory($work)

function Assert-PackageRejected($source, $destination, $expectedError) {
    try {
        & $packager $source $destination
    } catch {
        if ($_.Exception.Message -notmatch $expectedError) { throw }
        return
    }
    throw "Expected the packager to reject '$source' for '$destination'."
}

function Invoke-ExtractedCheck($program, $argument) {
    $stdout = Join-Path $work 'exe-stdout.txt'
    $stderr = Join-Path $work 'exe-stderr.txt'
    $process = Start-Process -FilePath $program -ArgumentList $argument `
        -WorkingDirectory (Split-Path -Parent $program) `
        -RedirectStandardOutput $stdout -RedirectStandardError $stderr -PassThru
    try {
        if (!$process.WaitForExit(30000)) {
            $process.Kill()
            [void]$process.WaitForExit(5000)
            throw "The extracted Windows executable timed out running $argument."
        }
        $process.WaitForExit()
        if ($process.ExitCode -ne 0) {
            $details = [IO.File]::ReadAllText($stderr).Trim()
            throw "The extracted Windows executable failed running $argument with exit code $($process.ExitCode).`n$details"
        }
        return [IO.File]::ReadAllText($stdout).Trim()
    } finally {
        $process.Dispose()
    }
}

try {
    $zip = Join-Path $work 'Open SIME Desktop.zip'
    & $packager $binaryPath $zip

    $unpacked = Join-Path $work 'Extracted app'
    Expand-Archive -LiteralPath $zip -DestinationPath $unpacked
    $expected = @{
        'Open SIME Desktop.exe' = $binaryPath
        'LICENSE.txt' = Join-Path $desktop '../LICENSE'
        'LICENSE-Roboto.txt' = Join-Path $desktop 'fonts/LICENSE-Roboto'
    }
    if (Compare-Object @($expected.Keys) @((Get-ChildItem -LiteralPath $unpacked).Name)) {
        throw 'The portable ZIP must contain exactly the executable and the two licenses.'
    }
    foreach ($name in $expected.Keys) {
        $actual = Get-FileHash -LiteralPath (Join-Path $unpacked $name)
        $original = Get-FileHash -LiteralPath $expected[$name]
        if ($actual.Hash -ne $original.Hash) { throw "The archive changed '$name'." }
    }

    if ($IsWindows) {
        $program = Join-Path $unpacked 'Open SIME Desktop.exe'
        $manifest = Join-Path $desktop 'Cargo.toml'
        $version = Select-String -LiteralPath $manifest -Pattern '^version = "([^"]+)"$'
        $expectedVersion = "Open SIME Desktop $($version.Matches[0].Groups[1].Value)"
        if ((Invoke-ExtractedCheck $program '--version') -cne $expectedVersion) {
            throw "Expected the extracted Windows executable to report '$expectedVersion'."
        }
        [void](Invoke-ExtractedCheck $program '--smoke-test')
        Write-Output "Verified '$expectedVersion' signs in with synthetic data and switches children from the extracted ZIP."
    }

    $originalHash = (Get-FileHash -LiteralPath $zip).Hash
    Assert-PackageRejected $binaryPath $zip 'already exists'
    if ((Get-FileHash -LiteralPath $zip).Hash -ne $originalHash) {
        throw 'The packager overwrote an existing archive.'
    }

    $invalidBinary = Join-Path $work 'Invalid.exe'
    $invalidZip = Join-Path $work 'Invalid.zip'
    [IO.File]::WriteAllText($invalidBinary, 'This is not a PE file.')
    Assert-PackageRejected $invalidBinary $invalidZip 'Windows GUI executable'
    if (Test-Path -LiteralPath $invalidZip) { throw 'Invalid input left an archive.' }
    Write-Output 'Verified Windows ZIP contents, hashes, and rejection paths.'
    if ($Output) {
        $destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
        [IO.File]::Copy($zip, $destination)
    }
} finally {
    [IO.Directory]::Delete($work, $true)
}
