# UW ilerleme standardı (docs/ILERLEME.md): yüzdeyi yalnız docs/ROADMAP.md belirler, yapay zekâ değil.
#  - Durak = "## <ID> — başlık" + hemen altındaki "<!-- ilerleme: ağırlık=W kapsam=çekirdek|v1 -->" satırı.
#  - Durağın dolu payı = o durağın "- [x]" maddeleri / tüm "- [ ]"+"- [x]" maddeleri.
#  - v1 % = Σ(ağırlık × pay) / Σ ağırlık (bütün işaretli duraklar); çekirdek % = aynı hesap yalnız kapsam=çekirdek.
# Kullanım: pwsh assets/readme/make-progress.ps1            (yalnız tabloyu yazar)
#           pwsh assets/readme/make-progress.ps1 -Svg       (README grafiğini de yeniler)
param([switch]$Svg, [string]$Out)
[Console]::OutputEncoding = [Text.Encoding]::UTF8
$root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if (-not $Out) { $Out = Join-Path $root 'assets/readme/progress.svg' }
$lines = Get-Content -Encoding UTF8 (Join-Path $root 'docs/ROADMAP.md')
$stops = New-Object System.Collections.ArrayList
$cur = $null; $warn = @()
for ($i = 0; $i -lt $lines.Count; $i++) {
  $l = $lines[$i]
  if ($l -match '^## ') {
    $cur = $null
    if ($l -match '^## (?:\S+ )?([A-Z]\d?) — ') {
      $id = $Matches[1]
      $next = if ($i + 1 -lt $lines.Count) { $lines[$i + 1] } else { '' }
      if ($next -match 'ilerleme: ağırlık=([\d.]+) kapsam=(\S+)') {
        $cur = @{k=$id; w=[double]::Parse($Matches[1], [Globalization.CultureInfo]::InvariantCulture); core=($Matches[2] -eq 'çekirdek'); n=0; x=0; d=0}
        [void]$stops.Add($cur)
      } else { $warn += "UYARI: '$id' durağının altında ilerleme satırı yok; hesaba girmedi" }
    }
    continue
  }
  if ($cur -and $l -match '^- \[( |x)\] ') { $cur.n++; if ($Matches[1] -eq 'x') { $cur.x++ } }
}
foreach ($s in $stops) { $s.d = if ($s.n -gt 0) { $s.x / $s.n } else { 0 }; }
$empty = ($stops | Where-Object { $_.n -eq 0 } | ForEach-Object { $_.k }) -join ', '
if ($empty) { $warn += "Not: madde listesi henüz yazılmamış duraklar (%0 sayılır, ağırlıkları toplamda): $empty" }
$inv = [Globalization.CultureInfo]::InvariantCulture
function f($x) { return ([double]$x).ToString('0.#', $inv) }
$total = ($stops | ForEach-Object { $_.w } | Measure-Object -Sum).Sum
$done = ($stops | ForEach-Object { $_.w * $_.d } | Measure-Object -Sum).Sum
$coreTotal = ($stops | Where-Object { $_.core } | ForEach-Object { $_.w } | Measure-Object -Sum).Sum
$coreDone = ($stops | Where-Object { $_.core } | ForEach-Object { $_.w * $_.d } | Measure-Object -Sum).Sum
$v1 = 100 * $done / $total; $co = 100 * $coreDone / $coreTotal
$pV1 = [math]::Round($v1); $pCore = [math]::Round($co)
$today = (Get-Date).ToString('d MMMM yyyy', $inv)
"Durak  Ağırlık  Biten/Toplam  Dolu"
foreach ($s in $stops) { "{0,-6} {1,7} {2,6}/{3,-6} {4,5:P0}{5}" -f $s.k, (f $s.w), $s.x, $s.n, $s.d, $(if ($s.core) { '  (çekirdek)' } else { '' }) }
$warn | ForEach-Object { $_ }
"v1 = %{0}   çekirdek = %{1}   ({2})" -f $v1.ToString('0.0', $inv), $co.ToString('0.0', $inv), $today
if (-not $Svg) { return }
$x0 = 56; $x1 = 1224; $gap = 4; $y = 236; $h = 40
$usable = ($x1 - $x0) - $gap * ($stops.Count - 1)
$sb = New-Object Text.StringBuilder
$x = $x0
$coreEnd = 0
foreach ($s in $stops) {
  $w = $usable * $s.w / $total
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
  <title id="t">Road to UWLANG v1: about $pV1 percent done</title>
  <desc id="d">$nStops roadmap stops, each drawn to the size of its estimated work; the filled part is the share of checked items. Usable core language: about $pCore percent. Whole v1: about $pV1 percent. Measured on $today.</desc>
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
  <text x="56" y="108" class="serif muted" font-size="16">Each stop is drawn to the size of its estimated work. The filled part is what is finished.</text>

  <text x="1224" y="80" text-anchor="end" class="serif ink" font-size="44" font-weight="700">$pV1%</text>
  <text x="1224" y="104" text-anchor="end" class="serif muted" font-size="14">whole v1</text>
  <text x="1040" y="80" text-anchor="end" class="serif ink" font-size="44" font-weight="700">$pCore%</text>
  <text x="1040" y="104" text-anchor="end" class="serif muted" font-size="14">usable core</text>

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
