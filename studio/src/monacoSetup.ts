// Monaco bootstrap for UW Studio: worker wiring, the `uw` language
// (Monarch tokenizer with authentic UW v1 keywords), themes mirroring
// index.css tokens, and live UW IntelliSense (Completion, Hover, Document
// Symbols `Ctrl+Shift+O`, and `F12`/`Ctrl+Click` Go-to-Definition).

import * as monaco from "monaco-editor/esm/vs/editor/editor.api";
// Load Monaco's built-in editor UI contributions (Hover, Suggest, Parameter Hints,
// Find/Replace, Folding, Comment toggle, GoToSymbol, GoToError, Bracket Matching,
// Word Highlight, Snippets, and Codicons) without bundling unused TS/CSS/HTML workers.
import "monaco-editor/esm/vs/editor/editor.all.js";
import editorWorker from "monaco-editor/esm/vs/editor/editor.worker?worker";
import { api, inTauri, type WorkspaceSymbol } from "./api";

export const UW_LANG = "uw";

let ensured = false;

const KEYWORDS = [
  "fn",
  "inline",
  "if",
  "else",
  "for",
  "while",
  "return",
  "break",
  "continue",
  "var",
  "let",
  "const",
  "class",
  "event",
  "emit",
  "on",
  "when",
  "every",
  "wait",
  "until",
  "start",
  "after",
  "before",
  "attempt",
  "require",
  "import",
  "as",
  "new",
  "like",
  "override",
  "extend",
  "menu",
  "screen",
  "option",
  "talk",
  "reply",
  "max",
  "self",
  "of",
  "in",
  "and",
  "or",
  "not",
  "ms",
  "native",
  "migrate",
  "to",
  "true",
  "false",
  "none",
  "count",
  "any",
  "all",
  "sum",
  "min",
];

const BUILTIN_TYPES = ["number", "bool", "text", "pos", "list", "flow"];

const CONTROL_KEYWORDS = [
  "if",
  "else",
  "for",
  "while",
  "return",
  "break",
  "continue",
  "when",
  "on",
  "every",
  "wait",
  "until",
  "start",
  "emit",
  "attempt",
  "require",
  "and",
  "or",
  "not",
  "in",
];

const STD_MODULES: Array<{ label: string; detail: string }> = [
  { label: "std.math", detail: "Standart kütüphane — min, max, clamp, abs, floor, ceil, round, lerp, wrap" },
  { label: "std.list", detail: "Standart kütüphane — sum, max, min, sort_asc/desc, shuffle, apply, count_where, sum_by" },
  { label: "std.text", detail: "Standart kütüphane — join, fallback" },
  { label: "std.time", detail: "Standart kütüphane — now_hours, Timer, cooldown, deadline_hours/days, progress" },
  { label: "std.ui", detail: "Standart kütüphane — panel, bar, text_at, top_left/center/right, keep_alive" },
  { label: "std.geo", detail: "Standart kütüphane — dist_sq, in_circle, in_rect, point_in_poly, nearest_waypoint" },
  { label: "std.rand", detail: "Standart kütüphane — range, roll, chance, weighted, lcg_next, lcg_in_range" },
  { label: "std.curve", detail: "Standart kütüphane — remap, remap_clamped, smoothstep, ease_in/out/in_out, approach" },
  { label: "std.settings", detail: "Standart kütüphane — ModOption, make_toggle, make_slider (kalıcı mod ayarları)" },
  { label: "std.debug", detail: "Standart kütüphane — counter_inc/get/reset, assert_eq, assert_true, summary" },
];

const STD_SHORT_NAMES = new Set(STD_MODULES.map((m) => m.label.slice("std.".length)));

interface StdFnDoc {
  sig: string;
  summary: string;
  params?: string[];
  returns?: string;
  example?: string;
}

const STD_FN_DOCS: Record<string, StdFnDoc> = {
  "math.min": { sig: "fn math.min(a: number, b: number) -> number", summary: "İki sayıdan küçük olanı döndürür.", params: ["`a`, `b`: karşılaştırılacak sayılar"], returns: "İki değerden küçük olanı (`number`)", example: "let m = math.min(can, 100)" },
  "math.max": { sig: "fn math.max(a: number, b: number) -> number", summary: "İki sayıdan büyük olanı döndürür.", params: ["`a`, `b`: karşılaştırılacak sayılar"], returns: "İki değerden büyük olanı (`number`)", example: "let d = math.max(hasar, 1)" },
  "math.clamp": { sig: "fn math.clamp(x: number, lo: number, hi: number) -> number", summary: "Değeri `[lo, hi]` aralığına sıkıştırır.", params: ["`x`: giriş değeri", "`lo`: alt sınır", "`hi`: üst sınır"], returns: "`lo` ile `hi` arasında sınırlandırılmış değer (`number`)", example: "let oran = math.clamp(vergi, 0, 100)" },
  "math.abs": { sig: "fn math.abs(x: number) -> number", summary: "Sayının mutlak değerini (negatifse pozitif hâlini) döndürür.", params: ["`x`: giriş sayısı"], returns: "`|x|` (`number`)" },
  "math.floor": { sig: "fn math.floor(x: number) -> number", summary: "Ondalıklı sayıyı aşağı tam sayıya yuvarlar.", params: ["`x`: ondalıklı sayı"], returns: "Taban tam sayı (`number`)" },
  "math.ceil": { sig: "fn math.ceil(x: number) -> number", summary: "Ondalıklı sayıyı yukarı tam sayıya yuvarlar.", params: ["`x`: ondalıklı sayı"], returns: "Tavan tam sayı (`number`)" },
  "math.round": { sig: "fn math.round(x: number) -> number", summary: "Ondalıklı sayıyı en yakın tam sayıya yuvarlar.", params: ["`x`: ondalıklı sayı"], returns: "En yakın tam sayı (`number`)" },
  "math.lerp": { sig: "fn math.lerp(a: number, b: number, t: number) -> number", summary: "`a` ile `b` arasında `t` (`0..1`) oranında doğrusal ara değer hesaplar.", params: ["`a`: başlangıç değeri", "`b`: hedef değer", "`t`: geçiş oranı (`0.0`–`1.0`)"], returns: "Doğrusal ara değer (`number`)", example: "let hiz = math.lerp(4.0, 7.5, 0.5)" },
  "math.wrap": { sig: "fn math.wrap(x: number, lo: number, hi: number) -> number", summary: "Değeri `[lo, hi)` aralığında döngüsel olarak sarar (saat, açı vb.).", params: ["`x`: giriş değeri", "`lo`, `hi`: döngü sınırları"], returns: "`[lo, hi)` içinde sarılmış değer (`number`)" },
  "geo.dist_sq": { sig: "fn geo.dist_sq(ax: number, ay: number, bx: number, by: number) -> number", summary: "İki 2B nokta arasındaki Öklid mesafesinin karesini döndürür (karekök maliyeti olmadan hızlı mesafe karşılaştırması).", params: ["`ax`, `ay`: birinci nokta", "`bx`, `by`: ikinci nokta"], returns: "`(bx - ax)² + (by - ay)²` (`number`)", example: "if geo.dist_sq(p.x, p.y, -95, 26) <= 144 { /* 12 birim içi */ }" },
  "geo.in_circle": { sig: "fn geo.in_circle(px: number, py: number, cx: number, cy: number, r: number) -> bool", summary: "`(px, py)` noktasının `(cx, cy)` merkezli `r` yarıçaplı daire içinde olup olmadığını kontrol eder.", params: ["`px`, `py`: test edilecek nokta", "`cx`, `cy`: daire merkezi", "`r`: yarıçap (harita birimi)"], returns: "Nokta dairenin içindeyse veya sınırındaysa `true`", example: "if geo.in_circle(p.x, p.y, -95, 26, 12) {\n    // Praven civarında\n}" },
  "geo.in_rect": { sig: "fn geo.in_rect(px: number, py: number, x0: number, y0: number, x1: number, y1: number) -> bool", summary: "Noktanın `(x0, y0)`–`(x1, y1)` eksen hizalı dikdörtgen sınır kutusu içinde olup olmadığını döndürür.", params: ["`px`, `py`: test edilecek nokta", "`x0`, `y0`: sol-alt köşe", "`x1`, `y1`: sağ-üst köşe"], returns: "Dikdörtgen içindeyse `true`" },
  "geo.point_in_poly": { sig: "fn geo.point_in_poly(px: number, py: number, xs: list, ys: list, n: number) -> bool", summary: "Ray-casting algoritmasıyla `(px, py)` noktasının `n` köşeli çokgen (konveks veya konkav poligon) içinde olup olmadığını hesaplar. Harita Editörü'nün `lib/map_zones.uw` çıktıları bu fonksiyonu kullanır.", params: ["`px`, `py`: test edilecek 2B nokta (ör. parti konumu)", "`xs`, `ys`: köşe X ve Y koordinat listeleri", "`n`: poligonun köşe sayısı (`>= 3`)"], returns: "Nokta poligonun içindeyse `true`, dışındaysa `false` (`bool`)", example: "let pos = party.main_party.position\nif geo.point_in_poly(pos.x, pos.y, xs, ys, 5) {\n    // Bölge içinde\n}" },
  "geo.nearest_waypoint": { sig: "fn geo.nearest_waypoint(px: number, py: number, xs: list, ys: list, n: number) -> number", summary: "Bir rotadaki `n` duraktan `(px, py)` konumuna en yakın olanın indeksini döndürür.", params: ["`px`, `py`: mevcut konum", "`xs`, `ys`: durak koordinat listeleri", "`n`: toplam durak sayısı"], returns: "En yakın durağın `0..n-1` indeksi (`number`)" },
  "geo.next_waypoint": { sig: "fn geo.next_waypoint(idx: number, n: number, looping: bool) -> number", summary: "Bir sonraki devriye veya kervan durağının indeksini hesaplar.", params: ["`idx`: mevcut durak indeksi", "`n`: toplam durak sayısı", "`looping`: `true` ise son duraktan `0`'a sarar"], returns: "Sonraki durak indeksi (`number`)" },
  "ui.panel": { sig: "fn ui.panel(x: number, y: number, w: number, h: number, color: color, alpha: number) -> ui", summary: "Presentation ekranında konumlandırılmış yarı saydam dikdörtgen panel oluşturur.", params: ["`x`, `y`: sol-alt konum (0..1)", "`w`, `h`: genişlik ve yükseklik", "`color`: dolgu rengi (`#RRGGBB`)", "`alpha`: saydamlık (`0..255`)"], returns: "Oluşturulan `ui` katman tutamacı" },
  "ui.bar": { sig: "fn ui.bar(x: number, y: number, w: number, h: number, ratio: number, fill: color) -> ui", summary: "`0..1` arası oranla dolan ilerleme, can veya dayanıklılık çubuğu çizer.", params: ["`x`, `y`, `w`, `h`: ekran konumu ve boyutu", "`ratio`: doluluk oranı (`0.0`–`1.0`)", "`fill`: çubuk rengi"], returns: "Oluşturulan `ui` çubuk tutamacı" },
  "ui.text_at": { sig: "fn ui.text_at(x: number, y: number, msg: text, color: color) -> ui", summary: "Belirtilen ekran koordinatına metin etiketi yerleştirir.", params: ["`x`, `y`: ekran konumu", "`msg`: gösterilecek metin", "`color`: yazı rengi"], returns: "Oluşturulan `ui` metin tutamacı" },
  "ui.keep_alive": { sig: "fn ui.keep_alive(scr: presentation)", summary: "HUD ekranı aktif değilse (ve başka bir Native ekranı açık değilse) yeniden başlatır; `every frame` içinde kullanılır.", params: ["`scr`: canlı tutulacak `screen` (presentation) kimliği"] },
  "rand.range": { sig: "fn rand.range(lo: number, hi: number) -> number", summary: "`[lo, hi]` kapalı aralığında rastgele tam sayı üretir.", params: ["`lo`: en küçük değer", "`hi`: en büyük değer"], returns: "Rastgele tam sayı (`number`)" },
  "rand.chance": { sig: "fn rand.chance(pct: number) -> bool", summary: "Yüzde `pct` (`0..100`) olasılıkla `true` döndürür.", params: ["`pct`: gerçekleşme yüzdesi (`0`–`100`)"], returns: "Olasılık tutarsa `true` (`bool`)", example: "if rand.chance(25) {\n    // %25 şansla tetiklenir\n}" },
  "rand.roll": { sig: "fn rand.roll(sides: number) -> number", summary: "`1..sides` aralığında zar atar.", params: ["`sides`: zar yüz sayısı (ör. `6`, `20`, `100`)"], returns: "`1` ile `sides` arası sayı (`number`)" },
  "time.now_hours": { sig: "fn time.now_hours() -> number", summary: "Oyunun başlangıcından bu yana geçen toplam oyun saatini döndürür.", returns: "Geçen toplam oyun saati (`number`)" },
  "time.cooldown": { sig: "fn time.cooldown(last: number, duration: number) -> bool", summary: "`last` zamanından bu yana en az `duration` saat geçip geçmediğini kontrol eder.", params: ["`last`: son çalışma saati (`time.now_hours()`)", "`duration`: bekleme süresi (saat)"], returns: "Süre dolduysa `true` (`bool`)" },
  "time.deadline_hours": { sig: "fn time.deadline_hours(hours: number) -> number", summary: "Şimdiki oyun saatine `hours` ekleyerek hedef zaman damgası üretir.", params: ["`hours`: eklenecek oyun saati"], returns: "Hedef saat damgası (`number`)" },
  "time.deadline_days": { sig: "fn time.deadline_days(days: number) -> number", summary: "Şimdiki oyun saatine `days * 24` ekleyerek hedef zaman damgası üretir.", params: ["`days`: eklenecek oyun günü"], returns: "Hedef saat damgası (`number`)" },
  "curve.remap": { sig: "fn curve.remap(x: number, in_lo: number, in_hi: number, out_lo: number, out_hi: number) -> number", summary: "Bir aralıktaki değeri başka bir aralığa doğrusal ölçekler.", params: ["`x`: giriş değeri", "`in_lo`, `in_hi`: kaynak aralık", "`out_lo`, `out_hi`: hedef aralık"], returns: "Ölçeklenmiş değer (`number`)" },
  "curve.remap_clamped": { sig: "fn curve.remap_clamped(x: number, in_lo: number, in_hi: number, out_lo: number, out_hi: number) -> number", summary: "Değeri hedef aralığa ölçekler ve `[out_lo, out_hi]` dışına taşmasını engeller.", params: ["`x`: giriş değeri", "`in_lo`, `in_hi`: kaynak aralık", "`out_lo`, `out_hi`: hedef aralık"], returns: "Sınırlandırılmış ölçekli değer (`number`)" },
  "curve.smoothstep": { sig: "fn curve.smoothstep(edge0: number, edge1: number, x: number) -> number", summary: "`edge0`–`edge1` arasında yumuşak S-eğrisi (Hermite) geçiş değeri (`0..1`) üretir.", params: ["`edge0`, `edge1`: geçiş sınırları", "`x`: giriş değeri"], returns: "`0.0`–`1.0` arası yumuşatılmış oran (`number`)" },
  "curve.approach": { sig: "fn curve.approach(cur: number, target: number, step: number) -> number", summary: "`cur` değerini hedefe en fazla `step` kadar yaklaştırır; hedefi aşmaz.", params: ["`cur`: mevcut değer", "`target`: hedef değer", "`step`: tek adımda en fazla değişim"], returns: "Yeni değer (`number`)" },
  "list.sum": { sig: "fn list.sum(xs: list, n: number) -> number", summary: "Listenin ilk `n` elemanının toplamını döndürür.", params: ["`xs`: sayı listesi", "`n`: toplanacak eleman sayısı"], returns: "Elemanların toplamı (`number`)" },
  "list.max": { sig: "fn list.max(xs: list, n: number) -> number", summary: "Listenin ilk `n` elemanı arasındaki en büyük değeri döndürür.", params: ["`xs`: sayı listesi", "`n`: eleman sayısı"], returns: "En büyük eleman (`number`)" },
  "list.min": { sig: "fn list.min(xs: list, n: number) -> number", summary: "Listenin ilk `n` elemanı arasındaki en küçük değeri döndürür.", params: ["`xs`: sayı listesi", "`n`: eleman sayısı"], returns: "En küçük eleman (`number`)" },
  "list.sort_asc": { sig: "fn list.sort_asc(xs: list, n: number)", summary: "Listenin ilk `n` elemanını küçükten büyüğe yerinde (in-place) sıralar.", params: ["`xs`: sıralanacak liste", "`n`: eleman sayısı"] },
  "list.sort_desc": { sig: "fn list.sort_desc(xs: list, n: number)", summary: "Listenin ilk `n` elemanını büyükten küçüğe yerinde (in-place) sıralar.", params: ["`xs`: sıralanacak liste", "`n`: eleman sayısı"] },
  "list.shuffle": { sig: "fn list.shuffle(xs: list, n: number)", summary: "Listenin ilk `n` elemanını Fisher–Yates ile rastgele karıştırır.", params: ["`xs`: karıştırılacak liste", "`n`: eleman sayısı"] },
  "debug.assert_eq": { sig: "fn debug.assert_eq(got: number, expected: number, label: text)", summary: "Simülatör (`uw sim`) veya hata ayıklama sırasında beklenen değer eşitliğini doğrular.", params: ["`got`: elde edilen değer", "`expected`: beklenen değer", "`label`: tanı etiketi"] },
  "debug.assert_true": { sig: "fn debug.assert_true(cond: bool, label: text)", summary: "Koşulun doğru olduğunu doğrular; yanlışsa tanı kaydı düşer.", params: ["`cond`: beklenen koşul", "`label`: tanı etiketi"] },
};

const KIT_PREFIX_BY_KIND: Record<string, string> = {
  party: "p_",
  faction: "fac_",
  troop: "trp_",
  item: "itm_",
  menu: "mnu_",
  scene: "scn_",
  mesh: "mesh_",
  map_icon: "icon_",
  mission_template: "mt_",
  script: "script_",
  presentation: "prsnt_",
  scene_prop: "spr_",
  party_template: "pt_",
  quest: "qst_",
  sound: "snd_",
  anim: "anim_",
  skill: "skl_",
};

const UW_KEYWORD_DOCS: Record<string, { title: string; body: string; example?: string }> = {
  fn: { title: "Fonksiyon tanımı", body: "Yeniden kullanılabilir Warband betiği (script) tanımlar.", example: "fn bonus_ver(miktar: number) -> number {\n    return miktar * 2\n}" },
  inline: { title: "Satır içi fonksiyon", body: "Çağrıldığı yere doğrudan açılır; script çağrı maliyeti ve reg kopyalaması yapmaz.", example: "inline fn kare(x: number) -> number { return x * x }" },
  var: { title: "Kalıcı değişken / nesne alanı", body: "Kayıt dosyasında (save) saklanan global değişken veya oyun nesnesi (party/troop/agent) alanı tanımlar.", example: "var vergi_orani = 15\nvar party.refah: number = 50" },
  let: { title: "Yerel değişken", body: "Yalnızca içinde bulunduğu blokta geçerli geçici değişken tanımlar.", example: "let altin = player.gold" },
  const: { title: "Derleme zamanı sabiti", body: "Değeri değişmeyen sabit tanımlar; derlemede doğrudan sayıya/metne indirgenir.", example: "const KIRA = 250" },
  class: { title: "Kalıcı veri sınıfı", body: "Kayıt uyumlu sabit kapasiteli (`max N`) nesne/kayıt yapısı tanımlar.", example: "class Kervan max 32 {\n    altin = 0\n    hedef: party = none\n}" },
  new: { title: "Yeni oyun kaydı", body: "27 Warband tablosundan birine (`party`, `troop`, `item`, `faction`, `scene`, vb.) yeni kayıt ekler.", example: "new party.kuzey_hisari like town_1 {\n    name = \"Kuzey Hisarı\"\n    faction = faction.kingdom_4\n    initial_coordinates = (-40.0, 52.0)\n}" },
  like: { title: "Şablon miras alma", body: "Yeni kaydın yazılmayan tüm alanlarını seçilen Native kaydından kopyalar (`like town_1`, `like swadian_knight`)." },
  override: { title: "Native kaydını / betiğini ezme", body: "Native betik, menü, parti, birlik veya eşyayı güvenli biçimde değiştirir ya da `native()` ile sarmalar.", example: "override script.game_start {\n    native()\n    player.add_gold(500)\n}" },
  extend: { title: "Mevcut kaydı genişletme", body: "Var olan Native menüye, diyaloğa veya görev şablonuna yeni seçenek/tetik ekler." },
  event: { title: "Özel olay tanımı", body: "Mod içi abonelik (pub/sub) olayı tanımlar; `emit` ile tetiklenir, `on` ile dinlenir.", example: "event ticaret_bitti(kar: number)" },
  emit: { title: "Olay tetikleme", body: "Tanımlı `event` için tüm `on <olay>` dinleyicilerini çalıştırır.", example: "emit ticaret_bitti(120)" },
  on: { title: "Olay dinleyici", body: "Motor olayı (`on game.start`, `on mission.tick`, `on key.pressed(k)`) veya özel `event` dinler." },
  every: { title: "Periyodik zamanlayıcı", body: "Belirli oyun saati, günü veya saniye aralığında otomatik çalışan kural tanımlar.", example: "every 1 days {\n    vergi_topla()\n}" },
  when: { title: "Koşullu kural / filtre", body: "Bir dinleyicinin, menü seçeneğinin veya override bloğunun yalnızca koşul doğruyken çalışmasını sağlar." },
  after: { title: "Gecikmeli çalışma", body: "Belirtilen süre sonra tek seferlik kod bloğu çalıştırır.", example: "after 3 hours {\n    ui.message(\"Kervan ulaştı.\")\n}" },
  menu: { title: "Oyun menüsü", body: "Harita / kamp / şehir arayüzü için yeni `game_menu` tanımlar (`option` satırlarıyla)." },
  screen: { title: "Özel arayüz ekranı (Presentation)", body: "HUD, pencere veya özel görsel arayüz ekranı (`presentation`) tanımlar." },
  option: { title: "Menü seçeneği", body: "Bir `menu` bloğu içinde oyuncunun tıklayabileceği seçenek satırı ekler." },
  talk: { title: "Diyalog satırı (NPC)", body: "Bir karakterin konuşma durumunda söyleyeceği satırı tanımlar." },
  reply: { title: "Oyuncu diyalog cevabı", body: "Konuşmada oyuncunun seçebileceği yanıt satırını tanımlar." },
  import: { title: "Modül içe aktarma", body: "Standart kütüphaneyi (`import std.math`) veya proje modülünü (`import lib.map_zones`) içe aktarır." },
  ms: { title: "Ham Module System bloğu", body: "Gerektiğinde doğrudan Warband işlem adlarıyla kaçış bloğu açar." },
  native: { title: "Orijinal Native gövdesini çağır", body: "`override` içinde orijinal Native betiğini veya menü gövdesini çalıştırır." },
  attempt: { title: "Hata/başarısızlık bloğu", body: "`require` koşulu sağlanmazsa temiz biçimde çıkış yapan doğrulama bloğu." },
  require: { title: "Önkoşul kontrolü", body: "`attempt` bloğunda koşul yanlışsa bloğu güvenle sonlandırır." },
  number: { title: "Sayı türü (fixed-point)", body: "UW temel sayı türü (`×1000` sabit nokta ölçeklemesini derleyici otomatik yönetir; hem tam hem ondalıklı sayıları tutar).", example: "var oran: number = 1.25" },
  bool: { title: "Mantıksal tür", body: "`true` veya `false` değeri tutar; `if`, `when`, `require` koşullarında kullanılır.", example: "var aktif: bool = true" },
  text: { title: "Metin türü", body: "Yazmaç (`s0..s63`) ve kayıt yönetimi derleyici tarafından yapılan metin değeri; `{ifade}` yerleştirmesini destekler.", example: 'var baslik: text = "Kuzey Loncası"' },
  pos: { title: "3B Konum/Yön türü", body: "Warband `posN` 3B konum ve yönelim değeri (`p.x`, `p.y`, `p.z` alanlarıyla okunur ve yazılır).", example: "let p: pos = party.main_party.position" },
  list: { title: "Sabit kapasiteli liste türü", body: "Kayıt uyumlu slot tabanlı koleksiyon (`list<T, N>`). Elemanlara `xs[i]` ile erişilir; `import std.list` ile `sum`, `max`, `sort_asc`, `shuffle` gibi yardımcılar kullanılabilir.", example: "var xs: list<number, 16>\nxs[0] = 42" },
};

interface RecordFieldDoc {
  name: string;
  ty: string;
  summary: string;
  example: string;
  insertText: string;
}

const RECORD_FIELD_DOCS: Record<string, RecordFieldDoc[]> = {
  party: [
    { name: "name", ty: "text", summary: "Yerleşimin veya partinin haritada görünen adı.", example: 'name = "Kuzey Hisarı"', insertText: 'name = ""' },
    { name: "initial_coordinates", ty: "(x, y)", summary: "Haritadaki başlangıç koordinatı (Kalradya dünya birimi).", example: "initial_coordinates = (-65.43, 44.13)", insertText: "initial_coordinates = (0.0, 0.0)" },
    { name: "faction", ty: "ref:factions", summary: "Yerleşimin bağlı olduğu krallık veya grup (`faction.kingdom_1` .. `kingdom_6`, `commoners`, `outlaws`, `neutral`).", example: "faction = faction.kingdom_1", insertText: "faction = faction.kingdom_1" },
    { name: "icon", ty: "ref:map_icons", summary: "Haritada çizilecek 3B simge (`map_icon.town`, `castle_a`, `village_a`, `camp`, `town_snow`, `town_desert`).", example: "icon = map_icon.town", insertText: "icon = map_icon.town" },
    { name: "menu", ty: "ref:menus", summary: "Oyuncu bu yerleşime girdiğinde açılacak menü (`menu.town`, `menu.castle`, `menu.village`, özel menü veya `none`).", example: "menu = menu.town", insertText: "menu = menu.town" },
    { name: "flags", ty: "flags:pf_*", summary: "Parti davranış bayrakları (`pf_town`, `pf_castle`, `pf_village`, `pf_is_static`, `pf_always_visible`, `pf_label_large`).", example: "flags = [pf_town, pf_is_static, pf_always_visible]", insertText: "flags = [pf_is_static, pf_always_visible]" },
    { name: "party_template", ty: "ref:party_templates", summary: "Partinin türetildiği şablon (`pt_none` varsayılandır).", example: "party_template = party_template.none", insertText: "party_template = party_template.none" },
    { name: "ai_behavior", ty: "flags:ai_bhvr_*", summary: "Yapay zekâ hareket kipi (`ai_bhvr_hold`, `ai_bhvr_patrol_location`, `ai_bhvr_travel_to_party`).", example: "ai_behavior = ai_bhvr_hold", insertText: "ai_behavior = ai_bhvr_hold" },
    { name: "ai_target", ty: "ref:parties", summary: "Yapay zekânın takip veya devriye hedefi olan parti.", example: "ai_target = party.town_1", insertText: "ai_target = party.town_1" },
    { name: "courage", ty: "number (0..15)", summary: "Partinin savaş cesareti düzeyi (0-15).", example: "courage = 10", insertText: "courage = 10" },
    { name: "aggressiveness", ty: "number (0..15)", summary: "Partinin saldırganlık düzeyi (0-15).", example: "aggressiveness = 8", insertText: "aggressiveness = 8" },
    { name: "banditness", ty: "number (0..1)", summary: "Haydutluk bayrağı (1 = haydut grubu, 0 = normal).", example: "banditness = 0", insertText: "banditness = 0" },
    { name: "troops", ty: "list", summary: "Partinin başlangıç garnizonu / asker listesi.", example: "troops = [(troop.swadian_footman, 20, 0)]", insertText: "troops = []" },
  ],
  troop: [
    { name: "name", ty: "text", summary: "Birliğin tekil adı.", example: 'name = "Kuzey Muhafızı"', insertText: 'name = ""' },
    { name: "plural_name", ty: "text", summary: "Birliğin çoğul adı.", example: 'plural_name = "Kuzey Muhafızları"', insertText: 'plural_name = ""' },
    { name: "faction", ty: "ref:factions", summary: "Birliğin bağlı olduğu krallık/grup.", example: "faction = faction.kingdom_4", insertText: "faction = faction.kingdom_1" },
    { name: "level", ty: "number", summary: "Birlik seviyesi (asker maaşı ve tecrübe hesabını etkiler).", example: "level = 20", insertText: "level = 15" },
    { name: "strength", ty: "number", summary: "Güç (STR) niteliği.", example: "strength = 16", insertText: "strength = 12" },
    { name: "agility", ty: "number", summary: "Çeviklik (AGI) niteliği.", example: "agility = 14", insertText: "agility = 12" },
    { name: "intelligence", ty: "number", summary: "Zekâ (INT) niteliği.", example: "intelligence = 8", insertText: "intelligence = 8" },
    { name: "charisma", ty: "number", summary: "Karizma (CHA) niteliği.", example: "charisma = 8", insertText: "charisma = 8" },
    { name: "items", ty: "list", summary: "Birliğin kuşanabileceği eşyalar.", example: "items = [item.nordic_sword, item.mail_shirt]", insertText: "items = []" },
  ],
  item: [
    { name: "name", ty: "text", summary: "Eşyanın görünen adı.", example: 'name = "Çelik Kılıç"', insertText: 'name = ""' },
    { name: "price", ty: "number", summary: "Eşyanın temel dinar fiyatı.", example: "price = 850", insertText: "price = 500" },
    { name: "weight", ty: "number", summary: "Eşya ağırlığı (kg).", example: "weight = 2.5", insertText: "weight = 2.0" },
    { name: "abundance", ty: "number", summary: "Pazarlarda çıkma sıklığı (0-100).", example: "abundance = 60", insertText: "abundance = 80" },
    { name: "difficulty", ty: "number", summary: "Kullanmak için gereken güç/yetenek eşiği.", example: "difficulty = 10", insertText: "difficulty = 8" },
    { name: "head_armor", ty: "number", summary: "Kafa zırh değeri.", example: "head_armor = 42", insertText: "head_armor = 0" },
    { name: "body_armor", ty: "number", summary: "Gövde zırh değeri.", example: "body_armor = 48", insertText: "body_armor = 0" },
    { name: "leg_armor", ty: "number", summary: "Bacak zırh değeri.", example: "leg_armor = 18", insertText: "leg_armor = 0" },
    { name: "swing_damage", ty: "number", summary: "Savurma hasarı.", example: "swing_damage = 34", insertText: "swing_damage = 28" },
    { name: "thrust_damage", ty: "number", summary: "Saplama hasarı.", example: "thrust_damage = 26", insertText: "thrust_damage = 22" },
    { name: "speed", ty: "number", summary: "Saldırı hızı puanı.", example: "speed = 98", insertText: "speed = 95" },
    { name: "length", ty: "number", summary: "Silah erişim uzunluğu.", example: "length = 102", insertText: "length = 95" },
  ],
  faction: [
    { name: "name", ty: "text", summary: "Krallık veya grubun adı.", example: 'name = "Kuzey Birliği"', insertText: 'name = ""' },
    { name: "color", ty: "color", summary: "Harita ve sancak rengi (`0xRRGGBB`).", example: "color = 0x3366CC", insertText: "color = 0xCC9933" },
    { name: "flags", ty: "flags:ff_*", summary: "Krallık bayrakları (`ff_always_hide_label`, vb.).", example: "flags = []", insertText: "flags = []" },
  ],
  map_icon: [
    { name: "mesh_name", ty: "text (BRF mesh)", summary: "Haritada çizilecek 3B BRF modelinin adı (`map_town_a`, özel `.brf` mesh'i vb.).", example: 'mesh_name = "map_town_a"', insertText: 'mesh_name = "map_town_a"' },
    { name: "scale", ty: "number", summary: "Harita ikonunun 3B ölçek çarpanı (şehirler genelde `0.30`–`0.45`).", example: "scale = 0.35", insertText: "scale = 0.35" },
    { name: "map_icon_flags", ty: "flags:mcn_*", summary: "İkon davranış bayrakları (`mcn_no_shadow`, vb.).", example: "map_icon_flags = [mcn_no_shadow]", insertText: "map_icon_flags = []" },
    { name: "sound", ty: "ref:sounds", summary: "İkon hareket ederken çalınacak ses (sabit yapılarda `sound.none` veya `0`).", example: "sound = sound.none", insertText: "sound = 0" },
    { name: "offset_x", ty: "number", summary: "İkonun X ekseni kaydırma ofseti.", example: "offset_x = 0", insertText: "offset_x = 0" },
    { name: "offset_y", ty: "number", summary: "İkonun Y ekseni kaydırma ofseti.", example: "offset_y = 0", insertText: "offset_y = 0" },
    { name: "offset_z", ty: "number", summary: "İkonun Z (yükseklik) ofseti.", example: "offset_z = 0", insertText: "offset_z = 0" },
  ],
  scene: [
    { name: "scene_flags", ty: "flags:sf_*", summary: "Sahne özellikleri (`sf_indoors`, `sf_generate`, `sf_no_horses`, `sf_force_skybox`, `sf_muddy_water`).", example: "scene_flags = [sf_generate, sf_no_horses]", insertText: "scene_flags = [sf_generate]" },
    { name: "mesh_name", ty: "text (BRF mesh)", summary: "Kapalı mekân veya özel yapı sahnesinin ana 3B mesh adı (`none` ise açık arazi).", example: 'mesh_name = "bo_zendar_hall"', insertText: 'mesh_name = "none"' },
    { name: "body_name", ty: "text (collision)", summary: "Sahne çarpışma (collision) gövdesinin adı.", example: 'body_name = "bo_zendar_hall"', insertText: 'body_name = "none"' },
    { name: "terrain_code", ty: "text (0x...)", summary: "Warband arazi üreteci onaltılık tohum kodu.", example: 'terrain_code = "0x00000001300389800003a4ea000058340000637a0000399b"', insertText: 'terrain_code = "0x00000001300389800003a4ea000058340000637a0000399b"' },
    { name: "water_level", ty: "number", summary: "Sahnedeki su seviyesi yüksekliği (`-100` suyu kapatır).", example: "water_level = -100", insertText: "water_level = -100" },
    { name: "passages", ty: "list:text", summary: "Sahne içi kapı/geçitlerin bağlı olduğu menü/sahne geçiş listesi.", example: "passages = []", insertText: "passages = []" },
  ],
  menu: [
    { name: "text", ty: "text", summary: "Menü açıldığında ekranda gösterilecek anlatım metni.", example: 'text = "Kadim labirentin taş kapısındasın."', insertText: 'text = ""' },
    { name: "mesh_name", ty: "ref:meshes", summary: "Menü sol arka planında gösterilecek resim (`mesh.pic_camp`, `mesh.pic_castle1`, vb.).", example: "mesh_name = mesh.pic_camp", insertText: "mesh_name = mesh.pic_camp" },
    { name: "flags", ty: "flags:mnf_* + text_color", summary: "Menü bayrakları (`mnf.enable_hot_keys`, `mnf.scale_picture`) ve metin rengi (`text_color(#000000)`).", example: "flags = (mnf.enable_hot_keys, mnf.scale_picture, text_color(#000000))", insertText: "flags = (mnf.enable_hot_keys, mnf.scale_picture)" },
  ],
};

/** Walks upward from `lineNumber` to detect an enclosing `new <kind>.<id> { ... }`
 *  or `override <kind>.<id> { ... }` record block for context-aware fields. */
function enclosingRecordKind(model: monaco.editor.ITextModel, lineNumber: number): string | null {
  let depth = 0;
  for (let ln = lineNumber; ln >= Math.max(1, lineNumber - 80); ln--) {
    const line = model.getLineContent(ln);
    const cleaned = line.replace(/\/\/.*$/, "").replace(/"(?:\\.|[^"])*"/g, '""');
    for (let i = cleaned.length - 1; i >= 0; i--) {
      if (cleaned[i] === "}") depth += 1;
      else if (cleaned[i] === "{") depth -= 1;
    }
    if (depth < 0) {
      const m = cleaned.match(/^\s*(?:new|override|extend)\s+([a-z_]+)\.[a-z0-9_]+/i);
      if (m && m[1]) return m[1].toLowerCase();
      if (/^\s*menu\s+[a-z0-9_]+/i.test(cleaned)) return "menu";
      return null;
    }
  }
  return null;
}

function translateUses(raw: string): string {
  return raw
    .split(",")
    .map((p) => {
      const t = p.trim().toLowerCase();
      if (t === "value") return "Okuma";
      if (t === "set") return "Yazma";
      if (t === "action") return "Eylem";
      if (t === "condition") return "Koşul";
      return p.trim();
    })
    .join(" · ");
}

/** Transforms `uw explain --json` plain output into structured, IDE-grade Markdown blocks
 *  (signature block, clean Turkish description, metadata table, top refs, and motor trap callout). */
function formatExplainBlocks(raw: string): monaco.IMarkdownString[] {
  const lines = raw.replace(/\r\n/g, "\n").trim().split("\n");
  if (lines.length === 0) return [];
  const header = lines[0]!.trim();

  let what = "";
  let trName = "";
  let uses = "";
  let unit = "";
  let nativeOps = "";
  let definedAt = "";
  let usedBy = "";
  const descriptions: string[] = [];
  const traps: string[] = [];
  const topRefs: string[] = [];

  for (let i = 1; i < lines.length; i++) {
    const line = lines[i]!;
    const trimmed = line.trim();
    if (!trimmed || trimmed.startsWith("(uw explain") || trimmed.startsWith("…")) continue;

    const kv = line.match(/^\s{2}([a-zA-Z0-9_ ()-]+):\s*(.*)$/);
    if (kv && kv[1]) {
      const k = kv[1].trim().toLowerCase();
      const v = (kv[2] ?? "").trim();
      if (k === "what") what = v;
      else if (k === "tr") trName = v;
      else if (k === "uses") uses = v;
      else if (k === "unit" || k === "set unit") unit = unit ? `${unit} / ${v}` : v;
      else if (k === "native") nativeOps = v;
      else if (k === "defined") definedAt = v;
      else if (k === "used by") usedBy = v;
      else if (k === "trap") traps.push(v);
      else if (k.startsWith("kit note") || k === "kit" || k === "note") {
        const cleaned = v.replace(/^\(operation\)\s*/i, "").trim();
        if (cleaned && !descriptions.some((d) => d.toLowerCase() === cleaned.toLowerCase())) {
          descriptions.push(cleaned);
        }
      }
      continue;
    }

    if (/^\s{4}\S/.test(line) && topRefs.length < 3) {
      const firstToken = trimmed.split(/\s+/)[0];
      if (firstToken) topRefs.push(`\`${firstToken}\``);
    }
  }

  const blocks: monaco.IMarkdownString[] = [];
  const kindTag = what.replace(/\s*\(kit vocabulary\)/i, "").trim();
  const sigComment = trName ? `  // ${trName}` : kindTag ? `  // ${kindTag}` : "";
  blocks.push({ value: `\`\`\`uw\n${header}${sigComment}\n\`\`\`` });

  if (descriptions.length > 0) {
    blocks.push({ value: descriptions.slice(0, 3).join("\n\n") });
  }

  const metaRows: string[] = [];
  if (uses) metaRows.push(`**Erişim:** ${translateUses(uses)}`);
  if (unit) metaRows.push(`**Tür / Birim:** \`${unit}\``);
  if (nativeOps) {
    const formattedOps = nativeOps
      .split(",")
      .map((s) => `\`${s.trim()}\``)
      .join(", ");
    metaRows.push(`**Warband Motoru:** ${formattedOps}`);
  }
  if (definedAt) metaRows.push(`**Native Tanım:** \`${definedAt}\``);
  if (usedBy) {
    const refPreview = topRefs.length > 0 ? ` (${topRefs.join(", ")}…)` : "";
    metaRows.push(`**Kullanım:** ${usedBy}${refPreview}`);
  }
  if (metaRows.length > 0) {
    blocks.push({ value: metaRows.join("  \n") });
  }

  if (traps.length > 0) {
    blocks.push({
      value: traps.map((t) => `> **⚠ Motor Tuzağı:** ${t}`).join("\n\n"),
    });
  }

  return blocks;
}

/** Scans the current document upward for local `let` / `fn` parameter bindings so
 *  hovering local variables shows exact declaration context just like VS Code. */
function findLocalBinding(
  model: monaco.editor.ITextModel,
  lineNumber: number,
  ident: string,
): { decl: string; kindLabel: string; line: number } | null {
  const esc = ident.replace(/[.*+?^${}()|[\]\\]/g, "\\$&");
  const letRe = new RegExp(`^\\s*let\\s+(?:\\([^)]*\\b${esc}\\b[^)]*\\)|${esc}\\b).*$`);
  const fnRe = new RegExp(`^\\s*(?:inline\\s+)?fn\\s+[A-Za-z_][A-Za-z0-9_]*\\s*\\(([^)]*)\\)`);
  const onRe = new RegExp(`^\\s*on\\s+[A-Za-z0-9_.]+\\s*\\(([^)]*)\\)`);
  const forRe = new RegExp(`^\\s*for\\s+${esc}\\s+in\\s+(.+?)\\s*(?:where|\\{)`);

  for (let ln = lineNumber; ln >= Math.max(1, lineNumber - 140); ln--) {
    const raw = model.getLineContent(ln);
    const trimmed = raw.trim();
    if (letRe.test(raw)) {
      return { decl: trimmed, kindLabel: "Yerel değişken (`let`)", line: ln };
    }
    const fm = raw.match(forRe);
    if (fm) {
      return { decl: `for ${ident} in ${fm[1]!.trim()}`, kindLabel: "Döngü değişkeni (`for`)", line: ln };
    }
    const fnm = raw.match(fnRe);
    if (fnm && fnm[1]) {
      const paramHit = fnm[1]
        .split(",")
        .map((p) => p.trim())
        .find((p) => new RegExp(`^${esc}(?:\\s*[:=]|$)`).test(p));
      if (paramHit) {
        return { decl: `(parametre) ${paramHit}`, kindLabel: "Fonksiyon parametresi", line: ln };
      }
      if (ln < lineNumber) return null;
    }
    const onm = raw.match(onRe);
    if (onm && onm[1]) {
      const paramHit = onm[1]
        .split(",")
        .map((p) => p.trim())
        .find((p) => new RegExp(`^${esc}(?:\\s*[:=]|$)`).test(p));
      if (paramHit) {
        return { decl: `(olay değeri) ${paramHit}`, kindLabel: "Olay parametresi (`on`)", line: ln };
      }
      if (ln < lineNumber) return null;
    }
  }
  return null;
}

function symbolKindTurkish(kind: string): string {
  switch (kind) {
    case "fn": return "Fonksiyon";
    case "const": return "Sabit";
    case "var": return "Kalıcı Değişken";
    case "class": return "Veri Sınıfı";
    case "event": return "Özel Olay";
    case "record": return "Proje Kaydı";
    case "override": return "Native Ezme";
    case "menu": return "Oyun Menüsü";
    case "screen": return "Özel Ekran (Presentation)";
    default: return "Sembol";
  }
}

function workspaceSymbolHover(
  sym: WorkspaceSymbol,
  range: monaco.IRange,
): { range: monaco.IRange; contents: monaco.IMarkdownString[] } {
  const blocks: monaco.IMarkdownString[] = [{ value: `\`\`\`uw\n${sym.detail}\n\`\`\`` }];
  if (sym.doc) {
    blocks.push({ value: sym.doc });
  }
  const metaLines: string[] = [`**Tür:** ${symbolKindTurkish(sym.kind)}`];
  if (sym.meta) metaLines.push(`**Özet:** ${sym.meta}`);
  metaLines.push(`**Tanım:** \`${sym.file}:${sym.line}\`  ·  *F12 / Ctrl+Tık ile git*`);
  blocks.push({ value: metaLines.join("  \n") });
  return { range, contents: blocks };
}

function parseFnSignature(detail: string): { name: string; params: string[]; ret: string } | null {
  const m = detail.match(/^(?:inline\s+)?(?:fn|event)\s+([A-Za-z_][A-Za-z0-9_]*)\(([^)]*)\)(?:\s*->\s*(.+))?$/);
  if (!m || !m[1]) return null;
  const rawParams = (m[2] ?? "").trim();
  const params = rawParams ? rawParams.split(",").map((p) => p.trim()).filter(Boolean) : [];
  return { name: m[1], params, ret: (m[3] ?? "").trim() };
}

// ---------------------------------------------------------------------------
// Live UW IntelliSense cache (shared across all mounted EditorPanel instances)
// ---------------------------------------------------------------------------

interface AtlasCandidate {
  label: string;
  kind: string;
  detail: string;
  reference?: string;
  table?: string;
}

let activeWorkspaceRoot: string | null = null;
let atlasCandidatesPromise: Promise<AtlasCandidate[]> | null = null;
let atlasCandidatesCache: AtlasCandidate[] = [];
let workspaceSymbolsCache: WorkspaceSymbol[] = [];
let workspaceSymbolsRoot: string | null = null;
let workspaceSymbolsPromise: Promise<WorkspaceSymbol[]> | null = null;
const hoverCache = new Map<string, string | null>();
const MAX_HOVER_CACHE = 200;

export function setUwIntelligenceWorkspace(root: string | null): void {
  const norm = root ? root.replace(/\\/g, "/").replace(/\/+$/, "") : null;
  if (norm === activeWorkspaceRoot) return;
  activeWorkspaceRoot = norm;
  workspaceSymbolsCache = [];
  workspaceSymbolsRoot = null;
  workspaceSymbolsPromise = null;
  hoverCache.clear();
  if (norm && inTauri) {
    void loadWorkspaceSymbols(norm);
  }
}

export function invalidateUwSymbols(): void {
  workspaceSymbolsRoot = null;
  workspaceSymbolsPromise = null;
  if (activeWorkspaceRoot && inTauri) {
    void loadWorkspaceSymbols(activeWorkspaceRoot);
  }
}

function loadAtlasCandidates(): Promise<AtlasCandidate[]> {
  if (atlasCandidatesCache.length > 0) return Promise.resolve(atlasCandidatesCache);
  if (atlasCandidatesPromise) return atlasCandidatesPromise;
  if (!inTauri) return Promise.resolve([]);
  atlasCandidatesPromise = api
    .atlasWords()
    .then((raw) => {
      const parsed: AtlasCandidate[] = [];
      for (const line of raw.split(/\r?\n/)) {
        if (!line.trim()) continue;
        try {
          const obj = JSON.parse(line) as Partial<AtlasCandidate>;
          if (typeof obj.label === "string" && obj.label.length > 0) {
            parsed.push({
              label: obj.label,
              kind: typeof obj.kind === "string" ? obj.kind : "word",
              detail: typeof obj.detail === "string" ? obj.detail : "",
              reference: typeof obj.reference === "string" ? obj.reference : undefined,
              table: typeof obj.table === "string" ? obj.table : undefined,
            });
          }
        } catch {
          /* skip malformed NDJSON line */
        }
      }
      atlasCandidatesCache = parsed;
      return parsed;
    })
    .catch(() => {
      atlasCandidatesPromise = null;
      return [];
    });
  return atlasCandidatesPromise;
}

function loadWorkspaceSymbols(root: string): Promise<WorkspaceSymbol[]> {
  if (workspaceSymbolsRoot === root && workspaceSymbolsCache.length > 0) {
    return Promise.resolve(workspaceSymbolsCache);
  }
  if (workspaceSymbolsRoot === root && workspaceSymbolsPromise) {
    return workspaceSymbolsPromise;
  }
  if (!inTauri) return Promise.resolve([]);
  workspaceSymbolsRoot = root;
  workspaceSymbolsPromise = api
    .workspaceSymbols(root)
    .then((syms) => {
      if (workspaceSymbolsRoot === root) {
        workspaceSymbolsCache = syms;
      }
      return syms;
    })
    .catch(() => {
      if (workspaceSymbolsRoot === root) {
        workspaceSymbolsPromise = null;
      }
      return [];
    });
  return workspaceSymbolsPromise;
}

function dottedWordAt(
  model: monaco.editor.ITextModel,
  position: monaco.Position,
): { word: string; startCol: number; endCol: number } | null {
  const lineText = model.getLineContent(position.lineNumber);
  const idx = Math.min(Math.max(0, position.column - 1), lineText.length);
  const isWord = (c: string) => /[A-Za-z0-9_.$]/.test(c);
  let start = idx;
  while (start > 0 && isWord(lineText[start - 1]!)) start -= 1;
  let end = idx;
  while (end < lineText.length && isWord(lineText[end]!)) end += 1;
  while (start < end && lineText[start] === ".") start += 1;
  while (end > start && lineText[end - 1] === ".") end -= 1;
  if (start >= end) return null;
  return {
    word: lineText.slice(start, end),
    startCol: start + 1,
    endCol: end + 1,
  };
}

interface ModelImport {
  /** Dotted import path, e.g. `lib.map_zones` or `std.math`. */
  path: string;
  /** Name bound in this file: the `as` alias, else the last path part. */
  bound: string;
}

/** Reads the current document's `import a.b [as x]` lines (its module bindings). */
function parseModelImports(model: monaco.editor.ITextModel): ModelImport[] {
  const imports: ModelImport[] = [];
  const count = model.getLineCount();
  const re =
    /^\s*import\s+([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)(?:\s+as\s+([A-Za-z_][A-Za-z0-9_]*))?\b/;
  for (let ln = 1; ln <= count; ln++) {
    const line = model.getLineContent(ln).replace(/\/\/.*$/, "");
    const m = line.match(re);
    if (!m || !m[1]) continue;
    const path = m[1];
    const bound = m[2] ?? path.slice(path.lastIndexOf(".") + 1);
    imports.push({ path, bound });
  }
  return imports;
}

/** Resolves an `import a.b` path like the compiler: `a/b.uw` from the project
 *  root, then the older `features/a/b.uw` — nothing else (no file-name search). */
function resolveImportFile(dottedPath: string, syms: WorkspaceSymbol[]): string | null {
  if (!dottedPath || dottedPath === "std" || dottedPath.startsWith("std.")) return null;
  const rel = `${dottedPath.replace(/\./g, "/")}.uw`;
  const files = new Set(syms.map((s) => s.file));
  for (const candidate of [rel, `features/${rel}`]) {
    if (files.has(candidate)) return candidate;
  }
  return null;
}

function importBindingForPrefix(imports: ModelImport[], prefix: string): ModelImport | undefined {
  return imports.find((imp) => imp.bound === prefix);
}

/** Finds the declaration for a member referenced through an import binding:
 *  `x.FOO` only looks in the file `x` imports (never the whole project). */
function importedMemberSymbol(
  imports: ModelImport[],
  word: string,
  syms: WorkspaceSymbol[],
): { symbol: WorkspaceSymbol | null; matchedBinding: boolean } {
  const dot = word.indexOf(".");
  if (dot <= 0 || dot === word.length - 1) return { symbol: null, matchedBinding: false };
  const binding = importBindingForPrefix(imports, word.slice(0, dot));
  if (!binding) return { symbol: null, matchedBinding: false };
  const file = resolveImportFile(binding.path, syms);
  if (!file) return { symbol: null, matchedBinding: true };
  const member = word.slice(dot + 1);
  const symbol =
    syms.find((s) => s.file === file && (s.name === member || s.qualified === member)) ?? null;
  return { symbol, matchedBinding: true };
}

function completionKindForSymbol(s: WorkspaceSymbol): monaco.languages.CompletionItemKind {
  return s.kind === "fn"
    ? monaco.languages.CompletionItemKind.Function
    : s.kind === "const"
      ? monaco.languages.CompletionItemKind.Constant
      : s.kind === "class"
        ? monaco.languages.CompletionItemKind.Class
        : s.kind === "event"
          ? monaco.languages.CompletionItemKind.Event
          : s.kind === "record"
            ? monaco.languages.CompletionItemKind.Struct
            : monaco.languages.CompletionItemKind.Variable;
}

/** Resolves `F12` / `Ctrl+Click` Go-to-Definition for a `.uw` cursor position. */
export async function resolveUwDefinition(
  model: monaco.editor.ITextModel,
  position: monaco.Position,
  workspace: string | null,
): Promise<{ file: string; line: number; column: number } | null> {
  const hit = dottedWordAt(model, position);
  if (!hit || !workspace) return null;
  const ws = workspace.replace(/\\/g, "/").replace(/\/+$/, "");
  const rawLine = model.getLineContent(position.lineNumber);

  // 1. `import a.b` / `import a.b as x` → target file start (`a/b.uw`, else `features/a/b.uw`).
  const importLine = rawLine.match(
    /^\s*import\s+([A-Za-z_][A-Za-z0-9_]*(?:\.[A-Za-z_][A-Za-z0-9_]*)*)(?:\s+as\s+([A-Za-z_][A-Za-z0-9_]*))?/,
  );
  if (importLine && importLine[1]) {
    const importPath = importLine[1];
    const alias = importLine[2];
    if (hit.word === importPath || (alias && hit.word === alias)) {
      if (importPath === "std" || importPath.startsWith("std.")) return null;
      const syms = await loadWorkspaceSymbols(ws);
      const targetFile = resolveImportFile(importPath, syms);
      if (targetFile) {
        return { file: `${ws}/${targetFile}`, line: 1, column: 1 };
      }
    }
    return null;
  }

  const syms = await loadWorkspaceSymbols(ws);

  // 2. `x.FOO` where `x` is an import binding of the current file (`as` included).
  const imports = parseModelImports(model);
  const imported = importedMemberSymbol(imports, hit.word, syms);
  if (imported.matchedBinding) {
    const sym = imported.symbol;
    if (!sym) return null;
    return {
      file: `${ws}/${sym.file}`,
      line: sym.line,
      column: sym.column,
    };
  }

  // 3. Declared symbols (`kind.id` records/overrides via exact qualified name,
  //    or a bare declaration name); no whole-project tail search.
  const exact = hit.word.includes(".")
    ? syms.find((s) => s.qualified === hit.word)
    : syms.find((s) => s.name === hit.word);
  if (exact) {
    return {
      file: `${ws}/${exact.file}`,
      line: exact.line,
      column: exact.column,
    };
  }
  return null;
}

function registerUwLanguage(): void {
  const exists = monaco.languages
    .getLanguages()
    .some((l) => l.id === UW_LANG);
  if (exists) return;

  monaco.languages.register({
    id: UW_LANG,
    aliases: ["UW", "Universal Warband"],
    extensions: [".uw"],
  });

  // NOTE: this Monaco version's Monarch compiler rejects auxiliary word-list
  // entries inside `tokenizer` (it treats them as rule states and throws).
  // Bake the lists into regexes instead — deterministic and version-proof.
  const controlRe = new RegExp(`\\b(${CONTROL_KEYWORDS.join("|")})\\b`);
  const keywordRe = new RegExp(`\\b(${KEYWORDS.join("|")})\\b`);
  const builtinTypeRe = new RegExp(`\\b(${BUILTIN_TYPES.join("|")})\\b`);

  // The kit reference prefixes (`p_town_6`, `fac_kingdom_1`, `slot_troop_renown` is a
  // constant of another shape): the atlas tables' ref_tags (kit-meta atlas dump),
  // plus `slot_`/`ai_bhvr_`/`slto_` kit constant families. In decompiled (raw-dialect)
  // text almost every bare name is one of these — coloring them as constants is what
  // makes a dump readable instead of a wall of white.
  const CONSTANT_PREFIXES = [
    "anim", "fac", "icon", "itm", "mesh", "mnu", "mt", "p", "prsnt", "psys", "pt",
    "qst", "scn", "script", "skl", "snd", "spr", "str", "tableau", "track", "trp",
    "slot", "slto", "ai_bhvr",
  ];
  const constantRe = new RegExp(`\\b(${CONSTANT_PREFIXES.join("|")})_[a-z0-9_]+`);

  monaco.languages.setMonarchTokensProvider(UW_LANG, {
    defaultToken: "",
    tokenPostfix: "",
    tokenizer: {
      root: [
        // Comments first so comment markers inside strings/code win correctly.
        [/\/\/.*$/, "comment"],
        [/\/\*/, "comment", "@comment"],

        // Strings: UW strings may embed {s10}-style braces; escapes via \.
        [/"/, "string", "@string"],
        [/'/, "string", "@stringSingle"],

        // Numbers (hex, decimal, floats, exponents; underscores allowed).
        [/0x[0-9a-fA-F_]+/, "number"],
        [/\d[\d_]*(\.\d+)?([eE][+-]?\d+)?/, "number"],
        [/\.\d+/, "number"],

        // Raw-dialect shapes (decompile output): kit locals/globals, engine
        // registers, flag prefixes and kit constants — before the generic rules
        // below swallow them as plain identifiers/operators.
        [/:[A-Za-z_][A-Za-z0-9_]*/, "variable.local"],
        [/\$[A-Za-z_][A-Za-z0-9_]*/, "variable.global"],
        [/\b(reg\d+|s\d+|pos\d+)\b/, "register"],
        [/\b(neg|this_or_next)\|/, "keyword.control"],
        [constantRe, "constant"],

        // Keywords and builtin UW types before the function-call rule so `if (` stays a keyword.
        [controlRe, "keyword.control"],
        [keywordRe, "keyword"],
        [builtinTypeRe, "type"],

        // Capitalized identifiers are types in UW code.
        [/[A-Z][A-Za-z0-9_]*/, "type"],

        // Function-call names: identifier directly followed by '('.
        [/[A-Za-z_][A-Za-z0-9_]*(?=\()/, "function"],

        // Remaining identifiers are plain.
        [/[A-Za-z_][A-Za-z0-9_]*/, "identifier"],

        // Operators and delimiters.
        [/[=+\-*\/%<>!&|?:]+/, "operator"],
        [/[()[\]{}.,;]/, "delimiter"],
        [/\s+/, ""],
      ],
      comment: [
        [/[^\/*]+/, "comment"],
        [/\/\*/, "comment", "@push"],
        [/\*\//, "comment", "@pop"],
        [/[\/*]/, "comment"],
        [/\s+/, "comment"],
      ],
      string: [
        [/[^\\"]+/, "string"],
        [/\\./, "string.escape"],
        [/"/, "string", "@pop"],
      ],
      stringSingle: [
        [/[^\\']+/, "string"],
        [/\\./, "string.escape"],
        [/'/, "string", "@pop"],
      ],
    },
  });

  monaco.languages.setLanguageConfiguration(UW_LANG, {
    comments: {
      lineComment: "//",
      blockComment: ["/*", "*/"],
    },
    brackets: [
      ["{", "}"],
      ["[", "]"],
      ["(", ")"],
    ],
    autoClosingPairs: [
      { open: "{", close: "}" },
      { open: "[", close: "]" },
      { open: "(", close: ")" },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
    surroundingPairs: [
      { open: "{", close: "}" },
      { open: "[", close: "]" },
      { open: "(", close: ")" },
      { open: '"', close: '"' },
      { open: "'", close: "'" },
    ],
  });

  // Completion provider: Atlas vocabulary + UW v1 keywords + std.* + live workspace symbols.
  monaco.languages.registerCompletionItemProvider(UW_LANG, {
    triggerCharacters: ["."],
    provideCompletionItems: async (model, position) => {
      const linePrefix = model.getLineContent(position.lineNumber).slice(0, position.column - 1);
      const match = linePrefix.match(/[A-Za-z0-9_.$]+$/);
      const fragment = match ? match[0] : "";
      const startCol = position.column - fragment.length;
      const range: monaco.IRange = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: startCol,
        endColumn: position.column,
      };
      const fragLower = fragment.toLowerCase();
      const seen = new Set<string>();
      const suggestions: monaco.languages.CompletionItem[] = [];
      const push = (
        label: string,
        kind: monaco.languages.CompletionItemKind,
        detail: string,
        sortPrefix: string,
        insertText?: string,
        documentation?: string,
      ) => {
        if (seen.has(label)) return;
        if (fragLower && !label.toLowerCase().startsWith(fragLower)) return;
        seen.add(label);
        suggestions.push({
          label,
          kind,
          detail,
          documentation: documentation ? { value: documentation } : undefined,
          insertText: insertText ?? label,
          range,
          sortText: `${sortPrefix}_${label}`,
        });
      };

      // 0. Context-aware record fields inside `new <kind>.* { ... }` / `override <kind>.* { ... }`.
      const recKind = enclosingRecordKind(model, position.lineNumber);
      if (recKind && !fragment.includes(".") && RECORD_FIELD_DOCS[recKind]) {
        for (const f of RECORD_FIELD_DOCS[recKind]!) {
          push(
            f.name,
            monaco.languages.CompletionItemKind.Property,
            `${recKind}.${f.name}: ${f.ty}`,
            "00",
            f.insertText,
            `${f.summary}\n\n\`\`\`uw\n${f.example}\n\`\`\``,
          );
        }
      }

      // 1. Live workspace symbols (highest priority for user's own code).
      //    After `x.` where `x` is an import binding, only that module's file is
      //    offered, labeled with the binding (`as` alias included).
      const modelImports = parseModelImports(model);
      const dotIndex = fragment.indexOf(".");
      const activeImport =
        dotIndex > 0 ? importBindingForPrefix(modelImports, fragment.slice(0, dotIndex)) : undefined;
      if (activeImport) {
        if (activeImport.path.startsWith("std.")) {
          const stdPrefix = activeImport.path.slice("std.".length);
          for (const [key, doc] of Object.entries(STD_FN_DOCS)) {
            if (!key.startsWith(`${stdPrefix}.`)) continue;
            const member = key.slice(stdPrefix.length + 1);
            push(
              `${activeImport.bound}.${member}`,
              monaco.languages.CompletionItemKind.Function,
              doc.sig,
              "0",
              `${activeImport.bound}.${member}`,
              doc.summary,
            );
          }
        } else if (activeWorkspaceRoot) {
          const syms = await loadWorkspaceSymbols(activeWorkspaceRoot);
          const file = resolveImportFile(activeImport.path, syms);
          if (file) {
            for (const s of syms) {
              if (s.file !== file) continue;
              const k = completionKindForSymbol(s);
              push(
                `${activeImport.bound}.${s.name}`,
                k,
                `${s.detail} (${s.file}:${s.line})`,
                "0",
                `${activeImport.bound}.${s.name}`,
              );
            }
          }
        }
        return { suggestions };
      }

      if (activeWorkspaceRoot) {
        const syms = await loadWorkspaceSymbols(activeWorkspaceRoot);
        for (const s of syms) {
          const k = completionKindForSymbol(s);
          push(s.name, k, `${s.detail} (${s.file}:${s.line})`, "0");
          if (s.qualified !== s.name) {
            push(s.qualified, k, `${s.detail} (${s.file}:${s.line})`, "0");
          }
        }
      }
      for (const imp of modelImports) {
        push(imp.bound, monaco.languages.CompletionItemKind.Module, `import ${imp.path}`, "0");
      }

      // 2. Built-in `std.*` modules.
      for (const m of STD_MODULES) {
        push(m.label, monaco.languages.CompletionItemKind.Module, m.detail, "1");
      }

      // 3. UW v1 keywords & primitive types.
      for (const kw of KEYWORDS) {
        push(kw, monaco.languages.CompletionItemKind.Keyword, "UW anahtar kelime", "2");
      }
      for (const ty of BUILTIN_TYPES) {
        push(ty, monaco.languages.CompletionItemKind.TypeParameter, "UW temel tür", "2");
      }

      // 4. Atlas vocabulary (lazy-loaded once per session, capped to keep dropdown snappy).
      const atlas = await loadAtlasCandidates();
      for (const item of atlas) {
        if (suggestions.length >= 250) break;
        const k =
          item.kind === "word"
            ? monaco.languages.CompletionItemKind.Method
            : item.kind === "field"
              ? monaco.languages.CompletionItemKind.Field
              : item.kind === "keyword"
                ? monaco.languages.CompletionItemKind.Keyword
                : monaco.languages.CompletionItemKind.EnumMember;
        push(item.label, k, item.detail, "3");
        if (item.reference && suggestions.length < 250) {
          push(item.reference, k, item.detail, "3");
        }
      }

      return { suggestions };
    },
  });

  // Hover provider: record fields, workspace symbols, std.*, UW keywords, and `uw explain` docs & kit trap warnings.
  monaco.languages.registerHoverProvider(UW_LANG, {
    provideHover: async (model, position) => {
      const hit = dottedWordAt(model, position);
      if (!hit || hit.word.length < 2) return null;
      const range: monaco.IRange = {
        startLineNumber: position.lineNumber,
        endLineNumber: position.lineNumber,
        startColumn: hit.startCol,
        endColumn: hit.endCol,
      };

      // 1. Context-aware record field docs inside `new <kind>.* { ... }` / `override <kind>.* { ... }` / `menu <id> { ... }`.
      const recKind = enclosingRecordKind(model, position.lineNumber);
      if (recKind && !hit.word.includes(".")) {
        const fieldDoc = RECORD_FIELD_DOCS[recKind]?.find((f) => f.name === hit.word);
        if (fieldDoc) {
          return {
            range,
            contents: [
              { value: `\`\`\`uw\n${recKind}.${fieldDoc.name}: ${fieldDoc.ty}\n\`\`\`` },
              { value: fieldDoc.summary },
              { value: `**Örnek**\n\`\`\`uw\n${fieldDoc.example}\n\`\`\`` },
            ],
          };
        }
      }

      // 2. Built-in `std.*` function & module docs (e.g. `math.clamp`, `std.geo.in_circle`, `ui.bar`),
      //    including `import std.math as m` aliases.
      const modelImports = hit.word.includes(".") ? parseModelImports(model) : [];
      let normalizedStdKey = hit.word.startsWith("std.") ? hit.word.slice(4) : hit.word;
      if (!STD_FN_DOCS[normalizedStdKey] && hit.word.includes(".")) {
        const dot = hit.word.indexOf(".");
        const binding = importBindingForPrefix(modelImports, hit.word.slice(0, dot));
        if (binding && binding.path.startsWith("std.")) {
          normalizedStdKey = `${binding.path.slice(4)}.${hit.word.slice(dot + 1)}`;
        }
      }
      const stdFn = STD_FN_DOCS[normalizedStdKey];
      if (stdFn) {
        const blocks: monaco.IMarkdownString[] = [
          { value: `\`\`\`uw\n${stdFn.sig}\n\`\`\`` },
          { value: stdFn.summary },
        ];
        if (stdFn.params && stdFn.params.length > 0) {
          blocks.push({ value: `**Parametreler**\n${stdFn.params.map((p) => `- ${p}`).join("\n")}` });
        }
        if (stdFn.returns) {
          blocks.push({ value: `**Dönüş:** ${stdFn.returns}` });
        }
        if (stdFn.example) {
          blocks.push({ value: `**Örnek**\n\`\`\`uw\n${stdFn.example}\n\`\`\`` });
        }
        blocks.push({ value: `*Standart Kütüphane · \`std.${normalizedStdKey.split(".")[0]}\`*` });
        return { range, contents: blocks };
      }

      // 3. Declared workspace symbols (`fn`, `class`, `const`, `var`, `event`, `new`, `override`, `menu`, `screen`).
      //    `x.FOO` resolves `x` through this file's imports (`as` included) and
      //    looks only in that file; no whole-project tail search.
      if (activeWorkspaceRoot) {
        const syms = await loadWorkspaceSymbols(activeWorkspaceRoot);
        let sym: WorkspaceSymbol | null = null;
        if (hit.word.includes(".")) {
          const imported = importedMemberSymbol(modelImports, hit.word, syms);
          if (imported.matchedBinding) {
            if (imported.symbol) return workspaceSymbolHover(imported.symbol, range);
            return null;
          }
          sym = syms.find((s) => s.qualified === hit.word) ?? null;
        } else {
          sym = syms.find((s) => s.name === hit.word) ?? null;
        }
        if (sym) {
          return workspaceSymbolHover(sym, range);
        }
      }

      // 4. Local variables & function/loop parameters inside the active `.uw` file.
      if (!hit.word.includes(".") && !UW_KEYWORD_DOCS[hit.word]) {
        const localHit = findLocalBinding(model, position.lineNumber, hit.word);
        if (localHit) {
          return {
            range,
            contents: [
              { value: `\`\`\`uw\n${localHit.decl}\n\`\`\`` },
              { value: `**${localHit.kindLabel}**  ·  Satır \`${localHit.line}\`` },
            ],
          };
        }
      }

      // 5. Built-in `std.*` modules — only match bare short names (`list`, `text`, `geo`...)
      //    when explicitly qualified (`std.list`), in an `import` line, or before a member dot
      //    (`list.sum`), so type annotations like `: list<number, 5>` show the primitive type card.
      const lineStr = model.getLineContent(position.lineNumber);
      const isImportLine = /^\s*import\b/.test(lineStr);
      const charAfter = lineStr[hit.endCol - 1] ?? "";
      const isModuleContext =
        hit.word.startsWith("std.") || isImportLine || charAfter === ".";
      const stdHit = STD_MODULES.find(
        (m) =>
          m.label === hit.word ||
          (isModuleContext && m.label === `std.${hit.word}`),
      );
      if (stdHit) {
        const shortMod = stdHit.label.slice("std.".length);
        const fnsText = stdHit.detail.replace(/^Standart kütüphane\s*—\s*/i, "");
        return {
          range,
          contents: [
            { value: `\`\`\`uw\nimport ${stdHit.label}\n\`\`\`` },
            { value: `**Standart Kütüphane Modülü** — \`${stdHit.label}\`` },
            { value: `**İçerik:** ${fnsText}` },
            { value: `*Kullanım: \`import ${stdHit.label}\` ardından \`${shortMod}.<fonksiyon>(...)\`*` },
          ],
        };
      }

      // 6. Built-in UW v1 keywords & primitive types.
      const kwDoc = UW_KEYWORD_DOCS[hit.word];
      if (kwDoc) {
        const isBuiltinType = BUILTIN_TYPES.includes(hit.word);
        const header = isBuiltinType
          ? `type ${hit.word}  // ${kwDoc.title}`
          : `${hit.word}  // ${kwDoc.title}`;
        const parts: monaco.IMarkdownString[] = [
          { value: `\`\`\`uw\n${header}\n\`\`\`` },
          { value: kwDoc.body },
        ];
        if (kwDoc.example) {
          parts.push({ value: `**Örnek**\n\`\`\`uw\n${kwDoc.example}\n\`\`\`` });
        }
        parts.push({
          value: isBuiltinType
            ? "*Yerleşik Tür · UW v1*"
            : "*Dil Anahtar Kelimesi · UW v1*",
        });
        return { range, contents: parts };
      }

      // 7. Native kit / Atlas reference / `std.*` explanation via `uw explain --json`.
      if (!inTauri) return null;
      const queryCandidates: string[] = [hit.word];
      if (hit.word.includes(".")) {
        const parts = hit.word.split(".");
        const firstSeg = parts[0]!;
        const rest = parts.slice(1).join(".");
        if (STD_SHORT_NAMES.has(firstSeg)) {
          queryCandidates.push(`std.${hit.word}`);
        }
        const kitPrefix = KIT_PREFIX_BY_KIND[firstSeg];
        if (kitPrefix && rest) {
          queryCandidates.push(`${kitPrefix}${rest}`);
          queryCandidates.push(rest);
        }
      }
      for (const candidate of queryCandidates) {
        const cacheKey = `${activeWorkspaceRoot ?? ""}::${candidate}`;
        let explained: string | null;
        if (hoverCache.has(cacheKey)) {
          explained = hoverCache.get(cacheKey) ?? null;
        } else {
          try {
            explained = await api.explainWord(candidate, activeWorkspaceRoot);
          } catch {
            explained = null;
          }
          if (hoverCache.size >= MAX_HOVER_CACHE) {
            const oldest = hoverCache.keys().next().value;
            if (oldest !== undefined) hoverCache.delete(oldest);
          }
          hoverCache.set(cacheKey, explained);
        }
        if (explained && explained.trim()) {
          const blocks = formatExplainBlocks(explained);
          if (blocks.length > 0) {
            return { range, contents: blocks };
          }
        }
      }
      return null;
    },
  });

  // Native Monaco Definition Provider (enables Ctrl+Hover underline & preview for workspace symbols).
  monaco.languages.registerDefinitionProvider(UW_LANG, {
    provideDefinition: async (model, position) => {
      if (!activeWorkspaceRoot) return null;
      const target = await resolveUwDefinition(model, position, activeWorkspaceRoot);
      if (!target) return null;
      const uri = monaco.Uri.file(target.file);
      return {
        uri,
        range: {
          startLineNumber: target.line,
          startColumn: target.column,
          endLineNumber: target.line,
          endColumn: target.column + 1,
        },
      };
    },
  });

  // Signature Help Provider (live parameter hints when typing `my_fn(` or `emit my_event(`).
  monaco.languages.registerSignatureHelpProvider(UW_LANG, {
    signatureHelpTriggerCharacters: ["(", ","],
    signatureHelpRetriggerCharacters: [","],
    provideSignatureHelp: async (model, position) => {
      const prefix = model.getLineContent(position.lineNumber).slice(0, position.column - 1);
      // Walk backward to find the nearest unmatched `(`.
      let depth = 0;
      let commaCount = 0;
      let openIdx = -1;
      for (let i = prefix.length - 1; i >= 0; i--) {
        const ch = prefix[i]!;
        if (ch === ")") depth += 1;
        else if (ch === "(") {
          if (depth === 0) {
            openIdx = i;
            break;
          }
          depth -= 1;
        } else if (ch === "," && depth === 0) {
          commaCount += 1;
        }
      }
      if (openIdx <= 0) return null;
      const beforeOpen = prefix.slice(0, openIdx).trimEnd();
      const identMatch = beforeOpen.match(/([A-Za-z_][A-Za-z0-9_.]*)$/);
      if (!identMatch || !identMatch[1]) return null;
      const callName = identMatch[1];
      const modelImports = parseModelImports(model);
      let stdKey = callName.startsWith("std.") ? callName.slice(4) : callName;
      if (!STD_FN_DOCS[stdKey] && callName.includes(".")) {
        const dot = callName.indexOf(".");
        const binding = importBindingForPrefix(modelImports, callName.slice(0, dot));
        if (binding && binding.path.startsWith("std.")) {
          stdKey = `${binding.path.slice(4)}.${callName.slice(dot + 1)}`;
        }
      }
      const stdHit = STD_FN_DOCS[stdKey];
      if (stdHit) {
        const parsed = parseFnSignature(stdHit.sig.replace(/^fn\s+[A-Za-z0-9_]+\./, "fn "));
        if (parsed) {
          return {
            value: {
              activeSignature: 0,
              activeParameter: Math.min(commaCount, Math.max(0, parsed.params.length - 1)),
              signatures: [
                {
                  label: stdHit.sig,
                  documentation: stdHit.summary,
                  parameters: parsed.params.map((p, idx) => ({
                    label: p,
                    documentation: stdHit.params?.[idx],
                  })),
                },
              ],
            },
            dispose: () => {},
          };
        }
      }

      if (!activeWorkspaceRoot) return null;
      const syms = await loadWorkspaceSymbols(activeWorkspaceRoot);
      let sym: WorkspaceSymbol | null = null;
      if (callName.includes(".")) {
        const dot = callName.indexOf(".");
        const binding = importBindingForPrefix(modelImports, callName.slice(0, dot));
        if (binding) {
          const file = resolveImportFile(binding.path, syms);
          if (file) {
            const member = callName.slice(dot + 1);
            sym =
              syms.find(
                (s) =>
                  (s.kind === "fn" || s.kind === "event") &&
                  s.file === file &&
                  (s.name === member || s.qualified === member),
              ) ?? null;
          }
        } else {
          sym =
            syms.find((s) => (s.kind === "fn" || s.kind === "event") && s.qualified === callName) ??
            null;
        }
      } else {
        sym =
          syms.find((s) => (s.kind === "fn" || s.kind === "event") && s.name === callName) ?? null;
      }
      if (!sym) return null;
      const parsed = parseFnSignature(sym.detail);
      if (!parsed) return null;

      return {
        value: {
          activeSignature: 0,
          activeParameter: Math.min(commaCount, Math.max(0, parsed.params.length - 1)),
          signatures: [
            {
              label: sym.detail,
              documentation: sym.doc ? `${sym.doc}\n\nTanım: ${sym.file}:${sym.line}` : `Tanım: ${sym.file}:${sym.line}`,
              parameters: parsed.params.map((p) => ({ label: p })),
            },
          ],
        },
        dispose: () => {},
      };
    },
  });

  // Document symbol provider (`Ctrl+Shift+O` outline for top-level UW items).
  monaco.languages.registerDocumentSymbolProvider(UW_LANG, {
    provideDocumentSymbols: (model) => {
      const symbols: monaco.languages.DocumentSymbol[] = [];
      const count = model.getLineCount();
      const patterns: Array<{
        re: RegExp;
        kind: monaco.languages.SymbolKind;
        detail: string;
      }> = [
        { re: /^\s*(?:inline\s+)?fn\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Function, detail: "fn" },
        { re: /^\s*class\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Class, detail: "class" },
        { re: /^\s*const\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Constant, detail: "const" },
        { re: /^\s*var\s+([A-Za-z_][A-Za-z0-9_.]*)/, kind: monaco.languages.SymbolKind.Variable, detail: "var" },
        { re: /^\s*event\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Event, detail: "event" },
        { re: /^\s*new\s+([A-Za-z_][A-Za-z0-9_.]*(?:\s+[A-Za-z_][A-Za-z0-9_]*)?)/, kind: monaco.languages.SymbolKind.Struct, detail: "new" },
        { re: /^\s*override\s+([A-Za-z_][A-Za-z0-9_.\[\]]*)/, kind: monaco.languages.SymbolKind.Method, detail: "override" },
        { re: /^\s*(?:menu|screen)\s+([A-Za-z_][A-Za-z0-9_]*)/, kind: monaco.languages.SymbolKind.Namespace, detail: "ui" },
        { re: /^\s*on\s+([A-Za-z_][A-Za-z0-9_.]*)/, kind: monaco.languages.SymbolKind.Event, detail: "on" },
      ];
      for (let ln = 1; ln <= count; ln++) {
        const line = model.getLineContent(ln);
        for (const p of patterns) {
          const m = line.match(p.re);
          if (m && m[1]) {
            const name = m[1].trim();
            const range: monaco.IRange = {
              startLineNumber: ln,
              startColumn: 1,
              endLineNumber: ln,
              endColumn: line.length + 1,
            };
            symbols.push({
              name,
              detail: p.detail,
              kind: p.kind,
              tags: [],
              range,
              selectionRange: range,
            });
            break;
          }
        }
      }
      return symbols;
    },
  });
}

function defineThemes(): void {
  // Dark+ values from index.css (--syn-* dark tokens), hex without '#'.
  monaco.editor.defineTheme("uw-dark", {
    base: "vs-dark",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "569CD6" },
      { token: "keyword.control", foreground: "C586C0" },
      { token: "type", foreground: "4EC9B0" },
      { token: "function", foreground: "DCDCAA" },
      { token: "identifier.function", foreground: "DCDCAA" },
      { token: "string", foreground: "CE9178" },
      { token: "string.escape", foreground: "CE9178" },
      { token: "number", foreground: "B5CEA8" },
      { token: "variable.local", foreground: "E8A33D" },
      { token: "variable.global", foreground: "4FC1FF" },
      { token: "register", foreground: "C586C0" },
      { token: "constant", foreground: "4EC9B0" },
      { token: "comment", foreground: "6A9955", fontStyle: "italic" },
      { token: "identifier", foreground: "CCCCCC" },
      { token: "operator", foreground: "CCCCCC" },
      { token: "delimiter", foreground: "CCCCCC" },
    ],
    colors: {
      "editor.background": "#1E1E1E",
      "editor.foreground": "#C6C6C6",
      "editor.lineHighlightBackground": "#242424",
      "editor.selectionBackground": "#2B4663",
      "editorCursor.foreground": "#EBEBEB",
      "editorLineNumber.foreground": "#5C5C5C",
      "editorLineNumber.activeForeground": "#C6C6C6",
      "editorIndentGuide.background1": "#2C2C2C",
      "editorIndentGuide.activeBackground1": "#404040",
      "editorWhitespace.foreground": "#2C2C2C",
      "editorWidget.background": "#242424",
      "editorWidget.border": "#3A3A3A",
      "editorHoverWidget.background": "#252526",
      "editorHoverWidget.border": "#454545",
      "editorHoverWidget.foreground": "#CCCCCC",
      "editorSuggestWidget.background": "#252526",
      "editorSuggestWidget.border": "#454545",
      "editorSuggestWidget.selectedBackground": "#094771",
    },
  });

  // Light values from index.css [data-theme="light"] (--syn-* light tokens).
  monaco.editor.defineTheme("uw-light", {
    base: "vs",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "0000FF" },
      { token: "keyword.control", foreground: "AF00DB" },
      { token: "type", foreground: "267F99" },
      { token: "function", foreground: "795E26" },
      { token: "identifier.function", foreground: "795E26" },
      { token: "string", foreground: "A31515" },
      { token: "string.escape", foreground: "A31515" },
      { token: "number", foreground: "098658" },
      { token: "variable.local", foreground: "9A5B00" },
      { token: "variable.global", foreground: "0066CC" },
      { token: "register", foreground: "7B2CBF" },
      { token: "constant", foreground: "267F99" },
      { token: "comment", foreground: "008000", fontStyle: "italic" },
      { token: "identifier", foreground: "3B3B3B" },
      { token: "operator", foreground: "3B3B3B" },
      { token: "delimiter", foreground: "3B3B3B" },
    ],
    colors: {
      "editor.background": "#FFFFFF",
      "editor.foreground": "#3B3B3B",
      "editor.lineHighlightBackground": "#F2F2F2",
      "editor.selectionBackground": "#ADD6FF",
      "editorCursor.foreground": "#3B3B3B",
      "editorLineNumber.foreground": "#8A8A8A",
      "editorLineNumber.activeForeground": "#3B3B3B",
      "editorIndentGuide.background1": "#D6D6D6",
      "editorIndentGuide.activeBackground1": "#BDBDBD",
      "editorWhitespace.foreground": "#C8C8C8",
      "editorWidget.background": "#FFFFFF",
      "editorWidget.border": "#CECECE",
      "editorHoverWidget.background": "#F8F8F8",
      "editorHoverWidget.border": "#C8C8C8",
      "editorHoverWidget.foreground": "#333333",
      "editorSuggestWidget.background": "#FFFFFF",
      "editorSuggestWidget.border": "#C8C8C8",
      "editorSuggestWidget.selectedBackground": "#D6EBFF",
    },
  });

  // Warband Klasik: warm Calradian ledger parchment & iron-gall ink.
  monaco.editor.defineTheme("uw-warband", {
    base: "vs",
    inherit: true,
    rules: [
      { token: "keyword", foreground: "1E436E", fontStyle: "bold" },
      { token: "keyword.control", foreground: "7A261D", fontStyle: "bold" },
      { token: "type", foreground: "2B5E5E" },
      { token: "function", foreground: "6B4A1B" },
      { token: "identifier.function", foreground: "6B4A1B" },
      { token: "string", foreground: "8F261E" },
      { token: "string.escape", foreground: "8F261E" },
      { token: "number", foreground: "855110" },
      { token: "variable.local", foreground: "7A4B0E" },
      { token: "variable.global", foreground: "1E436E" },
      { token: "register", foreground: "6E2E5A" },
      { token: "constant", foreground: "2B5E5E" },
      { token: "comment", foreground: "456B41", fontStyle: "italic" },
      { token: "identifier", foreground: "2B2014" },
      { token: "operator", foreground: "4A3B28" },
      { token: "delimiter", foreground: "4A3B28" },
    ],
    colors: {
      "editor.background": "#F8F3E6",
      "editor.foreground": "#2B2014",
      "editor.lineHighlightBackground": "#EFE6D2",
      "editor.selectionBackground": "#D9C39A",
      "editorCursor.foreground": "#7A261D",
      "editorLineNumber.foreground": "#8C7A60",
      "editorLineNumber.activeForeground": "#342719",
      "editorIndentGuide.background1": "#DDD1B8",
      "editorIndentGuide.activeBackground1": "#B8A582",
      "editorWhitespace.foreground": "#CFC1A3",
      "editorWidget.background": "#EFE7D5",
      "editorWidget.border": "#8F7C5E",
      "editorHoverWidget.background": "#EFE7D5",
      "editorHoverWidget.border": "#8F7C5E",
      "editorHoverWidget.foreground": "#2B2014",
      "editorSuggestWidget.background": "#F4ECD9",
      "editorSuggestWidget.border": "#8F7C5E",
      "editorSuggestWidget.selectedBackground": "#D9C39A",
    },
  });
}

/** Idempotent Monaco setup: worker, `uw` language and themes. Safe to call
 *  from every editor mount (including React StrictMode double mounts). */
export function ensureMonaco(): void {
  if (ensured) return;

  (self as unknown as { MonacoEnvironment: unknown }).MonacoEnvironment = {
    getWorker: () => new editorWorker(),
  };

  try {
    registerUwLanguage();
  } catch (e) {
    // Editor must still open (plain text) if Monarch registration ever fails.
    console.error("uw dili kaydedilemedi, düz metin modunda devam:", e);
  }
  try {
    defineThemes();
  } catch (e) {
    // A theme failure must not take the whole editor down with it (the
    // caller falls back to a Monaco built-in theme name), and `ensured`
    // must stay false so a later mount can retry instead of being stuck
    // with no themes registered for the app's lifetime.
    console.error("Monaco temaları tanımlanamadı, varsayılan temayla devam:", e);
    return;
  }
  ensured = true;
}
