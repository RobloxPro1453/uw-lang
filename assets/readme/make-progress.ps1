# UW ilerleme standardı v2 (docs/ILERLEME.md): yüzdeyi yalnız docs/ROADMAP.md belirler.
# Başlık = TEST EDİLMİŞ %, yanında İDDİA % (kutu işaretli ama testi yok).
# Kullanım: pwsh assets/readme/make-progress.ps1 [-Svg] [-Roadmap <yol>]
param([switch]$Svg, [string]$Out, [string]$Roadmap)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Out) { $Out = Join-Path $root 'assets/readme/progress.svg' }
if (-not $Roadmap) { $Roadmap = Join-Path $root 'docs/ROADMAP.md' }
$inv = [Globalization.CultureInfo]::InvariantCulture
$stops = New-Object System.Collections.ArrayList
$byId = @{}
$warn = @()
# Kapanan maddeler arşive taşınır (docs/arsiv/roadmap-*.md); kutuları aynı durağa sayılır. Arşivde yeni durak açılmaz.
$sources = @(@{path=$Roadmap; tag='r'; main=$true})
Get-ChildItem -Path (Join-Path $root 'docs/arsiv') -Filter 'roadmap-2026-12-*.md' -ErrorAction SilentlyContinue | Sort-Object Name |
  ForEach-Object { $sources += @{path=$_.FullName; tag=$_.BaseName; main=$false} }
foreach ($src in $sources) {
$lines = Get-Content -Encoding UTF8 $src.path
$cur = $null; $grp = $null
for ($i = 0; $i -lt $lines.Count; $i++) {
  $l = $lines[$i]
  if ($l -match '^## ') {
    $cur = $null; $grp = $null
    if ($l -cmatch '^## (?:\S+ )?([A-Z]\d?) — ') {
      $id = $Matches[1]
      if (-not $src.main) { if ($byId.ContainsKey($id)) { $cur = $byId[$id] }; continue }
      $found = $null
      for ($j = $i + 1; $j -le $i + 2 -and $j -lt $lines.Count; $j++) {
        if ($lines[$j] -match '<!-- ilerleme: ağırlık=([\d.]+) kapsam=(çekirdek|v1) -->') { $found = $Matches; break }
      }
      if ($found) {
        $cur = @{k=$id; w=[double]::Parse($found[1], $inv); core=($found[2] -eq 'çekirdek'); g=[ordered]@{}; claimed=0.0; tested=0.0}
        [void]$stops.Add($cur); $byId[$id] = $cur
      } else { $warn += "UYARI: '$id' durağının altında ilerleme satırı yok; hesaba girmedi" }
    }
    continue
  }
  if (-not $cur) { continue }
  if ($l -match '^- \[( |x)\] ') {
    $chk = ($Matches[1] -eq 'x')
    if ($l -cmatch '^- \[( |x)\] \*\*([A-Z]\d?\.\d+)([a-z]?)') { $key = $Matches[2] } else { $key = "$($src.tag)-satir$($i + 1)" }
    if (-not $cur.g.Contains($key)) { $cur.g[$key] = @{n=0; x=0; size=1.0; test=$false} }
    $grp = $cur.g[$key]
    $grp.n++; if ($chk) { $grp.x++ }
    if ($l -match '\[iş=([\d.]+)\]') { $sz = [double]::Parse($Matches[1], $inv); if ($sz -gt $grp.size) { $grp.size = $sz } }
    if ($l -match 'Test:|tests/|golden') { $grp.test = $true }
  } elseif ($grp) {
    if ($l -match '^- ' -or $l -match '^\S') { $grp = $null }
    elseif ($l -match 'Test:|tests/|golden') { $grp.test = $true }
  }
}
}
$unw = @()
foreach ($s in $stops) {
  $sum = 0.0; foreach ($g in $s.g.Values) { $sum += $g.size }
  $fin = 0
  foreach ($g in $s.g.Values) {
    $f = $g.x / $g.n; $u = $g.size / $sum
    $s.claimed += $u * $f
    if ($g.test) { $s.tested += $u * $f }
    if ($g.x -eq $g.n) { $fin++ }
  }
  $s.fin = $fin
  if ($s.g.Count -eq 0) { $unw += $s.k }
}
if ($unw) { $warn += "Not: madde listesi henüz yazılmamış duraklar (yazılmamış, %0): $($unw -join ', ')" }
function f($x) { return ([double]$x).ToString('0.#', $inv) }
function pct($x) { return ([double]$x).ToString('0.0', $inv) }
function agg($set, $prop) {
  $t = 0.0; $d = 0.0
  foreach ($s in $set) { $t += $s.w; $d += $s.w * $s[$prop] }
  if ($t -eq 0) { return 0.0 }; return 100 * $d / $t
}
$all = @($stops); $coreSet = @($stops | Where-Object { $_.core })
$v1T = agg $all 'tested'; $v1C = agg $all 'claimed'
$coT = agg $coreSet 'tested'; $coC = agg $coreSet 'claimed'
$wTot = 0.0; $wCov = 0.0
foreach ($s in $stops) { $wTot += $s.w; if ($s.g.Count -gt 0) { $wCov += $s.w } }
$cov = if ($wTot -gt 0) { 100 * $wCov / $wTot } else { 0 }
$pV1 = [math]::Round($v1T); $pCore = [math]::Round($coT); $pV1C = [math]::Round($v1C); $pCoreC = [math]::Round($coC)
$today = (Get-Date).ToString('d MMMM yyyy', $inv)
"Durak  Ağırlık  Biten/Toplam grup  Test%  İddia%"
foreach ($s in $stops) { "{0,-6} {1,7} {2,6}/{3,-6} {4,7} {5,7}{6}" -f $s.k, (f $s.w), $s.fin, $s.g.Count, (pct (100 * $s.tested)), (pct (100 * $s.claimed)), $(if ($s.core) { '  (çekirdek)' } else { '' }) }
$warn | ForEach-Object { $_ }
"v1 = %{0} (iddia %{1})   çekirdek = %{2} (iddia %{3})   kapsam: %{4} ağırlık maddeye dökülmüş" -f (pct $v1T), (pct $v1C), (pct $coT), (pct $coC), (pct $cov)
if (-not $Svg) { return }
foreach ($s in $stops) { $s.d = $s.tested }
$x0 = 56; $x1 = 1224; $gap = 4; $y = 236; $h = 40
$usable = ($x1 - $x0) - $gap * ($stops.Count - 1)
$sb = New-Object Text.StringBuilder
$x = $x0
$coreEnd = 0
foreach ($s in $stops) {
  $w = $usable * $s.w / $wTot
  $state = if ($s.d -ge 1) { 'done' } elseif ($s.d -gt 0) { 'active' } else { 'planned' }
  [void]$sb.AppendLine("  <rect x=`"$(f $x)`" y=`"$y`" width=`"$(f $w)`" height=`"$h`" rx=`"3`" class=`"seg`"/>")
  if ($s.d -gt 0) {
    $cls = if ($state -eq 'done') { 'fill-done' } else { 'fill-active' }
    [void]$sb.AppendLine("  <rect x=`"$(f $x)`" y=`"$y`" width=`"$(f ($w * $s.d))`" height=`"$h`" rx=`"3`" class=`"$cls`"/>")
  }
  $lc = if ($state -eq 'planned') { 'lab-muted' } else { 'lab' }
  [void]$sb.AppendLine("  <text x=`"$(f ($x + $w / 2))`" y=`"$($y + $h + 24)`" text-anchor=`"middle`" class=`"serif $lc`">$($s.k)</text>")
  $x += $w + $gap
  if ($s.core) { $coreEnd = $x - $gap }
}
$segs = $sb.ToString()
$nStops = $stops.Count
$midA = f (($x0 + $coreEnd) / 2); $midB = f (($coreEnd + $gap + $x1) / 2); $cs = f ($coreEnd + $gap); $ce = f $coreEnd

$svgText = @"
<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="420" viewBox="0 0 1280 420" role="img" aria-labelledby="t d">
  <title id="t">Road to UWLANG v1: about $pV1 percent tested ($pV1C claimed)</title>
  <desc id="d">$nStops roadmap stops, each drawn to the size of its estimated work; the filled part is the tested share (items checked off and backed by a test). Claimed, i.e. checked off: whole v1 $pV1C percent, core $pCoreC percent. Usable core language tested: about $pCore percent. Whole v1 tested: about $pV1 percent. Measured on $today.</desc>
  <style>
    .serif { font-family: "Iowan Old Style", "Palatino Linotype", Palatino, "Book Antiqua", Georgia, serif; }
    .ink { fill: #1f1a14; } .muted { fill: #6b5e4e; }
    .seg { fill: #e8dcc6; stroke: #cdbfa8; stroke-width: 1; }
    .fill-done { fill: #3e7b4f; } .fill-active { fill: #b8892b; }
    .lab { font-size: 15px; font-weight: 700; fill: #1f1a14; } .lab-muted { font-size: 15px; fill: #8a7b66; }
  </style>
  <rect width="1280" height="420" rx="16" fill="#f4e9d8"/>
  <rect x="8" y="8" width="1264" height="404" rx="11" fill="none" stroke="#cdbfa8" stroke-width="1"/>

  <text x="56" y="78" class="serif ink" font-size="32" font-weight="700">Road to v1</text>
  <text x="56" y="108" class="serif muted" font-size="16">Each stop is drawn to the size of its estimated work. The filled part is what is finished and tested (claimed: $pV1C% of v1).</text>

  <text x="1224" y="80" text-anchor="end" class="serif ink" font-size="44" font-weight="700">$pV1%</text>
  <text x="1224" y="104" text-anchor="end" class="serif muted" font-size="14">whole v1 tested</text>
  <text x="1040" y="80" text-anchor="end" class="serif ink" font-size="44" font-weight="700">$pCore%</text>
  <text x="1040" y="104" text-anchor="end" class="serif muted" font-size="14">core tested</text>

  <path d="M$x0 210 V202 H$ce V210" fill="none" stroke="#1f1a14" stroke-width="1.5"/>
  <text x="$midA" y="192" text-anchor="middle" class="serif ink" font-size="14">usable core language</text>
  <path d="M$cs 210 V202 H$x1 V210" fill="none" stroke="#8a7b66" stroke-width="1.5"/>
  <text x="$midB" y="192" text-anchor="middle" class="serif muted" font-size="14">reading Native, the full engine, tooling, the v1 gate</text>

$segs
  <line x1="56" y1="340" x2="1224" y2="340" stroke="#cdbfa8" stroke-width="1"/>
  <rect x="56" y="362" width="18" height="12" rx="2" class="fill-done"/>
  <text x="82" y="373" class="serif ink" font-size="14">done</text>
  <rect x="140" y="362" width="18" height="12" rx="2" class="fill-active"/>
  <text x="166" y="373" class="serif ink" font-size="14">in progress</text>
  <rect x="264" y="362" width="18" height="12" rx="2" class="seg"/>
  <text x="290" y="373" class="serif ink" font-size="14">planned</text>
  <text x="1224" y="373" text-anchor="end" class="serif muted" font-size="14">Measured $today from docs/ROADMAP.md</text>
</svg>
"@
[IO.File]::WriteAllText($Out, $svgText)
"grafik yazıldı: $Out"
