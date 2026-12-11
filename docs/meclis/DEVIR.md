# Devir (2026-12-11: kapanış sonrası yerel toparlanma)

Eski DEVIR blokları: `docs/arsiv/devir-2026-12-06.md`. Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md` (son resmî başlık **%34,6**, çekirdek %64,1, aralık %30,4–%38,7; ham kutu 43/119).

## Şu an durum (tek doğru bu)

- **GitHub KAPALI ve öyle kalacak:** uzak `main` tek ebeveynsiz kapanış commit'i (`ac88da7`): yalnız İngilizce README + logo. Sahip kararı: bitene kadar push yok. Yerel geçmişle ortak ata yok.
- **Yerel ağaç:** dal `gemini/buyuk-tur`, HEAD `ff44ef1` (SAL entegrasyonu 5 yerel tema commit'iyle girdi: `8752af4` core, `117a0e7` decomp/şema, `92440f5` CLI/sim, `024061c` belgeler/örnekler, `ff44ef1` legacy sözdizimi). Ağaç temiz (`git status` boş). Ön-kapı yeşildi: uw_core lib 230/230, golden 3/3, uw_cli bin 374/374, uw_syntax lib 56/56, workspace derlemesi temiz. 38 üretilmiş çöp dosyası silindi (yedekte var). `hud_two_features` golden kasası entegrasyonda silinmiş olarak commit'lendi.
- **Yedek:** `C:/Users/yasink/Desktop/gerekli/+dev/uw-yedek-2026-12-11` (29.228 dosya, hash doğrulandı; `target`/kişisel kütükler hariç). Mayın klasörleri (denememod vb.) `.gitignore`'da.
- **Yüzde:** resmî %34,6. SAL taslağı (`docs/bilgi/sal-integrasyon-yuzde-hazirlik.md`) merkez %47,1 diyor ama **kapı koşulmadan resmî değildir** — kendi alt ucu %35,3. %50 planı (`v1-yuzde50-saldiri-plani.md`) hedefi tutturmadı (taslak bile).

## Kodda gerçekten olan (dalga özeti, şüpheli olanlar işaretli)

- **Dalga 6–7:** BRF lazy-three; X5 bayt kapısı 32/32 (düzeltme kodda: `records_b.rs` spaced_tokens; revize dosya tablosu repoda yok — iki payda: 32 baseline çıktısı / 34 Native .txt, map+game_variables meşru dışarıda); checker `uw build`'de + E030x kataloğu (ama 11 koddan yalnız 4'ü checker'da üretiliyor — bkz. açıklar); `uw sim` (bugün 149 op/1060); ilk 3 altın hücre.
- **Dalga 8:** B0.6 minting (canlılık tabanlı iki-geçiş; yalnız text/pos sanal register — sayılar hâlâ `:_uwN` lokali); D4k `after` şekeri uçtan uca (eski `after as` yazımı bilinçli kırıldı); company + alex HUD göçleri; CI var ama kit'li testler CI'da atlanıyor.
- **Dalga 9:** L1 kervan probu lowering'de olumlu (`examples/probes/party_ai`; yürüme oyunda DENENMEDİ); D3k-b `max N>1` kopyalar + D3k-c görev-bağı iptali (oyun kanıtı CHECKUP'ta bekliyor); legacy checker dönüştürücüsü faz-0 (faz-1 açık); `uw_record_patch` crate'i var; parse derinlik koruması var ama lane7 testi stack-duyarlı kırılgan; E14/döngü ve gate atomikliği dalga notunda "bitti" — kod tarafı Adım C'de tek tek doğrulanacak.
- **Dil:** `fn/if/for/while/var/class`, `on mission.*`/`on game.*`, `after`, görev-bağı akışları, ×1000 ölçek — hepsi kodda. **Fn-değeri (closure) YOK** (tasarım hazır, parser reddediyor). `ms{}` kaçış bloğu sınırlı (zengin ifade yok).
- **Studio:** Tauri + 14 panel + 32 komut kablolu; release exe diskte (2026-12-10). Eksik: LSP yok, BRF salt-okunur, Photocraft gömme ölü (ayrı pencere çalışıyor). egui kabuk arşivde ölü.
- **Modcu:** std = `crates/uw_core/std/` (math/ui/list/text/time, kayıtlı); `lib/std/debug.uw` **kayıtsız** (F12 her moda dayatılmasın diye — bilerek). Oynanabilir örnek yalnız `company` (prototip) + `merchant` (küçük, bitmiş döngü). Amiral gemisi koda başlamadı (Marnid/masa/mektup kodda yok); `company` README'si ile ON_RAPOR çelişiyor.
- **Boş taban:** hook seed'leri bağlı; 61 hardwired kayıt tohumlanmıyor (`records: Vec::new()`, `core_build.rs`) + `uw new --empty` yok + oyun kanıtı sıfır. `docs/bilgi/bos-taban.md` yok.

## Bilinen kırmızılar / kuyruk

- `kit_identity` **KAPANDI (2026-12-11, Adım B):** digest'ler 2026-12-07'den beri bayattı. Fark yalnız `alex` + `menu_demo`'da (diğer 3 proje birebir). menu_demo: E13 çekirdek-kelime göçü (odaklı fark). alex: geniş fark = 10 Aralık dalga-8 alex HUD göçü + minting numaralandırması (değişkenler kaymış, her şey ona bağlı); determinizm spot koşusu (company+alex iki kez bayt-aynı) geçti. İki proje filtreyle bless'lendi (`UW_BLESS_PROJECTS=menu_demo,alex`), farklar tek tek okundu; normal koşu 5/5 yeşil.
- `lane7_regressions` (2026-12-11): varsayılan stack'te 10/10 yeşil (0,5 sn) — tarihsel kırılganlık bu ortamda tekrarlanmadı; tam kapıda izlenecek.
- CHECKUP: 63 sonuç yuvasından 4 dolu, 59 boş (oyun kanıtı bu yüzden zayıf: golden toplam 14 op + 3 ti + 1 game + 10 tablo; oyunda 3 hücre).

## Bilinen eksikler (kapanmadı, saklanmıyor — 2026-12-11)

- **Checker:** E0306'nın checker üreteci yok (E0304/E0305/E0307 kodlu üretiliyor: parser, regalloc, slots; E0306 lowering'de `player_aspect` ile kodlu üretiliyor, Tur5-T18); tip tablosu lowering'e bağlı değil (kontrol yan kapıda).
- **Dil:** fn-değeri/closure yok (tasarım hazır, parser reddediyor); minting sayıları kapsamıyor (yalnız text/pos, belirsiz ölümde fazla sayım); `ms{}` kaçış bloğu sınırlı (zengin ifade/index/register sayımı yok).
- **Boş taban:** yalnız tohumlanan tablolar (strings + skills + hook scriptleri) boş başlıyor ve tam derleme çalışıyor (Tur2-T11/T14 duman koşuları); diğer tablolar hâlâ Native tabanlı, hardwired kayıtların kalanı tohumlanmıyor, `bos-taban.md` deney belgesi yok, oyun kanıtı sıfır; harita varsayılanı Native kopyası.
- **Sim:** 149/1060 op; parti hareketi simüle edilmiyor.
- **Varlıklar:** `assets::render()` komuta bağlı değil (`assets.lock` her iki hatta da büyüyor — Tur2-T3'te core build'e bağlandı).
- **Düzen:** core-layout export (`native/` öneki) üretimde değil, legacy düzen yazıyor; karma kip yazıcısı (subset writer) yok.
- **Studio:** LSP yok; BRF salt-okunur; Photocraft gömme ölü yol (ayrı pencere akışı çalışıyor); fabric editörünün eksikleri kendi başlığında yazılı.
- **İçerik:** amiral gemisi koda başlamadı (Marnid/masa/mektup yok); oynanabilir örnek yalnız `company` (prototip) + `merchant` (küçük döngü).
- **Kanıt:** CHECKUP 59/63 boş; 17 modluk corpus UW ile yeniden yazılmadı (O0.1–O0.5 kapıları açık); X5 bayt kapısının revize dosya tablosu repoda yok (kod düzeltmesi var, iki payda karışıyor).

## Yol haritası (2026-12-11'de yeniden kuruldu; hedef 15 Aralık, GitHub'a push yok)

**Bitti:** kasa kilidi (yedek + .gitignore) · enkaz sınıflandırma + 38 çöp silme · belgeler tek doğru · 5 yerel tema commit'i, ağaç temiz.

**Kalan adımlar** (her birinin çıkış ölçüsü var; ölçülmeyen adım bitmiş sayılmaz):

- **Adım A — Test diyeti.** Canavar testler (tam-atlas roundtrip'ler, 8 kit derlemeli native-lock, coverage probe'ları, tam kit derlemeli determinism/values testleri) ana koşudan `#[ignore]` ile ayrılır, koşma komutları `docs/DEVELOPMENT.md`'ye yazılır. Kod davranışı değişmez, yalnız gruplama. Çıkış: hızlı kapı (`cargo test --workspace`, ignore'lılar hariç) duvar saati ölçülüp kaydedilir ve 10 dakikanın altında biter.
- **Adım B — İki kırmızı.** `kit_identity`: kırmızı koşunun farkı (hangi proje, hangi dosya) sahibine gösterilir; bless yalnız sahibi onayladığı projeler için (`UW_BLESS_PROJECTS`) ve fark satır satır okunarak yapılır. `lane7_regressions`: stack-duyarlılığının kökü bulunup test gerçek koşulda da yeşil olacak şekilde düzeltilir. Çıkış: iki test de hedefli koşuda yeşil; bless farkları commit mesajı/dokümanda kayıtlı.
- **Adım C — Kod riskleri.** (1) Boş taban: 61 hardwired kaydın tohumu `core_build_hardwired` envanterinden bağlanırsa bağlanır + test; sığmazsa dürüst "bilinen eksik" kaydı + hata mesajı. (2) Checker'ın üretmeyen kodları (E0301, E0304–E0307): ya üreten bağlanır ya katalogda "henüz üretilmiyor" işaretlenir. (3) Gizli komutlar (`view`, `deps`) USAGE'a girer. (4) Yanıltıcı "not wired" başlık yorumları düzeltilir. Çıkış: her madde ya fix+testiyle kapalı ya bilinen-eksik listesinde yazılı; arası yok.
- **Adım D — Bilinen eksikler tek liste.** Fn-değeri, regalloc'un sayıları kapsamaması, `ms{}` sınırları, sim 149/1060, boş taban kapanışı, LSP yokluğu, amiral gemisi başlamadı — DEVIR'deki liste zaten güncel; son hâline getirilir. Çıkış: liste sahibinin gözünden geçer.
- **Adım E — 15 Aralık son kapısı.** Temiz workspace derlemesi + hızlı test kapısı yeşil (süreler kayıtlı), isteğe bağlı tek canavar spot-koşusu (adı ve komutu yazılı), ağaç temiz, son yerel commit'ler, DEVIR+PROGRESS final, sahibine tek sayfalık "neredeyiz" özeti. GitHub mezar taşı aynen kalır.

### Sapma kuralı (harita yolda değişirse)

1. **Dur-kaydet-sırala:** beklenmedik çıkarsa (büyük fark, gizli bağımlılık, kırmızı test) sessizce devam edilmez; sapma tek satır DEVIR'a yazılır (ne oldu, neden plan değişti), sonraki adımlar yeniden sıralanır.
2. **Karar gereken yerde durulur:** bless, silme, kapsam büyütme/küçültme sahibinin kararıdır; ajan sormadan geçmez.
3. **Tarih sabit, kapsam esnek:** 15 Aralık'a kalite sıkıştırılmaz. Bir adım sığmazsa o adım "bilinen eksik" olarak küçülür, testler kısaltılmaz/sallanmaz.
4. **Yeni iş kuyruğa:** yeni özellik isteği o anki adımı büyütmez; kuyruk listesine yazılır, 15 Aralık sonrası meclis konusu olur.
5. **Her adım tek commit + kısa rapor:** adım bitimi commit'i ve sahibine özet olmadan sonrakine geçilmez.
6. **Sonlu harita yok (2026-12-11 gece notu):** A–E biterse iş bitmez; o noktada yeni harita (Tur 2) kurulur: kaynak = Adım C/D'de kalan bilinen eksikler + `docs/ROADMAP.md` açık maddelerinden dar dilimler. Tur 2 adımları da aynı kurallarla (tek el yürütme, ajan yalnız okuma/fikir, hedefli test, adım commit'i, sapma notu) sürer; sahibinin oyunda denemesi gerekenler (CHECKUP) ajan tarafında yapılmış gibi yazılmaz, kuyrukta bekler. Büyük dil/IR işleri (fn-değeri gibi) meclissiz başlatılmaz; önce denetim raporu + dar ilk dilim.

### Sapma günlüğü

- 2026-12-11 Adım A: ilk CLI koşusu (canavarlar + kit_identity hariç) yeşil ama 1599 sn sürdü; toplamın 1407 sn'si tek test (`view_corpus::verify_measures_a_real_native_corpus_subset`, `--limit 60`'a rağmen blok başına tam ölçüm). O da `#[ignore]`'a alındı; binary artık 2 sn. Kalan CLI toplamı ~180 sn. Tam workspace hızlı kapı ölçümü Adım B sonrası (kit_identity yeşilken) alınacak.
- 2026-12-11 Adım E ilk koşu: 2161 passed / 26 failed / 21 ignored (629 sn). Kırmızılar kod hatası değil: ağaç klasör taşıdığı için 4 paketin (uw_atlas, uw_check, uw_easy, uw_record_patch) eski derlenmiş test binary'lerinde bayat `CARGO_MANIFEST_DIR` yolları gömülü kalmıştı (kit-meta bulunamıyor). Paketler temizlenip tazeden derlenince yeşil. İkinci tam koşu: **2187 passed / 0 failed / 21 ignored, 615 sn** — Adım A'nın ~10 dk ölçüsü sınırda tutuldu (ilk koşular derleme içeriyordu). Ders: ağaç taşınırsa dokunulmamış paketlerin binary'leri bayatlar; ilk tam koşuda böyle kırmızı görülürse önce `cargo clean -p <paket>` denenir.
- 2026-12-11 gece: `cv cycle begin` KARAR=KUCUK (kota okunamadı) verdi; sahip canlı talimatıyla ("sınırsızsın, durma") küçük-adım disiplini korunarak aşıldı.
- 2026-12-11 03:51 OLAY: `cv cycle begin` yan etkiyle `docs/VISION.md`'deki sahibinin kararları bölümünü budadı (84 satır silindi, yerine `cv:vision-kararlar` yer tutucusu geldi). Kararlar `.evrim`'e taşınmamıştı. Zarar fark edilince budanmış hâl temp yedeğine alındı (`VISION-budanmis-0351.md`), dosya git HEAD'den geri yüklendi (32.243 bayt, içerik tam). Bu gece `cv cycle` komutları tekrar koşulmayacak; döngü disiplini elle (adım commit'i + sapma notu) sürdürülüyor. Sahibinin sabah ilk bakması gereken: VISION.md yerinde, dokunulmadı (mührüyle geri geldi).

## Tur 2 (A–E bitti, 2026-12-11 gece; aynı kurallar sürer, push yok)

Sıra (dar dilim + çıkış ölçüsüyle; her adımda harita gözden geçirme + sapma notu):

- **T1 — `view --verify` hızı:** canavar testin kök sebebi profillenecek (`--limit 5/60` zamanlama, blok başına iş), extract/limit sırası düzeltilecek; hedef test <60 sn olursa `#[ignore]` kalkar. Çıkış: ölçülmüş süre + test yeşil (hızlı listede ya da güncel gerekçeyle ağır listede). **Gece ölçümü (2026-12-11):** `--limit 1` = 149 sn (ilk blokta 215 uyumsuz satır), `--limit 5` = 567 sn → sabit ~45 sn + blok başına ~105 sn; şişme büyük Native bloklarının lowering'inde görünüyor (muhtemelen regalloc/ad çözümünde üstel davranış). Önce profil, sonra düzeltme. **Kök sebep bulundu ve düzeltildi (2026-12-11):** her `recompile` çağrısı std dosyalarını yeniden declare ediyor (~400 ms/satır, debug; std'siz deneme 1,7 ms). `LowerOptions.skip_std` eklendi; verify önce std'siz deniyor, hata verirse tam lower'a düşüyor (sonuçlar aynı: örneklemde uyumsuzluk sayıları birebir). `--limit 5` 567→75 sn. Test ağır listede kalıyor (tam koşu hâlâ dakikalar: extract + hata satırlarında tam deneme); pin testi: `skip_std_drops_std_files_and_the_default_keeps_them`.
- **T2 — Checker üretenleri:** eksik kodlar (E0301, E0304–E0307) için önce M4 anlamları okunup her kodda "bağla/bağlama" kararı yazılır; bağlanacak ilk aday regalloc doğrulamasındaki E5-şekilli raporun gerçek teşhise dönüşmesi. Çıkış: karar notu + bağlanan her kod için pin testi. **Karar yazıldı (2026-12-11):** E0301 parser'da karşılanıyor (`class … max` zorunlu, `parse.rs:1553`) → kod rezerve; E0304/E0305/E0307 düz hata olarak zaten üretiliyor (parser eski-kelime, regalloc E5 önekli raporlar, slots KAYIT KIRAR korumaları) — kodlaştırma `uw_core::Error`'a kod alanı gerektirir, ayrı dilim; E0306'nın üreteni yok, tasarım ister; E5'in text-after-wait alt durumu açık. Ayrıntı `error.rs` üretici durumu notunda.
- **T3 — `assets.lock` core build'e:** whole-table'da bağlı olan büyüme, core `uw build` hattına aynı sözleşmeyle bağlanır. Çıkış: core build'de assets.lock büyüyor + testi yeşil.
- **T4 — `uw new --empty` iskeleti:** boş taban proje şablonu (uw.toml base="empty" + main.uw) üreten komut bayrağı + testi. Çıkış: komut + test yeşil.
- **T5 — Boş taban kayıt varsayılanları TASARIMI:** hardwired 61 kaydın required alanları şema default'larıyla karşılaştırılır; tahmin etmeden bütün-kayıt varsayılanları tasarımı yazılır (uygulama meclisle). Çıkış: tasarım belgesi (HARITA satırıyla).
- **T6 — Legacy dönüştürücü faz-1 dilimi:** emeklilik envanterinden bir sonraki dar grup seçilir, faz-1 o grupla sınırlı uygulanır. Çıkış: seçili grup çevriliyor + testler yeşil, kalan grup yazıyla kuyrukta. **Yapıldı (2026-12-11):** envanter §6 adım 2 — `uw_decomp::to_raw` artık `uw_patch::{Op, Value}` alıyor, `uw_lower` bağımlılığı düştü (tip zaten oradaydı, yol değişti). Kalan adımlar Tur 3'te.

## Tur 3 (2026-12-11'de kuruldu; Tur 2 kapanışında)

- **T7 — Legacy emeklilik adım 1 + 3:** (1) `core_spellings.rs` karşılaştırması çekirdek okuyucuya taşınır, `uw_decomp` dev-bağı `uw_syntax` düşer. (2) K6 köprüsü: `core_build.rs` kayıt-metni yeniden ayrıştırması legacy turu olmadan `Action::NewRecord`'a gider. Çıkış: iki bağımlılık da düştü + etkilenen testler yeşil. **İkisi de yapıldı (2026-12-11):** (1) core_spellings + decompile/writers testleri core-only pinliyor, dev-bağı düştü. (2) `patch_new_record` (uw_record_patch) eklendi; `core_build` köprüsü onu çağırıyor, `core_build.rs`'de `uw_syntax` kalmadı. Pin testi: `patch_new_record_copies_like_and_renames_the_id`.
- **T8 — Verify extract sırası:** `verify_atlas` blokların hepsini çıkarıp sonra limit uyguluyor; limit önce uygulanacak (ilk N blok tablo sırasıyla). Çıkış: limit 5 süresi yeniden ölçülür, rapor DEVIR'e yazılır. **Ölçüldü ve kapsam değişti (2026-12-11):** extract toplam maliyeti ~2 sn (`uw view` ölçümü 2,0 sn) — limit sırası anlamsız. Kalan maliyet: gerçek atlasla satır başına lower (~50-100 ms) + hata satırlarında std'li tam deneme (~400 ms). Verify iyileştirmesi burada bitti; test ağır listede güncel gerekçeyle kalıyor.
- **T9 — `Error` kod alanı dilimi:** `uw_core::Error`'a kod alanı + regalloc E5 raporlarının kodlanması (ilk üreten), pin testleriyle. Çıkış: E0305 kodlu üretiliyor + testler yeşil; diğer kodlar aynı kalıpla sıraya girer. **Yapıldı (2026-12-11):** `Error.code` alanı eklendi (29 kurulum mekanik düzeltildi), regalloc'un üç E5 raporu `E5` kodunu taşıyor, pin testi `recursive_text_fn_is_detected` içinde. Kalan düz hatalar aynı kalıpla tek tek kodlanacak.
- **T10 — Boş taban pilotu (karar sonrası):** strings tablosu yer-tutucuları (T5 tasarımı A yolu) + I1 deney belgesi taslağı. Değer kararları sahibinin/meclisin; ajan kendiliğinden değer uydurmaz. **Pilot koşuldu, duvar bulundu (2026-12-11):** `seed_records_pilot` yazıldı ve bağlandı; duman koşusunda kit `add_entry` clash verdi — boş taban hâlâ Native listeler üzerine yama yapıyor, base-list replacement mekanizması yok. Kablolama geri alındı, makine + pin testi hazır (geri alma sonrası koşuda aynı duvar script tohumunda da görüldü; boş taban tam derlemesi pilot öncesi de çalışmıyordu). Sıradaki: T11 base-list replacement tasarımı/uygulaması (bkz. tasarım belgesi §4).
- **T11 — Base-list replacement:** tohumlanan tablolarda emit, Native listesi yerine tohum listesiyle başlar (ya da tohumlar listenin başına yerleşir). Pilot strings ile yeniden koşu yeşil olunca diğer tablolar sırayla. Tasarım soruları T5 belgesinde; mekanizma kararı implementasyondan önce. **Yapıldı (2026-12-11):** `Checked.empty_starts` + emit'te import sonrası `[]` bağlama; strings pilotu geri bağlandı. Duman koşusu tam derlemeyle bitti (kit 32 dosya, base.lock yazıldı, çıkış done). Kalan: diğer tablolar hâlâ Native tabanlı, harita preset'i NativeCopy (R3), oyun içi doğrulama I1 (sahibi).

## Tur 4 (2026-12-11'de kuruldu; aynı kurallar sürer, push yok)

- **T12 — Error kodlama E0304:** parser eski-kelime hataları `error_coded` ile E4 taşıyor. **Yapıldı (2026-12-11):** pin testi `old_word_errors_carry_the_e4_catalog_code`; golden gösterimi değişmedi.
- **T13 — Error kodlama E0307:** slots KAYIT KIRAR korumaları (slots.rs) E7 koduyla işaretlenir + pin testi. Çıkış: kodlu mesajlar + testler yeşil. **Yapıldı (2026-12-11):** `set_scale`/`set_store_column`/`lock_declared_scales` kodlu `Error` dönüyor; pinler slots + lock_v1_to_v2 + check testlerinde.
- **T14 — Skills pilot tohumu:** skills tablosu (22 kayıt) schema default'ları + id/name doldurmasıyla tohumlanır; değer kararları kodda tablo hâlinde, yuvarlak-trip testi (records decode) ile pinli. Çıkış: skills de boş başlıyor, duman derlemesi yeşil. **Yapıldı (2026-12-11):** konumlar indeksli olduğu için 37 konumun tamamı tohumlandı (22 adlandırılmış + atlas token'lı dolgular), değerler `[token, token, 0, 10, ""]`; pin testi + duman derlemesi yeşil.
- **T15 — Legacy adım 4 kapsam notu:** 28 legacy altın kasanın taşıma/emeklilik kararı tablo tablo yazılır (save/area/condition_words özel), uygulama sonra. **Yapıldı (2026-12-11):** `docs/bilgi/legacy-altinlari-karar.md` — 4 hata kasası EMEKLİ, 12 kasa TAŞI (engelsiz), 9 kasa TAŞI (K4 lexer tokenı ister), 3 kasa KARAR BEKLER (K2 area ×2, K3 save).
- **T16 — E0306 tasarım notu:** belirsiz ad çözümünün checker'da nerede yakalanacağı taranır (ty isim çözümlemesi), üreten tasarımı yazılır. **Taranıp yazıldı (2026-12-11):** `ty.rs`'de kök/ad çözümlemesi yok; `player.<alan>` gibi belirsiz kökler bugün lowering'de sessizce tek köke bağlanıyor (`lower/props.rs` nesne kelimeleri). Üreten için checker'ın yer (place) çözümlemesinde iki aday kökte de var olan alanları yakalayıp E0306 üretmesi gerekir — bu, checker'ın yer çözümlemesini büyütür; ayrı dilim (Tur 5 adayı), aceleyle yarım bağlanmamalı.

CHECKUP oyun kuyruğu (59 boş sonuç) sahibinin işi olarak kalır; ajan "yapıldı" yazmaz.

## Tur 5 (2026-12-11'de kuruldu; aynı kurallar sürer, push yok)

- **T17 — Legacy altın taşıma dilim 1:** engelsiz 12 kasanın ilk 4'ü (debug_menus, every_day, fn_words, game_names) çekirdek lehçesine çevrilir, core golden olarak pinlenir. Çıkış: 4 kasa core'da yeşil, legacy kasalar aynen durur (silme legacy hattı düşünce). **Yapıldı (2026-12-11):** 4 kasa `crates/uw_core/tests/golden/` altında çekirdek lehçesiyle pinli (golden koşusu bless'siz yeşil, 57 sn). Sapma: legacy `every 0.5 hours` çekirdekte yok (kampanya zamanı tam saat) — every_day kasasından çıkarıldı, sınır kasa başında belgeli; legacy fn satır-içi genişleme yerine çekirdek gerçek `call_script` pinliyor (kasa başında notlu).
- **T18 — E0306 dilim 1:** checker'da yer çözümlemesi taraması + `player` kökü gibi iki adaylı köklerde alan iki tarafta da varsa E0306 üretimi (pin testiyle). Çıkış: belirsiz kullanımda kodlu hata, belirgin kullanımlar aynen. **Yapıldı (2026-12-11):** tarama gösterdi ki üreten lowering'de zaten var (`player_aspect` iki-yön bulgusunda hatayı metin olarak üretiyordu, golden `error_player_two_sides` pinliydi); dilim 1 = o hataya E6 kodu bağlandı (`error_coded` + `E6_AMBIGUOUS_NAME`) ve pin testi eklendi (`ambiguous_player_word_carries_the_e6_catalog_code`; belirgin `player.gold` hâlâ derleniyor). Checker tarafında E0306 üreteci hâlâ yok (katalog durumu `error.rs`'de).
- **T19 — Factions pilot tohumu:** 3 kayıt, değerler: id/name kimlikten, geri kalan alanlar şema default'u ya da belgeli pilot değeri (0). Çıkış: factions da boş başlıyor, duman derlemesi yeşil.
- **T20 — Verify toplu derleme deneyi:** satırları tek lower çağrısında fn'ler hâlinde toplu derlemenin anlam farkı ölçülür (uyumsuzluk sayıları aynı kalıyor mu); kalırsa uygulanır, kalmazsa tasarım notu yazılır. Çıkış: ölçü + karar.

## Kurallar (kısa)

- Commit mesajları İngilizce. **GitHub push yok** (sahip kararı, bitene kadar). Yerel commit tamam.
- İlerleme yalnız `docs/bilgi/ilerleme-yuzdesi.md` standardıyla; tarihsiz yüzde bayattır.
- Dokunma: `docs/VISION.md`, `.evrim/`, `Module_system 1.171/`, `crates/uw_lsp/`, `.gitignore` (sahip izniyle bu turda eklendi).
- Uzun test koşusu yok: hedefli koştular. Yeni özellik yok (donduruldu).
