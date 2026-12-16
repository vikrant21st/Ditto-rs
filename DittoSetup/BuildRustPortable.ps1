param(
    [Parameter(Mandatory = $true)]
    [string]$SourceDirectory,

    [Parameter(Mandatory = $true)]
    [string]$OutputZip,

    [string]$ExecutableName = "Ditto.exe"
)

$ErrorActionPreference = "Stop"

$source = (Resolve-Path $SourceDirectory).Path
$executable = Join-Path $source $ExecutableName
if (-not (Test-Path $executable -PathType Leaf)) {
    throw "Rust release layout is missing $ExecutableName at $executable"
}

$requiredDirectories = @("Language", "Themes", "Addins")
foreach ($directory in $requiredDirectories) {
    $path = Join-Path $source $directory
    if (-not (Test-Path $path -PathType Container)) {
        throw "Rust release layout is missing required directory $directory"
    }
}

$outputDirectory = Split-Path -Parent $OutputZip
if ($outputDirectory -and -not (Test-Path $outputDirectory)) {
    New-Item -ItemType Directory -Force -Path $outputDirectory | Out-Null
}

if (Test-Path $OutputZip) {
    Remove-Item $OutputZip -Force
}

Compress-Archive -Path (Join-Path $source "*") -DestinationPath $OutputZip -CompressionLevel Optimal
