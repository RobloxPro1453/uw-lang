<#
.SYNOPSIS
  Hedefli hizli test kapisi: yalniz verilen crate'ler icin `cargo test` kosar.

.DESCRIPTION
  Tam kapinin (`cargo test --workspace`) yerine gecmez; kucuk degisiklikte
  dokunulan crate'i hizli dogrulamak icindir. Tam kapi entegratorun treninde kosar.

  Ozel hedefler:
    docs        -> cargo test -p uw_cli --test docs_map  (belge haritasi)
    uw_cli-bin  -> cargo test -p uw_cli --bin uw         (yalniz bin testleri)

  Cikis kodu: tum hedefler gecerse 0, biri kalirsa 1, kullanim hatasinda 2.

.EXAMPLE
  .\py\hizli_kapi.ps1 uw_syntax
  .\py\hizli_kapi.ps1 uw_core uw_emit
  .\py\hizli_kapi.ps1 -Docs uw_syntax
  .\py\hizli_kapi.ps1 -ChangedDocs uw_core
  .\py\hizli_kapi.ps1 docs uw_cli-bin
#>
[CmdletBinding()]
param(
    # Crate adlari (veya ozel hedefler: docs, uw_cli-bin). Anahtarlar konumdan sonra gelir.
    [Parameter(Position = 0, ValueFromRemainingArguments = $true)]
    [string[]]$Crates,

    # docs_map kapisini da kos.
    [switch]$Docs,

    # Calisma agacinda .md / docs/ degisikligi varsa docs_map'i otomatik ekle.
    [switch]$ChangedDocs
)

$ErrorActionPreference = 'Continue'

# Depo kokune git (betik py/ altinda; her dizinden calisabilsin).
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $RepoRoot
try {
    # 'docs' sozcugu ayrica Docs anahtari sayilir.
    $Targets = @()
    foreach ($c in @($Crates)) {
        if ($null -eq $c -or "$c" -eq '') { continue }
        if ($c -eq 'docs') { $Docs = $true } else { $Targets += $c }
    }

    if ($ChangedDocs -and -not $Docs) {
        $status = git status --porcelain 2>$null
        if ($LASTEXITCODE -eq 0 -and ($status | Where-Object { $_ -match '\.md"?\s*$' -or $_ -match 'docs/' })) {
            $Docs = $true
            Write-Host 'Degismis belge bulundu: docs_map kapisi eklendi.'
        }
    }

    if ($Targets.Count -eq 0 -and -not $Docs) {
        Write-Host 'Kullanim: .\py\hizli_kapi.ps1 [-Docs] [-ChangedDocs] <crate>...'
        Write-Host 'Ornek : .\py\hizli_kapi.ps1 uw_syntax'
        Write-Host '        .\py\hizli_kapi.ps1 uw_core uw_emit'
        Write-Host 'Ozel  : docs (docs_map), uw_cli-bin (yalniz bin testleri)'
        exit 2
    }

    # Hedef -> cargo test argumanlari
    $Jobs = @()
    foreach ($t in $Targets) {
        if ($t -eq 'uw_cli-bin') {
            $Jobs += @{ Name = 'uw_cli-bin'; Args = @('test', '-p', 'uw_cli', '--bin', 'uw') }
        } else {
            $Jobs += @{ Name = $t; Args = @('test', '-p', $t) }
        }
    }
    if ($Docs) {
        $Jobs += @{ Name = 'docs_map'; Args = @('test', '-p', 'uw_cli', '--test', 'docs_map') }
    }

    $Results = @()
    $Total = [System.Diagnostics.Stopwatch]::StartNew()

    foreach ($job in $Jobs) {
        Write-Host ''
        Write-Host "=== $($job.Name): cargo $($job.Args -join ' ') ==="
        $Sw = [System.Diagnostics.Stopwatch]::StartNew()
        & cargo @($job.Args)
        $code = $LASTEXITCODE
        $Sw.Stop()
        $sec = [math]::Round($Sw.Elapsed.TotalSeconds, 2)
        $ok = ($code -eq 0)
        $Results += [pscustomobject]@{ Target = $job.Name; Seconds = $sec; Ok = $ok }
        Write-Host "--- $($job.Name): $sec sn, $(if ($ok) { 'GECTI' } else { "KALDI (exit $code)" })"
    }

    $Total.Stop()
    $totalSec = [math]::Round($Total.Elapsed.TotalSeconds, 2)

    Write-Host ''
    Write-Host '=== OZET ==='
    $Results | ForEach-Object {
        $mark = if ($_.Ok) { 'GECTI' } else { 'KALDI' }
        '{0,-14} {1,8} sn  {2}' -f $_.Target, $_.Seconds, $mark
    }
    Write-Host ('TOPLAM: {0} sn ({1} hedef)' -f $totalSec, $Results.Count)
    if ($totalSec -ge 60) {
        Write-Host 'UYARI: toplam 60 sn hedefini asti (soguk derleme ya da agir crate olabilir).'
    }

    $failed = @($Results | Where-Object { -not $_.Ok })
    if ($failed.Count -gt 0) { exit 1 }
    exit 0
}
finally {
    Pop-Location
}
