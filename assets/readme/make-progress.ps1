# Generates assets/readme/progress.svg. Stop widths follow the session estimates in docs/ROADMAP.md;
# the filled part of each stop is its share of checked roadmap items (2026-12-05).
param([string]$Out)
$stops = @(
  @{k='S';  w=1.5; d=0.50},
  @{k='A0'; w=3;   d=1.00},
  @{k='A';  w=4.5; d=0.20},
  @{k='B0'; w=4;   d=0.33},
  @{k='B';  w=7;   d=0.27},
  @{k='C';  w=6;   d=0.08},
  @{k='E';  w=11;  d=0},
  @{k='D';  w=8;   d=0},
  @{k='F';  w=7;   d=0},
  @{k='G';  w=9;   d=0},
  @{k='H';  w=7;   d=0},
  @{k='I';  w=8;   d=0},
  @{k='J';  w=4.5; d=0},
  @{k='K';  w=4.5; d=0},
  @{k='L';  w=5.5; d=0},
  @{k='M';  w=5.5; d=0},
  @{k='N';  w=4.5; d=0},
  @{k='O';  w=3;   d=0}
)
$inv = [Globalization.CultureInfo]::InvariantCulture
function f($x) { return ([double]$x).ToString('0.#', $inv) }
$total = ($stops | ForEach-Object { $_.w } | Measure-Object -Sum).Sum
$done = ($stops | ForEach-Object { $_.w * $_.d } | Measure-Object -Sum).Sum
$coreKeys = 'S','A0','A','B0','B','C','E','D'
$coreTotal = ($stops | Where-Object { $coreKeys -contains $_.k } | ForEach-Object { $_.w } | Measure-Object -Sum).Sum
$coreDone = ($stops | Where-Object { $coreKeys -contains $_.k } | ForEach-Object { $_.w * $_.d } | Measure-Object -Sum).Sum
$pV1 = [math]::Round(100 * $done / $total)
$pCore = [math]::Round(100 * $coreDone / $coreTotal)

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
  if ($s.k -eq 'D') { $coreEnd = $x - $gap }
}
$segs = $sb.ToString()

$svg = @"
<svg xmlns="http://www.w3.org/2000/svg" width="1280" height="420" viewBox="0 0 1280 420" role="img" aria-labelledby="t d">
  <title id="t">Road to UWLANG v1: about $pV1 percent done</title>
  <desc id="d">Eighteen roadmap stops from S to O, each drawn to the size of its estimated work. Stop A0 is done, S, A and B are in progress, the rest are planned. Usable core language (stops S to D): about $pCore percent. Whole v1: about $pV1 percent. Measured on 5 December 2026.</desc>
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
  <text x="1040" y="104" text-anchor="end" class="serif muted" font-size="14">usable core (S to D)</text>

  <path d="M$x0 210 V202 H$(f $coreEnd) V210" fill="none" stroke="#1f1a14" stroke-width="1.5"/>
  <text x="$(f (($x0 + $coreEnd) / 2))" y="192" text-anchor="middle" class="serif ink" font-size="14">usable core language</text>
  <path d="M$(f ($coreEnd + $gap)) 210 V202 H$x1 V210" fill="none" stroke="#8a7b66" stroke-width="1.5"/>
  <text x="$(f (($coreEnd + $gap + $x1) / 2))" y="192" text-anchor="middle" class="serif muted" font-size="14">reading Native, the full engine, tooling, the v1 gate</text>

$segs
  <line x1="56" y1="340" x2="1224" y2="340" stroke="#cdbfa8" stroke-width="1"/>
  <rect x="56" y="362" width="18" height="12" rx="2" class="fill-done"/>
  <text x="82" y="373" class="serif ink" font-size="14">done</text>
  <rect x="140" y="362" width="18" height="12" rx="2" class="fill-active"/>
  <text x="166" y="373" class="serif ink" font-size="14">in progress</text>
  <rect x="264" y="362" width="18" height="12" rx="2" class="seg"/>
  <text x="290" y="373" class="serif ink" font-size="14">planned</text>
  <text x="1224" y="373" text-anchor="end" class="serif muted" font-size="14">Measured 5 December 2026 from docs/ROADMAP.md</text>
</svg>
"@
[IO.File]::WriteAllText($Out, $svg)
"v1=$pV1 core=$pCore total=$total done=$done"
