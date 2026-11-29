# Evre 7 — Koltukların son oyu (2026-11-29)

Her koltuk kendi kör önerisinin kırmızı çizgilerine (`calisma/E2/<n>-*.md`) karşı `KARAR.md` + `DIL_V1.md` okunarak oy verdi. Kaybedilen yerler yumuşatılmadı.

**1. Dil mimarı — ŞERHLİ KABUL.** Tez tutuldu: tek tür/değer modeli (§4), tek yol modeli `tablo.ad` ve `override`/`on`/`when` üç genel fiil (§10, §12), tek ön yüz (§19: `uw_syntax` emekliliği). Çizgi 1 (sessiz tür yok) ve çizgi 3 (mekanik kelime yok, kapalı liste §2 + sözleşme testi) korundu. Çizgi 2 ("bir anlam, bir yapı") korundu ama kaybettiğim yer: M4'te `int` + `number` ikilisi reddedildi, tek `number` (içte Raw/Milli ölçek, §4); bu yüzden tamsayı taşması/ondalık sızması türden değil kuraldan korunuyor. Şerh: Deney O1 (sayı genişliği) ve ölçek testi `number`'ın tek tür olarak yetmeyen bir yer çıkarmazsa şerh düşer.

**2. Derleyici mühendisi — ŞERHLİ KABUL.** Çizgi 1 (sessiz yanlış kod yok: yazmaç ölçülür §16, 9. metin ezilmesi hata) ve çizgi 3 (parmak izsiz ezme yok: `native.lock` §12/§15) korundu; çizgi 2 (iki ön yüz yok) iki adımla korundu (E14 köprü, G9 silme, ölçüt `grep` = 0) — yani v1 kapısından önce değil, kapıda. Kaybettiklerim: `record` türü reddedildi, `flow fn` yerine "içinde `wait` geçen fn kendiliğinden akış" geldi (M1, §11): akışlık imzadan değil gövdeden çıkıyor, çağrı yerinde okunmuyor, `start`/`wait` zorunluluğu bunu yalnız kısmen kapatıyor; ayrıca `pos`'un kalıcı 4 sütunu (M4) benim ve risk koltuğunun karşı çıktığı yoldu. Şerh: B0 tür denetimi geçişi gövdeden akışlığı tanıyıp `start`/`wait`'siz çağrıda tam satır hatası verirse ve `pos` sütun testi (Deney 13) yeşil olursa şerh düşer.

**3. Motor uzmanı — KABUL.** Üç çizgim de korundu: olay/kanca uydurulmuyor, `on load` genel olay değil yalnız şemanın kod alanı (§12; §10 "yükleme olayı yoktur", göç `migrate` + `$bug_fix_version` §15); kayıt sırasını değiştiren derleme sessiz geçmiyor (`*.lock` ailesi, §15); `[DENEY]` etiketi belgede ve hata mesajında taşınıyor (§20, 14 deney). `return` bütün kanallara denmesi Deney 5'e dek geçici, kabul. Kaybım yok; `game.X` dönüşsüz kararı benim öneriyle uyumlu. Not: W1/W2 (görev saati, basit tetik) kanıtlanmadan `wait` saati garanti değil, ama belge bunu zaten `[DENEY]` diye taşıyor.

**4. Sıfırdan dönüşüm — ŞERHLİ KABUL.** Çizgi 1 korundu: `like` isteğe bağlı, yalnız başlıkta (§12, U6); 27 tabloda `new tablo.ad { alan = ifade }` boş tabanda tek başına yetiyor. Çizgi 2 korundu (kültür/şehir sahibi derleyici kelimesi değil, şema/atlas §2). Çizgi 3 (hardwired sıra ve `_begin/_end` aralıkları derleyicinin işi) belgede var ama kanıtı yok: boş taban kancaları ve yer tutucuları I1 deneyine bağlı (§20), yani çizgim bugün söz, deney değil. Kaybım: `group` reddedildi (M4); sıfırdan dünyada asker/birlik kümelerini her seferinde `for` + `where` ile yazmam gerekecek. Şerh: Deney I1 (boş taban) ve bir sıfırdan "5 kayıtlık dünya" sınavı ilk derlemede motoru çökertmeden açılırsa şerh düşer.

**5. Sahibi (Native üstü küçük mod) — ŞERHLİ KABUL.** Çizgi 1 (sessizlik yok) güçlü korundu: U15, `--debug` koşul parçalama (§17), `uw log`; değirmenin görünmeme nedeni artık bir komutla görünür. Çizgi 2 korundu: `player.position`, `player.party.gold` tek ad, yön `aspects.toml`'da (M4); çizgi 3 korundu: başlangıcı kapatan özel kelime yok, `override … when false` var, `main.uw` = import listesi (U2). Kaybettiklerim: `menu`/`talk`/`screen` kısa yazımları kalktı (§19: `new menu.x`, `new dialog.start -> …`) — değirmen sınavım şimdi daha uzun yazılıyor; `wait` yeniden tetiklenince baştan başlamıyor, `max N` + `none`. Ayrıca Alex 400 altın / değirmen 500 sorusu hâlâ sahibin onayında (KARAR §6). Şerh: yeni yazımla yazılan 3 sınav (değirmen dahil) bana "oh be" derse şerh düşer; demezse kısa yazım aynı AST'ye inen takma adla geri gelir.

**6. Risk ve veri kaybı — ŞERHLİ KABUL.** Üç çizgi korundu ve K1/K2/K3 bulgularım yol haritasının ilk durağı oldu (A0, U9 `uwstore_*` gizli askerleri, "UW ataması Native aralığında = 0" her durağın kapısı); çizgi 1 (ölçmeden paylaşılan belleğe yazma yok) A0'a kadar yeni depolama yapısını bloke ediyor; çizgi 2 (kilitsiz kalıcı numara yok): `slots.lock` biçim 2, `flows.lock`, `native.lock` (§15). Kaybım: kalıcı `pos` 4 sütun (M4) kabul edildi ve gizli asker adının kayıtta kalması hâlâ varsayım; gizli asker deposunun boyu (Deney 13) ve `s68+`/`pos64+` (Deney 14) bilinmiyor, yani U9'un kendisi deneye asılı. Şerh: Deney 13, 14, B1.8 ve S1 (eski kayıt) oyunda temiz geçerse, ve A0 sonrası kayıt bozulma testi yeşil olursa şerh düşer.

**7. Kırmızı takım — ŞERHLİ KABUL.** Çizgi 1 (Rust'ta tasarım varsayılanı yok) §19'da `ui.bar`/`ui.text` → `import std.ui` ile kapandı ama taşıma yapılana (C) dek Rust'ta duruyor; çizgi 2 korundu (`on load` uydurulmadı, `disable(native.x)` silindi); çizgi 3 korundu (kelime listesi kapalı, test var, §2). Anayasa ihlali bulamadım ama iki kırık not ediyorum: `wait` için ayrıca önerdiğim "düz çağrı da başlatsın" reddedildi (M1; `start`/`wait` zorunlu) ve `mission.time` "kit dışı belgeli tek istisna" kelime listesine bir kapı açıyor. Şerh: `std.ui` taşınması (C) tamamlanıp Rust'ta `ui.rs` varsayılanı kalmazsa ve `keywords.rs` testi `mission.time` istisnasını tek satırla sınırlarsa şerh düşer.

**8. Sınav tasarımcısı — KABUL.** Çizgi 1 korundu: KARAR §5 "geçti"yi oyunda çalışma şartına bağlıyor, G/K/S yeşili "oyuna hazır" ve `uw_sim` ikizi B0'a taşındı (M5). Çizgi 2 (sınav yazılamıyorsa boşluk genel yapıya döner) korundu: `race`/`mill` kelimesi yok, §21 P0 tablosu her yapıyı genel ihtiyaçla gerekçelendiriyor. Çizgi 3 (kütüphane bağlam sabitlemez, aynı kütüphane iki yerde) C kapanış koşulu olarak SINAVLAR.md'de. Kaybım: `yesno`/`pub` reddedildi; test okunurluğu bir parça düşer. "Açık tasarım sorusu yoktur" cümlesini hafif abartılı buluyorum (14 deney açık) ama belge bunu §20'de dürüst yazıyor, oyumu kırmıyor.

## Tablo

| Koltuk | Oy | Şerh özeti |
|---|---|---|
| 1 Dil mimarı | ŞERHLİ KABUL | `int` kaybı (§4); O1 + ölçek testi |
| 2 Derleyici | ŞERHLİ KABUL | `flow fn`/`record` kaybı (§11, §4), kalıcı `pos`; B0 `wait` tanıma + Deney 13 |
| 3 Motor | KABUL | yok |
| 4 Sıfırdan | ŞERHLİ KABUL | `group` kaybı (§4), I1 boş taban kanıtsız; I1 + 5 kayıtlık dünya sınavı |
| 5 Sahibi | ŞERHLİ KABUL | kısa yazım kaybı (§19), Alex/değirmen sorusu açık; 3 yeni sınav "oh be" |
| 6 Risk | ŞERHLİ KABUL | U9 deneye asılı (Deney 13/14, B1.8, S1); A0 sonrası bozulma testi |
| 7 Kırmızı takım | ŞERHLİ KABUL | `ui` Rust'ta C'ye dek, `mission.time` istisnası, düz çağrı reddi |
| 8 Sınav | KABUL | yok |

**Sayım: 8 oy — 2 KABUL, 6 ŞERHLİ KABUL, 0 RET.** Karar geçti; şerhlerin hepsi deneyle (A6 deney turu, I1, 13/14, S1, O1) ya da yapım adımıyla (C, B0) kapanıyor.
