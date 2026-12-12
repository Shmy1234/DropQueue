param(
    [ValidateSet("debug", "release")]
    [string]$Profile = "debug",
    [string]$OutDir = "artifacts/release"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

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

$bundle = Join-Path $root $OutDir
if (Test-Path $bundle) {
    Remove-Item -LiteralPath $bundle -Recurse -Force
}
$webOut = Join-Path $bundle "web/dist"
New-Item -ItemType Directory -Path $webOut -Force | Out-Null

$binDir = Join-Path $root "target/$Profile"
Copy-Item (Join-Path $binDir "dropqueue.exe") $bundle
Copy-Item (Join-Path $binDir "dropqueue-harness.exe") $bundle
Copy-Item (Join-Path $root "web/dist/*") $webOut -Recurse
Copy-Item (Join-Path $root ".env.example") $bundle
Copy-Item (Join-Path $root "README.md") $bundle

$dataDir = Join-Path $webOut "data"
New-Item -ItemType Directory -Path $dataDir -Force | Out-Null
foreach ($report in @("load.json", "faults.json", "fairness.json")) {
    $src = Join-Path $root "artifacts/$report"
    if (Test-Path $src) {
        Copy-Item $src $dataDir
    }
}

Write-Output "Packaged DropQueue ($Profile) into $bundle"
