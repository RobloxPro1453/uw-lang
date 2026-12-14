<#
.SYNOPSIS
  Hedefli hizli test kapisi: yalniz verilen crate'ler icin `cargo test` kosar.

.DESCRIPTION
  Tam kapinin (`cargo test --workspace`) yerine gecmez; kucuk degisiklikte
  dokunulan crate'i hizli dogrulamak icindir. Tam kapi entegratorun treninde kosar.

  Ozel hedefler:
    docs        -> cargo test -p uw_cli --test docs_map  (belge haritasi)
    uw_cli-bin  -> cargo test -p uw_cli --bin uw         (yalniz bin testleri)
    pyruntime   -> python py/test_uw_runtime.py          (uw_runtime birim testleri)
    pygen       -> python py/test_generators.py           (hooks/event_tables regen-diff kapisi; kit yoksa yapisal denetim)

  -Merged (opt-in): duz crate hedeflerinin tamamini tek bir
  `cargo test -p a -p b ... --no-fail-fast` cagrisiyla kosar (crate basina
  ayri cargo kilit kuyrugu yok). Ozel hedefler (docs, uw_cli-bin) her durumda
  ayri cagrilar olarak kalir. Birlesik kosuda crate basi sure olculemez;
  ozette birlesik duvar suresi ve cargo cikisindan turetilen crate sonucu
  gosterilir. Atif belirsizse sonuc "BILINMIYOR" yazilir ve cargo'nun kendi
  ozet satirlari aynen basilir. Varsayilan (anahtarsiz) davranis sirali kosudur.

  Cikis kodu: tum hedefler gecerse 0, biri kalirsa 1, kullanim hatasinda 2.

.EXAMPLE
  .\py\hizli_kapi.ps1 uw_syntax
  .\py\hizli_kapi.ps1 uw_core uw_emit
  .\py\hizli_kapi.ps1 -Merged uw_syntax uw_core
  .\py\hizli_kapi.ps1 -Docs uw_syntax
  .\py\hizli_kapi.ps1 -ChangedDocs uw_core
  .\py\hizli_kapi.ps1 docs uw_cli-bin
  .\py\hizli_kapi.ps1 pyruntime pygen
#>
[CmdletBinding()]
param(
    # Crate adlari (veya ozel hedefler: docs, uw_cli-bin). Anahtarlar konumdan sonra gelir.
    [Parameter(Position = 0, ValueFromRemainingArguments = $true)]
    [string[]]$Crates,

    # docs_map kapisini da kos.
    [switch]$Docs,

    # py/test_uw_runtime.py kapisini da kos.
    [switch]$PyRuntime,

    # py/test_generators.py kapisini da kos.
    [switch]$PyGen,

    # Calisma agacinda .md / docs/ degisikligi varsa docs_map'i otomatik ekle.
    [switch]$ChangedDocs,

    # Duz crate'leri tek bir cargo test cagrisinda birlestir (bkz. aciklama).
    [switch]$Merged
)

$ErrorActionPreference = 'Continue'

# Depo kokune git (betik py/ altinda; her dizinden calisabilsin).
$RepoRoot = (Resolve-Path (Join-Path $PSScriptRoot '..')).Path
Push-Location $RepoRoot
try {
    # 'docs', 'pyruntime', 'pygen' sozcukleri ayrica anahtar sayilir.
    $Targets = @()
    foreach ($c in @($Crates)) {
        if ($null -eq $c -or "$c" -eq '') { continue }
        if ($c -eq 'docs') { $Docs = $true }
        elseif ($c -eq 'pyruntime') { $PyRuntime = $true }
        elseif ($c -eq 'pygen') { $PyGen = $true }
        else { $Targets += $c }
    }

    if ($ChangedDocs -and -not $Docs) {
        $status = git status --porcelain 2>$null
        if ($LASTEXITCODE -eq 0 -and ($status | Where-Object { $_ -match '\.md"?\s*$' -or $_ -match 'docs/' })) {
            $Docs = $true
            Write-Host 'Degismis belge bulundu: docs_map kapisi eklendi.'
        }
    }

    if ($Targets.Count -eq 0 -and -not $Docs -and -not $PyRuntime -and -not $PyGen) {
        Write-Host 'Kullanim: .\py\hizli_kapi.ps1 [-Docs] [-ChangedDocs] [-Merged] <crate>...'
        Write-Host 'Ornek : .\py\hizli_kapi.ps1 uw_syntax'
        Write-Host '        .\py\hizli_kapi.ps1 uw_core uw_emit'
        Write-Host '        .\py\hizli_kapi.ps1 -Merged uw_core uw_emit'
        Write-Host 'Ozel  : docs (docs_map), uw_cli-bin (yalniz bin testleri), pyruntime, pygen'
        exit 2
    }

    # Hedef -> cargo test argumanlari
    # -Merged: duz crate'ler tek is, ozel hedefler (uw_cli-bin, docs_map) ayri isler.
    # Anahtarsiz: her hedef eskisi gibi ayri is (varsayilan davranis degismez).
    $Jobs = @()
    $PlainTargets = @($Targets | Where-Object { $_ -ne 'uw_cli-bin' })
    if ($Merged -and $PlainTargets.Count -gt 0) {
        $MergedArgs = @('test')
        foreach ($t in $PlainTargets) { $MergedArgs += @('-p', $t) }
        $MergedArgs += '--no-fail-fast'
        $Jobs += @{ Name = ('merged:' + ($PlainTargets -join '+')); Args = $MergedArgs; IsMerged = $true; Plain = $PlainTargets }
    }
    foreach ($t in $Targets) {
        if ($t -eq 'uw_cli-bin') {
            $Jobs += @{ Name = 'uw_cli-bin'; Args = @('test', '-p', 'uw_cli', '--bin', 'uw'); IsMerged = $false }
        } elseif (-not $Merged) {
            $Jobs += @{ Name = $t; Args = @('test', '-p', $t); IsMerged = $false }
        }
    }
    if ($Docs) {
        $Jobs += @{ Name = 'docs_map'; Args = @('test', '-p', 'uw_cli', '--test', 'docs_map'); IsMerged = $false }
    }
    if ($PyRuntime) {
        $Jobs += @{ Name = 'pyruntime'; Args = @(); IsMerged = $false; Python = @('py/test_uw_runtime.py') }
    }
    if ($PyGen) {
        $Jobs += @{ Name = 'pygen'; Args = @(); IsMerged = $false; Python = @('py/test_generators.py') }
    }

    $Results = @()
    $Total = [System.Diagnostics.Stopwatch]::StartNew()

    foreach ($job in $Jobs) {
        Write-Host ''
        if ($job.Python) { Write-Host "=== $($job.Name): python $($job.Python -join ' ') ===" }
        else { Write-Host "=== $($job.Name): cargo $($job.Args -join ' ') ===" }
        $Sw = [System.Diagnostics.Stopwatch]::StartNew()
        if ($job.IsMerged) {
            # Cikti yakalanir (ekrana yine akar): crate atfi icin Running/test result
            # satirlari gerekir. ANSI renk kodlari ayiklanmadan once metinlestirilir.
            $CargoLines = $null
            & cargo @($job.Args) 2>&1 | Tee-Object -Variable CargoLines
            $code = $LASTEXITCODE
            $Sw.Stop()
            $sec = [math]::Round($Sw.Elapsed.TotalSeconds, 2)
            $Esc = [char]27
            $Clean = @($CargoLines | ForEach-Object { ("$_" -replace "$Esc\[[0-9;]*[A-Za-z]", '') })

            # Her test blogu: baslik satiri (Running ... / Doc-tests ...) + test result satiri.
            # Blok -> crate atfi yalnizca ikili dosya adi/Doc-tests adi hedeflerden biriyse yapilir;
            # ornegin tests/*.rs ikilisi hedef crate adini tasimaz, atfi belirsiz bloktur.
            $Blocks = @()
            $PendingCrate = $null
            $HasPending = $false
            foreach ($line in $Clean) {
                $Trimmed = $line.Trim()
                if ($Trimmed -match '^Running\s+.*\((.+)\)\s*$') {
                    $BinBase = Split-Path $Matches[1] -Leaf
                    $BinBase = ($BinBase -replace '\.exe$', '') -replace '-[0-9a-f]{16,}$', ''
                    $PendingCrate = if ($job.Plain -contains $BinBase) { $BinBase } else { $null }
                    $HasPending = $true
                } elseif ($Trimmed -match '^Doc-tests\s+(\S+)') {
                    $PendingCrate = if ($job.Plain -contains $Matches[1]) { $Matches[1] } else { $null }
                    $HasPending = $true
                } elseif ($HasPending -and $Trimmed -match '^test result:\s+(ok|FAILED)\.') {
                    $Blocks += [pscustomobject]@{ Crate = $PendingCrate; Ok = ($Matches[1] -eq 'ok') }
                    $PendingCrate = $null
                    $HasPending = $false
                }
            }

            $AmbiguousBlocks = @($Blocks | Where-Object { $null -eq $_.Crate })
            $AnyUnknown = $false
            foreach ($t in $job.Plain) {
                $Mine = @($Blocks | Where-Object { $_.Crate -eq $t })
                if ($code -eq 0) {
                    $status = 'GECTI'; $ok = $true
                } elseif (@($Mine | Where-Object { -not $_.Ok }).Count -gt 0) {
                    $status = 'KALDI'; $ok = $false
                } elseif ($Mine.Count -gt 0 -and $AmbiguousBlocks.Count -eq 0) {
                    $status = 'GECTI'; $ok = $true
                } else {
                    # Hic blogu yok (orn. derleme hatasi) ya da belirsiz blog var: uydurma.
                    $status = 'BILINMIYOR'; $ok = $false; $AnyUnknown = $true
                }
                $Results += [pscustomobject]@{ Target = $t; Seconds = $sec; Ok = $ok; Status = $status }
            }
            $MergedOk = ($code -eq 0)
            Write-Host "--- $($job.Name): $sec sn (birlesik duvar suresi), $(if ($MergedOk) { 'GECTI' } else { "KALDI (exit $code)" })"
            if ($AmbiguousBlocks.Count -gt 0 -or $AnyUnknown) {
                Write-Host 'Atif belirsiz blok(lar) var; cargo ozet satirlari aynen:'
                $Clean | Where-Object {
                    $_.Trim() -match '^(Running|Doc-tests|test result:)' -or $_.Trim() -match '^error(\[|:)'
                } | ForEach-Object { Write-Host $_ }
            }
        } elseif ($job.Python) {
            & python @($job.Python)
            $code = $LASTEXITCODE
            $Sw.Stop()
            $sec = [math]::Round($Sw.Elapsed.TotalSeconds, 2)
            $ok = ($code -eq 0)
            $Results += [pscustomobject]@{ Target = $job.Name; Seconds = $sec; Ok = $ok; Status = $(if ($ok) { 'GECTI' } else { 'KALDI' }) }
            Write-Host "--- $($job.Name): $sec sn, $(if ($ok) { 'GECTI' } else { "KALDI (exit $code)" })"
        } else {
            & cargo @($job.Args)
            $code = $LASTEXITCODE
            $Sw.Stop()
            $sec = [math]::Round($Sw.Elapsed.TotalSeconds, 2)
            $ok = ($code -eq 0)
            $Results += [pscustomobject]@{ Target = $job.Name; Seconds = $sec; Ok = $ok; Status = $(if ($ok) { 'GECTI' } else { 'KALDI' }) }
            Write-Host "--- $($job.Name): $sec sn, $(if ($ok) { 'GECTI' } else { "KALDI (exit $code)" })"
        }
    }

    $Total.Stop()
    $totalSec = [math]::Round($Total.Elapsed.TotalSeconds, 2)

    Write-Host ''
    Write-Host '=== OZET ==='
    $Results | ForEach-Object {
        $mark = if ($_.Status) { $_.Status } elseif ($_.Ok) { 'GECTI' } else { 'KALDI' }
        '{0,-14} {1,8} sn  {2}' -f $_.Target, $_.Seconds, $mark
    }
    if ($Merged -and $PlainTargets.Count -gt 0) {
        Write-Host 'Not: birlesik kosuda sure tek olcumdur; duz crate satirlarindaki sure ayni birlesik duvar suresidir.'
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
