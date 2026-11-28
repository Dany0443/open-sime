#requires -Version 7.0
# Package an already-built Windows release executable without modifying it.
[CmdletBinding()]
param(
    [Parameter(Mandatory, Position = 0)][string]$Binary,
    [Parameter(Mandatory, Position = 1)][string]$Output
)

$ErrorActionPreference = 'Stop'
$destination = $ExecutionContext.SessionState.Path.GetUnresolvedProviderPathFromPSPath($Output)
if ([IO.Path]::GetExtension($destination) -ne '.zip') {
    throw "Expected a .zip output path: $destination"
}
if (Test-Path -LiteralPath $destination) {
    throw "The ZIP output already exists: $destination"
}

$executable = (Get-Item -LiteralPath $Binary).FullName
$reader = [System.Reflection.PortableExecutable.PEReader]::new([IO.File]::OpenRead($executable))
try {
    $headers = $reader.PEHeaders
} catch [BadImageFormatException] {
    throw "Expected a Windows GUI executable: $executable"
} finally {
    $reader.Dispose()
}
if (!$headers.IsExe -or
    $headers.PEHeader.Subsystem -ne 'WindowsGui' -or
    $headers.CoffHeader.Machine -notin @('Amd64', 'Arm64')) {
    throw "Expected an x64 or ARM64 Windows GUI executable: $executable"
}

$temporary = Join-Path ([IO.Path]::GetDirectoryName($destination)) ([IO.Path]::GetRandomFileName())
$archive = [IO.Compression.ZipFile]::Open($temporary, [IO.Compression.ZipArchiveMode]::Create)
try {
    try {
        $files = [ordered]@{
            'Open SIME Native.exe' = $executable
            'LICENSE.txt' = Join-Path $PSScriptRoot '../../LICENSE'
            'LICENSE-Roboto.txt' = Join-Path $PSScriptRoot 'fonts/LICENSE-Roboto'
        }
        foreach ($name in $files.Keys) {
            [void][IO.Compression.ZipFileExtensions]::CreateEntryFromFile($archive, $files[$name], $name)
        }
    } finally {
        $archive.Dispose()
    }
    # A file appearing at the destination during compression is preserved.
    [IO.File]::Move($temporary, $destination)
} finally {
    [IO.File]::Delete($temporary)
}
Write-Output $destination
