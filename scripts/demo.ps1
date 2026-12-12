param(
    [int]$Seeds = 10,
    [int]$Customers = 60,
    [int]$Units = 12,
    [string]$DatabaseUrl = $(if ($env:DATABASE_URL) { $env:DATABASE_URL } else { "postgresql://postgres:postgres@localhost:5432/dropqueue" })
)
$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

cargo build --bins
$serviceBin = Join-Path $root "target\debug\dropqueue.exe"
$harnessBin = Join-Path $root "target\debug\dropqueue-harness.exe"
$data = Join-Path $root "web\public\data"

function New-EphemeralSecret {
    $bytes = New-Object byte[] 24
    [System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
    return [Convert]::ToBase64String($bytes)
}

$env:APP_ENV = "development"
$env:LOG_LEVEL = "info"
$env:RANDOM_SEED = "1"
$env:DATABASE_URL = $DatabaseUrl
$env:BIND_ADDR = "127.0.0.1:8080"
if (-not $env:OPERATOR_API_KEY) { $env:OPERATOR_API_KEY = New-EphemeralSecret }
if (-not $env:SESSION_SECRET) { $env:SESSION_SECRET = New-EphemeralSecret }
if (-not $env:PAYMENT_WEBHOOK_SECRET) { $env:PAYMENT_WEBHOOK_SECRET = New-EphemeralSecret }
$env:CLOCK_MODE = "system"
$env:JOIN_RATE_LIMIT_PER_MINUTE = "100000"

& $harnessBin fairness --seeds 1-30 --customers 2000 --units 200 --report (Join-Path $data "fairness.json")
& $harnessBin faults --seeds "1-$Seeds" --service-bin $serviceBin --database-url $DatabaseUrl --report (Join-Path $data "faults.json")
& $harnessBin load --customers 300 --units 30 --concurrency 32 --service-bin $serviceBin --database-url $DatabaseUrl --report (Join-Path $data "load.json")

$service = Start-Process -FilePath $serviceBin -PassThru -WindowStyle Hidden
try {
    $ready = $false
    for ($attempt = 0; $attempt -lt 60 -and -not $ready; $attempt++) {
        try { $ready = (Invoke-WebRequest -UseBasicParsing "http://127.0.0.1:8080/healthz").StatusCode -eq 200 } catch { Start-Sleep -Milliseconds 500 }
    }
    if (-not $ready) { throw "the service did not become healthy" }

    $seeding = Start-Process -FilePath $harnessBin -ArgumentList "demo", "--service-url", "http://127.0.0.1:8080", "--seed", "7", "--customers", $Customers, "--units", $Units -PassThru -NoNewWindow
    Set-Location (Join-Path $root "web")
    if (-not (Test-Path node_modules)) { npm install }
    $env:DROPQUEUE_URL = "http://127.0.0.1:8080"
    Start-Process "http://localhost:5173"
    npm run dev
}
finally {
    if ($seeding -and -not $seeding.HasExited) { Stop-Process -Id $seeding.Id }
    Stop-Process -Id $service.Id -ErrorAction SilentlyContinue
}
