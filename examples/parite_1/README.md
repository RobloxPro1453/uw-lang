# parite_1 — Diplomacy temsilî sistem kit-derleme testi (O0.2, SAL-E16)

ROADMAP O0.2'nin ilk parite dilimi: 17 açık kaynak moddan biri olan
**Diplomacy**'nin temsilî sistemleri (menü + slot + tetik + sunum + diyalog)
saf UW ile yeniden yazılıp kit derlemesiyle sınanır. Taban:
`examples/c8_dip` emsali (birebir gövdeler) + Diplomacy override golden
bilgisi (`crates/uw_core/tests/golden/c8_diplomacy_overrides`); bu dilimde
eklenen tek yeni sistem `features/dialog.uw`'dir.

## Derleme

```
uw build examples/parite_1
uw check examples/parite_1   # kit'siz hızlı kapı
```

**Güncel ağaç durumu (2026-12-10 oturumu):** `uw check` temiz ("ok: no
errors", 5 dosya). `uw build` ise kit aşamasına hiç gelemeden aşağıdaki
**G1** şema hatasında duruyor — bu, parite_1'in kaynaklarından değil,
aynı ağaçta süren SAL-C14 şema tiplemesinden kaynaklanıyor (kanıtlar G1'de).
G1 çözülünce aynı komut kit derlemesini tamamlamalıdır; c8_dip emsalinin
birebir aynı üç feature dosyası G1'in tiplemesinden **önce** (aynı oturumda)
temiz kit-derlendi: "built 32 files", overrides listesiyle.

Kısmi derleme artefaktı (`flows.lock`/`slots.lock`) bu yüzden dizinde
tutul-muyor; başarılı ilk derlemede araç onları yazar.

## Kapsama haritası (O0.2 temsilî kümesi)

| Sistem | Dosya | Diplomacy kaynağı (11-diplado) | Mekanizma |
|---|---|---|---|
| menü | `features/deny_terms.uw` | `module_game_menus.py:19458-19468`, `module_scripts.py:30685-30704` | `deny_terms` menüsü + bildirim kuyruğu |
| tetik | `features/deny_terms.uw` | `module_simple_triggers.py:176-197` | saatlik pop (`every 1 hour`) — bkz. G6 |
| slot | `features/deny_terms.uw` | kuyruk slot dizileri | `class NoticeQueue` (3×16 liste) |
| menü+sunum | `features/alliance.uw` | `module_game_menus.py:19157-19181`, `1929x` tableau | `alliance_offer`/`alliance_declared` + tableau mesh — bkz. G2 |
| slot | `features/alliance.uw` | `module_scripts.py:59290-59404`, sabitler `212-220,253` | antlaşma slotları 120/140, 80 gün |
| betik override | `features/diplomacy.uw` | `module_scripts.py:53578-53619`, `29364-29535`, `65002-65118`, `65226-65270` | 2 `override script.*` + standing/translate çifti |
| diyalog | `features/dialog.uw` | `module_dialogs.py:1484-1521` (`##diplomacy` işaretli) | `reply drunk_response ->` + `talk dplmc_drunk_attempt_placate ->` (2 satır) |

Satır hesabı (O0.2 ölçütü "UW satırı MS satırından az"): UW kod satırları
(yalnız kod, yorumlar hariç) main 6 + deny 53 + alliance 94 + diplomacy 211
+ dialog 11 = **375**; MS karşılık aralıkları toplamı ≈ **642**
(53 + 150 + 401 + 38). Oran ≈ 0,58.

## STOP raporu — boşluklar

Her madde: ne yapılamıyor, kanıtı, bu dilimde ne yapıldığı. Derleyiciye
dokunulmadı; hiçbiri bu dilimde "düzeltme" sayılmaz.

### G1 — BLOKLAYICI (ağaç durumu): dialogs şeması `text` tipi reddediliyor

- Hata (birebir): `error: field 'starting_dialog_state': type 'text' is not
  supported (allowed: 'raw', 'ref:<table>', 'flags:<prefix>', 'bits', 'list:<type>')`
- Kanıt: `kit-meta/records/dialogs.toml`'da `starting_dialog_state` alanı
  taban commit `6db0324`'te `ty = "raw"` iken bu ağaçta SAL-C14 tiplemesiyle
  `ty = "text"` olmuş (dosya mtime 2026-12-10 18:22). Aynı oturumda, bu
  değişlikten **önce**, birebir aynı üç feature dosyasını içeren
  `examples/c8_dip` temiz kit-derlendi; değişiklikten **sonra** birebir
  kopyalar `examples/parite_1` altında da aynı hatada duruyor. Yani hata
  parite_1 kaynaklarına değil şema tiplemesine ait; sahibi şema şeridi.
- Etki: `uw build` kit aşamasına ulaşamıyor; `uw check` temiz. Çözülme
  koşulu: şema sahibi `text` tipini ya kabul ettirir ya da alanı kabul
  edilen bir tipe çeker. O gün bu dizin değişmeden yeniden derlenmeli.

### G2 — Rakamla başlayan malzeme adı (`tableau_2_factions_mesh`)

`alliance_declared` menüsünün tableau mesh'i yazılamıyor: UW adı rakamla
başlayamaz; tırnaklı kit kimliği de ölçekli metin olarak iniyor (bkz.
`features/alliance.uw` başlığı). Banner çizimi eksik; menü/metin/slot eksiksiz.

### G3 — Metin deliklerinde isim-bağlantısı (name-link) yok

MS `str_store_faction_name_link` ile bağlantılı faction adları yazar; UW
metin deliklerinde `{f.name_link}` biçimi yok, düz ad kullanılıyor
(`features/diplomacy.uw`, `features/alliance.uw` başlıkları).

### G4 — Betik reg0/reg1 sözleşmesi ham `ms { }` ister

Durum betiğinin reg0/reg1 cevapları ve checklist açıklayıcısı ham kaçışla
okunup yazılıyor; `script.*` çağrısı tek değer verir, override gövdesinde
düz yazmaç yazımı yok. Çeviri çifti UW tuple'ı döndürüyor (MS reg çifti
yerine). Ayrıca `$players_kingdom` atamaları ölçeklenmeden ham `ms { }`
ile yapılıyor (`features/diplomacy.uw` başlığı).

### G5 — Tür yinelemesinde alt-aralık yok

MS `kingdoms_begin..kingdoms_end` aralığını gezer; UW `for f in faction`
bütün tabloyu gezer. `sfs.active` guard'ı korunuyor, aralık guard'ı yok
(alliance share-wars + diplomacy kuyruk döngüleri).

### G6 — Sıfır aralıklı tetik yok; kuyruk yazımı tipli ve sınırlı

Pop tetiği MS'de aralık 0 (her kare); UW'de saatlik dispatcher — bildirim
1 saate kadar bekleyebilir. Kuyruk var1/var2'si yalnız `faction` tipli
(MS tipsiz slotlar); kapasite 16'da dolunca bildirim düşüyor (MS sınırsız
tarama).

### G7 — Savaş bildirimi kuyruğa eklenmiyor (start-war override)

`script_add_notification_menu` Diplomacy'ye özgü; kit menüsü MS
globallerini okur, UW pop'u feature globallerini yazar. Stale ad
göstermemek için enqueue bilinçli olarak atlandı (`features/diplomacy.uw`
başlığı). Alliance yolundaki enqueue çalışıyor (feature globallerini aynalar).

### G8 — Diyalog: koşul içi yan etki + `auto_proceed` + cheat satırı

MS başarı satırının koşulu `call_script deactivate_tavern_attackers` içerir
(koşul değerlendirilirken koşar); UW'de bu, seçilen satırın sonucunda koşar
— gözlenebilir sonuç aynı, zamanlama farklı. MS başarısız satırı koşulsuz
`auto_proceed`; UW tamamlayıcı `when` ile söylüyor (biri her zaman konuşur).
$cheat_mode debug satırı (beceri/zar baskısı) atlandı: koşul-içi baskı
UW sonucunda yazılamaz (`features/dialog.uw` başlığı).

### G9 — Kapsam dışı Diplomacy diyalogları (bu dilimde yok)

Şansölye diyalogları (`dplmc_chancellor_*`, `module_dialogs.py:5323+`):
`repeat_for_troops` ile lord seçimi, `reg4?she:he` zamir hilesi, kültürel
terim betikleri (sreg'e yazma) ister — bugünün UW'siyle dürüst karşılığı
yok. Lord haberleri/sohbet ekleri de bu dilimin dışında.

## K maddeleri (derleyici/dil adayları)

| # | Aday | Çözeceği boşluk |
|---|---|---|
| K1 | Kayıt şemasında `text` alan desteği (ya da `starting_dialog_state` için `ref:dialogs`) | G1 — şema şeridinin kararı; parite_1 bunun deneme alanı |
| K2 | Rakamla başlayan kayıt adları için ham kimlik yazımı (material vb.) | G2 |
| K3 | Metin deliklerinde name-link biçimi (`{f.name_link}`) | G3 |
| K4 | Override betiklerinde reg yazımı / tuple sonuç sözleşmesi (`override script.x -> (...)`) | G4 |
| K5 | Tür yinelemesinde alt-aralık biçimi | G5 |
| K6 | Kuyruk slotları için çok-tipli/variant liste; sınırsız kuyruk deseni | G6 |
| K7 | `every 0 hours` (karelik) tetik biçimi | G6 |
| K8 | Diyalog koşulunda yan etki / `auto` yedek satır bildirimi | G8 |
| K9 | Diyalogda `repeat_for_troops` lord seçimi + zamir/kültürel-terim yazıcıları | G9 |

## Notlar

- `features/deny_terms.uw`, `features/alliance.uw`, `features/diplomacy.uw`
  gövdeleri `examples/c8_dip`'ten birebir kopyadır (başlık paragraflarına
  parite notu eklendi); golden ikizleri
  `crates/uw_core/tests/golden/c8_diplomacy_overrides/input.uw` vb.'dir.
- `features/dialog.uw` bu dilimin yeni yazımıdır; `uw check` ile aynı
  oturumda doğrulandı ("ok: no errors").
- Oyunda sınama (CHECKUP): G1 çözülüp derleme yeşil olunca sarhoşla
  özür sahnesi + ilk saatte ret/itiraf bildirimleri 2 dakikalık denemedir.
