# dogrula.ps1 - smoke check for examples/parite_4 (K04 Divan of Calradia).
# Runs `uw check` and `uw build --no-install`, then checks the generated locks and
# output table files. Usage (from anywhere):  pwsh examples/parite_4/dogrula.ps1
param(
    [string]$Uw = ""
)

$ErrorActionPreference = "Stop"
$root = (Resolve-Path (Join-Path $PSScriptRoot "..\..")).Path
if (-not $Uw) { $Uw = Join-Path $root "target\debug\uw.exe" }
if (-not (Test-Path $Uw)) { throw "uw.exe not found at $Uw (pass -Uw path)" }

Push-Location $root
try {
    Write-Host "== uw check examples/parite_4 =="
    & $Uw check examples/parite_4
    if ($LASTEXITCODE -ne 0) { throw "uw check failed (exit $LASTEXITCODE)" }

    Write-Host "== uw build --no-install examples/parite_4 =="
    & $Uw build --no-install examples/parite_4
    if ($LASTEXITCODE -ne 0) { throw "uw build failed (exit $LASTEXITCODE)" }

    $out = Join-Path $root "target\uw-build\parite_4\staging\out"
    $files = @(Get-ChildItem -File $out)
    if ($files.Count -lt 30) { throw "expected at least 30 output tables, found $($files.Count)" }
    foreach ($lock in @("base.lock", "native.lock", "slots.lock", "variables.lock", "quick_strings.lock", "flows.lock")) {
        $p = Join-Path $PSScriptRoot $lock
        if (-not (Test-Path $p)) { throw "missing lock $lock" }
    }
    $slots = Get-Content (Join-Path $PSScriptRoot "slots.lock") -Raw
    foreach ($field in @("divan_trust", "divan_pact", "divan_pact_days", "divan_war_days", "divan_mourning", "divan_tribute_in", "divan_tribute_out", "divan_courier_cd")) {
        if ($slots -notmatch [regex]::Escape($field)) { throw "slots.lock missing $field" }
    }
    $flows = Get-Content (Join-Path $PSScriptRoot "flows.lock") -Raw
    if ($flows -notmatch "envoy_courier") { throw "flows.lock missing envoy_courier" }
    Write-Host "OK: check passed, build passed, $($files.Count) output tables, locks present."
} finally {
    Pop-Location
}
