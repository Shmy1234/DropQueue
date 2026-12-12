param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "debug",
    [string]$OutDir = "artifacts/release"
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Split-Path -Parent $PSScriptRoot)).Path
Set-Location $root

function Assert-NotReparsePoint([string]$PathToCheck) {
    if (Test-Path -LiteralPath $PathToCheck) {
        $item = Get-Item -LiteralPath $PathToCheck -Force
        if (($item.Attributes -band [IO.FileAttributes]::ReparsePoint) -ne 0) {
            throw "Refusing symlink or junction path: $PathToCheck"
        }
    }
}

if ([string]::IsNullOrWhiteSpace($OutDir) -or [IO.Path]::IsPathRooted($OutDir) -or ($OutDir -match '(^|[\\/])\.\.([\\/]|$)')) {
    throw "OutDir must be a relative path under artifacts/release or artifacts/portable without '..'"
}

$normalized = ($OutDir -replace '\\', '/').TrimEnd('/')
$allowed = ($normalized -eq "artifacts/release") -or ($normalized -eq "artifacts/portable") -or
           ($normalized -like "artifacts/release/*") -or ($normalized -like "artifacts/portable/*")
if (-not $allowed) {
    throw "OutDir must be inside artifacts/release or artifacts/portable: $OutDir"
}

$artifactsRoot = Join-Path $root "artifacts"
Assert-NotReparsePoint $artifactsRoot
$current = $root
foreach ($segment in ($normalized -split '/')) {
    $current = Join-Path $current $segment
    Assert-NotReparsePoint $current
}
$outPath = $current

$env:CARGO_BUILD_JOBS = "1"
$cargoArgs = @("build", "--locked", "--bins")
if ($Profile -eq "release") {
    $cargoArgs += "--release"
}
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Push-Location (Join-Path $root "web")
try {
    $env:GOMAXPROCS = "1"
    if (-not (Test-Path "node_modules")) {
        & npm.cmd ci --ignore-scripts
        if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
    }
    & npm.cmd run build
    if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
} finally {
    Pop-Location
}

New-Item -ItemType Directory -Path $outPath -Force | Out-Null
$stamp = (Get-Date).ToUniversalTime().ToString("yyyyMMddTHHmmssZ")
$bundle = Join-Path $outPath "dropqueue-$Profile-$stamp-$PID"
$webOut = Join-Path $bundle "web/dist"
$dataDir = Join-Path $webOut "data"
New-Item -ItemType Directory -Path $webOut -Force | Out-Null

$binDir = Join-Path $root "target/$Profile"
Copy-Item -LiteralPath (Join-Path $binDir "dropqueue.exe") -Destination $bundle
Copy-Item -LiteralPath (Join-Path $binDir "dropqueue-harness.exe") -Destination $bundle
Copy-Item -Path (Join-Path $root "web/dist/*") -Destination $webOut -Recurse -Force
New-Item -ItemType Directory -Path $dataDir -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $root ".env.example") -Destination $bundle
Copy-Item -LiteralPath (Join-Path $root "README.md") -Destination $bundle
Copy-Item -LiteralPath (Join-Path $root "LICENSE") -Destination $bundle

Copy-Item -LiteralPath (Join-Path $root "docs/RUN.md") -Destination $bundle

$zipPath = Join-Path $outPath "dropqueue-$Profile.zip"
Assert-NotReparsePoint $zipPath
& python (Join-Path $root "scripts/archive_bundle.py") $bundle $zipPath
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Output "Packaged DropQueue ($Profile) into $bundle"
Write-Output "Archive: $zipPath"
