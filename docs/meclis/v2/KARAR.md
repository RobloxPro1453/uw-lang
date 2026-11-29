# Büyük Meclis 2. aşama — karar belgesi (2026-11-29)

> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Derleyiciye mekanik kelime yok; motor kelimeleri
> kitten; sıfır tavan; hem Native üstü hem sıfırdan. Bu meclis bu çizgiyi bir kez daha sınadı ve sağlamlaştırdı.

**Ürünler:** dil şartnamesi `DIL_V1.md` · yapım kitabı `docs/ROADMAP.md` · sınav programları `SINAVLAR.md` · eski denetim
`ESKI_DENETIM.md` · sahibine özet `SABAH.md`. Çalışma kâğıtları `calisma/` (gündem, kanıt E1, koltuklar E2, çapraz sorgu
E3, çatışma tablosu `CATISMA.md`, masalar E4, durak grupları E5, denetim E6, oylar E7). Tasarım ve tempo: `TASARIM.md`.

## 1. Nasıl çalışıldı

| Evre | Ne | Kim | Çıktı |
|---|---|---|---|
| 0 | Gündem: 14 tema, 6 büyük soru | başkan (Opus) | `calisma/GUNDEM.md` |
| 1 | Kanıt dalgası: yalnız dosyadan, dosya:satır | 9 Sonnet (14 tema) | `calisma/E1/` 10 dosya |
| 2 | Kör öneriler: 8 koltuk birbirini görmeden | 8 Opus | `calisma/E2/1..8` |
| 3 | Çapraz sorgu: itiraz + kabul + sentez | 4 Opus (koltuk 1→2,3 · 4→5,1 · 6→7,8 · 3→4,6) | `calisma/E3/`, `CATISMA.md` |
| 4 | Uzlaşma masaları | 3 Opus (M1 `wait`, M3 ezme, M4 tür/bellek); M2 ve M5 başkan | `calisma/E4/` |
| 5 | Durak masaları | 5 Sonnet (A0+A · B0+B+C · E+D · F–I · J–O) | `calisma/E5/` → `docs/ROADMAP.md` |
| 6 | Karşı sınav ve denetim | 1 Opus sınav yazarı, 1 Sonnet denetçi | `SINAVLAR.md`, `calisma/E6/` |
| 7 | Oy ve yazım | 8 koltuk sesi (tek ajan), başkan | bu belge, SABAH, kararnameler |

Koltuklar: 1 dil mimarı · 2 derleyici mühendisi · 3 motor uzmanı · 4 sıfırdan dönüşüm modcusu · 5 Native üstü küçük mod
yazan sahibi · 6 risk ve veri kaybı · 7 kırmızı takım (Anayasa avcısı) · 8 sınav tasarımcısı. Kota kuralı (aynı anda en
çok 2 Opus + 3 Sonnet, %85'te kapan) uygulandı; Evre 3 ve 6 bütçe için küçültüldü (8→4 sorgu, 4→2 karşı sınav).

## 2. En önemli bulgu: bugün kayıt bozan üç hata (A0, her şeyden önce)

Koltuk 6 körlemesine buldu, koltuk 3 kitten doğruladı, başkan dosyadan teyit etti (`ESKI_DENETIM.md` K1–K3):
- **K1** UW listeleri Native'in asker-asker ilişki dizisinin içinde (slot = öteki askerin id'si, 0..463).
- **K2** UW'nin "kendi" yazmaçları `s60-67`/`pos56-63` Native'de kullanılıyor (`s64-67` hitap metinleri, `pos63` kalıcı).
- **K3** `party.mill = 250` Native'in köy ticaret fiyatı dizisinin başında.
Testler yeşildi çünkü numara kararlılığını ölçüyorlardı, Native'le çakışmayı değil. **Karar:** yeni yol haritası A0 ile
başlar; çözüm genel bellek kuralıdır (U9: UW verisi `uwstore_*` gizli askerlerinde sütun düzeni; nesne alanı tabanı kit
taramasından), ve "UW ataması Native aralığında = 0" testi her durağın kapısıdır.

## 3. Uzlaşılan kararlar (CATISMA §1, U1–U15; ≥3 koltuk bağımsız aynı yere vardı)

U1 tek koşul yapısı `when` · U2 etkinlik = import zinciri · U3 `while` yalnız döngü (sürekli = `when c { every frame }`) ·
U4 `break`/`continue`/her yerden `return` · U5 madde düzeyi `for`/`if` = derleme zamanı, `inline` · U6 kayıt literal'i
`new <tablo>.<ad> [like] { alan = ifade }` 27 tabloda · U7 görev şablonu bir kayıt · U8 yazmaç ölçülür, `s64-67`/`pos63`
yasak · U9 bellek kuralı · U10 A0 iki şerit · U11 olay–tablo eşlemesi veriden · U12 kapalı kelime listesi + sözleşme testi ·
U13 kilit ailesi yalnız büyür · U14 çekirdek altın test + `uw_sim` + belirlenimcilik · U15 sessizlik yasağı + `--debug`
koşul parçalama + `uw log`.

## 4. Masa kararları (özet; ayrıntı ve muhalefet şerhleri masa dosyalarında)

**M1 `wait` (`E4/M1-wait.md`):** içinde `wait` geçen fn kendiliğinden akış; `start f()` / `wait f()` zorunlu, düz çağrı
hata; `max N` tek sınır kelimesi; dolu → `none`; iptal yöntemle (`h.cancel()`); tutamaç türü `flow`; yereller `uwstore`
çerçevesinde; metin/konum `wait`'i geçemez; saat birimden; görev bitince görev-bağlı akış iptal; `flows.lock` kuşağı;
`after` akış şekeri; `event`/`emit`/`wait olay`. *Şerh:* koltuk 7 (düz çağrı başlatsın), 2/8 (`flow fn`), 6 (zorunlu
`restart|ignore`), 5 (yeniden tetik baştan).

**M3 ezme (`E4/M3-ezme.md`):** tek fiil `override` + `native()`; üst düzey tek `native()` deyimi = sarma (kopyasız),
başka biçim = kopya; kapatma `override … when false`; `wrap`/`disable` yok; kanca yolu `script.game_X`, olay `game.X`
dönüşsüz; dönüş tek sahip `override`; `return` bütün kanallara (Deney 5'e dek); `native.lock` parmak izi + `--relock`;
diyalog kimliği `dialog.<durum>[n]`; kısa yazımlar (`menu`, `talk`, `screen`, `extend`) kalkar → `new <yol>`;
boş tabanda eksik kanca boş gövde + uyarı. *Şerh:* koltuk 2/5/6/7 (`wrap`/`disable` ayrı fiil), 5/8 (kısa yazım kalsın),
6/7/8 (`on game.X -> T`), 1 (metin seçici), 4 (en basit değer).

**M4 tür ve bellek (`E4/M4-tur.md`):** tek `number` (içte Raw/Milli ölçek, `scales.toml` kitten); `bool`; metin üç katman;
kalıcı `pos` 4 sütun; demet; `class Ad max N` + `fn(self)`; var olana alan `var troop.x`, yöntem ilk-parametre kuralı;
`group`/`extend`/`pub`/`int`/`record`/`yesno` yok; `player` yönleri `aspects.toml`'da hardwired yere bağlı; üst düzey `let`
canlı ad; `_` görünürlük; `migrate to N` S1 deneyine bağlı; `count/any/all/sum/min/max … where`; `slots.lock` biçim 2.
*Şerh:* koltuk 1 (`int` + `number`), 2/5 (`record`), 2/6 (kalıcı `pos` yasak), 4 (`group`), 7/8 (`pub`, `yesno`).

**M2 (başkan):** `when` tek yapı (U1) ve import = etkinlik (U2) — masa gerekmedi. Taban seçimi dilde değil `uw.toml`'da.

**M5 durak sırası (başkan):** **A0 → A → B (B0 ilk) → C → E → D → F → G → H → I → J → K → L → M → N → O.**
Gerekçe `docs/ROADMAP.md` başında. Taşınanlar: eski H2 (`game_*` dönüşü) E'ye; eski H6 (görev şablonu) C'ye; `ui.bar`
std'ye taşınması C'ye; `uw_sim` B0'a; `--debug` + `uw log` A'nın ilk adımına; I1 boş taban deneyi A6 deney turuna;
`uw_syntax` emekliliği iki adım (E14 köprü + göç testi, G9 silme, ölçüt `grep` = 0); `ms { }` çekirdeği G'den önce.

## 5. Bu meclisin bıraktığı açık işler (yalnız deneyle kapanır)

Tek tek: `DIL_V1.md` §20 ve `docs/ROADMAP.md` A6 deney turu (O1 sayı genişliği, Deney 5 kanca kanalı, Deney 13 depo boyu,
Deney 14 `s68+`, B1.8 metin kalıcılığı, S1 eski kayıt, W1/W2 görev saati ve basit tetik, I1 boş taban, A1 yaratma atlama).
Her birinin "sonuç şuysa şu seçenek" satırı yazılıdır; bilinen açık tasarım sorusu kalmadı (koltuk 8 şerhi: bu iddia
ancak gerileme seti oyunda geçince kesinleşir; uygulama sırasında çıkan her yeni soru önce `DIL_V1.md`'ye meclisle).

## 6. Sahibine kalan kararlar

1. **Değirmen sınavı:** Alex 400 altınla başlıyor, değirmen 500 istiyor. Sınavın düzeltilmesi (başlangıç altını ya da fiyat)
   `examples/alex`'e dokunur; sahibinin onayı beklenir (A4).
2. **Kısa yazımların kalkması** (`menu`/`talk` → `new menu.x`/`new dialog.start -> …`): meclis "bir anlam, bir yapı" diye
   kaldırdı; sahibinin "oh be" ölçüsüne aykırı gelirse kısa yazım **aynı AST'ye inen** takma ad olarak geri gelebilir (koltuk
   5/8 şerhi). Öneri: önce yeni yazımla 3 sınav yazılsın, sonra karar.
3. `alt` tuşu belirsiz (sol/sağ): sahibinin koşma tuşu `left_alt` mı?

## 7. Oylar

Koltukların son oyu: `calisma/E7/OYLAR.md`. **Sayım: 8 oy — 2 KABUL (3 motor, 8 sınav), 6 ŞERHLİ KABUL (1, 2, 4, 5, 6, 7), 0 RET.**
Şerhler ve kapanışları: 1 `int` kayboldu (Deney O1 + ölçek altın testi kapatır) · 2 `flow fn`/`record` kayboldu (B0 akış
çıkarımı + Deney 13) · 4 `group` kayboldu, boş taban kanıtsız (Deney I1 + I-1 sınavı) · 5 kısa yazımlar kalktı, değirmen
sorusu açık (yeni yazımla 3 sınav) · 6 U9 deneylere asılı (Deney 13/14, B1.8, S1) · 7 `ui.rs` varsayılanları C'ye dek
Rust'ta, `mission.time` istisnası (C6 taşıması + `keywords.rs` testi).

## 8. Kararnameler

`.evrim/otonom/KARARNAMELER.md`'ye işlendi: "Dil tasarımı donmuştur (DIL_V1)", "Native belleği ölçülür (A0 kapısı)",
"Kapalı kelime listesi", "Dört kapsam rakamı", "Gerileme setinde S1 adımı", "Yol haritası biçimi (yapım kitabı)" güncellemesi.
