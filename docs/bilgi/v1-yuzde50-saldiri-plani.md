# V1 %50 Saldırı Planı — 100 ajan operasyonu

> Durum: saldırı planı (sahibi istedi, 2026-12-10). Başlangıç ölçüsü: **%34,6** (W8-7 kanıt yeniden denetimi, çekirdek %64,1; `docs/bilgi/ilerleme-yuzdesi.md`).
> Dalga 9 kanıt derinleştirdi ama başlık yeniden denetlenmedi — bu plan hesabı **%34,6 tabanından** yapar; dalga 9 artıları yedek paydır.
> Ölçü standardı bu dosyada değişmez: ağırlıklar `ilerleme-yuzdesi.md` §2 (toplam 100), kanıt merdiveni §3
> (audit .10 / iskelet+birim .30 / golden .60 / kit-derlemesi .80 / oyunda 1.00; "oyunda denenmedi" tavanı .80).
> **Hedef: %50 başlık.** Gereken artış **+15,4 puan**. Planlanan brüt artış **+24,5 puan** — sapma payı ~%9.
> Hesap oyun kanıtı **olmadan** da tutar (hedef krediler .60/.80 seviyesinde kilitli); sahibi oyun partileri bonus getirir.

## 1. Durak hesabı (nereden, nereye)

| Durak | Ağırlık | Mevcut kredi | Hedef kredi | Puan artışı | Sorumlu alt-dalga |
|---|---:|---:|---:|---:|---|
| S | 1 | .500 | .750 | +0,25 | A (S1/S2 oyun partisi prep) |
| A0 | 3 | .900 | .900 | 0 | — (oyun sınavı sahibi partisinde) |
| A | 4 | .242 | .400 | +0,63 | A + sahibi oyun partileri |
| B0 | 4 | .656 | .800 | +0,58 | A |
| B | 8 | .780 | .870 | +0,72 | A |
| C | 6 | .642 | .780 | +0,83 | A |
| E | 11 | .652 | .750 | +1,08 | A |
| D | 8 | .600 | .780 | +1,44 | A |
| **Çekirdek ara toplam** | **45** | | | **+5,53** | |
| F | 6 | .100 | .450 | +2,10 | B |
| G | 9 | .250 | .550 | +2,70 | B |
| H | 8 | .120 | .400 | +2,24 | C |
| I | 8 | .000 | .300 | +2,40 | C |
| J | 4 | .100 | .550 | +1,80 | D |
| K | 4 | .000 | .550 | +2,20 | D |
| L | 5 | .290 | .550 | +1,30 | D |
| M | 5 | .000 | .450 | +2,25 | E |
| N | 4 | .000 | .350 | +1,40 | E |
| O | 2 | .030 | .300 | +0,54 | E |
| **Planlanan brüt artış** | | | | **+24,46** | → %59,1 (tamamı tutarsa) |

Yalnızca **must-win** kümesi (her alt-dalgadan çekirdek şeritler) bile +15,4'ü karşılar; kalan şeritler tampon ve %55+ bandı içindir.
Kredi artışı yalnız kanıtla gelir: şerit "bitti" demez, altın/kit-derlemesi çıktısını gösterir; entegratör kapıda doğrular.

## 2. Koordinasyon (100 ajan nasıl koşar?)

- **5 alt-dalga × 20 şerit.** Her alt-dalga: dip hash kaydedilir → 20 şerit **ayrı dosya demetleriyle** koşar (kimse commit atmaz) →
  entegratör kapıları koşar (hedefli test → etkilenen paketler → tam kapı) → tema commit'leri → `HEAD:main` push → güvenli nokta.
- 100 şeridi aynı anda açmak cargo kilit kuyruğunu kilitler (dalga 7'de ölçüldü); 20'lik partiler ölçülebilir hızda koşar.
- Her şerit: tek cümle iş + dosya alanı + kanıt kapısı. Çakışan dosyalar (örn. `main.rs`, `build.rs`) tek şeride verilir, diğerleri spec yazar.
- **Sahibi oyun partileri** alt-dalga aralarında: her partide ~7 madde, her biri ≤2 dakika, CHECKUP'ta hazır sıra ile sunulur.
  Oyun kanıtı krediyi .80 tavanının üstüne (1.00) taşır ama %50 hesabı buna dayanmaz.
- **Önkoşul işleri (sahibi):** `kit_identity` bless (filtre hazır: `UW_BLESS_PROJECTS`), `.gitignore` wishlist onayı.
  Bunlar yapılmazsa kapı "tek kırmızı kit_identity" olarak kalır; %50 hesabını etkilemez.

## 3. Emniyet kuralları (her şeride aynı)

1. **Anayasa:** Dile mekaniğe özgü kelime girmez. Kervan probu emsaldir: kanıt, örnek modda UW ile yazılır; dil genel kalır.
2. Kanıt disiplini: golden yoksa kredi yok; bless yalnız sınıflandırılmış farkta, entegratör okur.
3. Veri kaybı sınıfı işler (kilitler, kayıt göçü) bağımsız testle; sessiz clamp/skip yasak.
4. `crates/uw_lsp/` **yasaklı alan** (AGENTS.md) — L1/L2 şeritleri aşağıda ikame işlerle tanımlı; yasak sahibi kaldırmadan LSP şeridi açılmaz.
5. Commit mesajları İngilizce; push entegratörün, test yeşilse (bilinen istisna `kit_identity`).

## 4. Alt-dalga A — Çekirdek kanıt derinleştirme (20 şerit)

| ID | Durak | İş | Dosya alanı | Hedef kanıt |
|---|---|---|---|---|
| SAL-A01 | B0 | Mint-death kalan pin siteleri (inline/props/text_runs kaçış-duyarlı hooklar) | `regalloc.rs`, `lower/{inline,props,text_runs}.rs` | golden .60 |
| SAL-A02 | B0 | Regalloc adlandırılmış altınları (`regalloc_window` ailesi) | yeni golden kasaları | golden .60 |
| SAL-A03 | B0 | Checker tek kaynak: build gate + `uw check` tek döngü (Problem'a code/severity) | `core_build.rs`, `build.rs`, `check.rs` | kit .80 |
| SAL-A04 | B | Scale altın genişletme (setter aileleri tek tek) | yeni golden kasaları | golden .60 |
| SAL-A05 | B | Fn-yerel `list of text` depo | `lower/lists.rs`, `lower/mod.rs` | golden .60 |
| SAL-A06 | B | Fn-yerel `list of pos` (4-sütun) | `lower/lists.rs`, `lower/mod.rs` | golden .60 |
| SAL-A07 | B | B-fnv: fonksiyon değeri tasarımı (probe sonucu sonrası spec + parser iskeleti) | `docs/bilgi/` tasarım + `parse.rs` spec | audit .30 |
| SAL-A08 | B | Text-window ignored testleri kanıtla aç | `uw_core/tests/` | golden .60 |
| SAL-A09 | C | C5.2 kalan default'lar: kit ifadesi olan alanlar atlas taramasıyla | `uw_atlas`, şema testleri | golden .60 |
| SAL-A10 | C | C-ui deneyi prep'i (sim senaryosu + CHECKUP maddesi) | `uw_sim/tests/`, CHECKUP | audit .30 |
| SAL-A11 | C | `Item::Ui` kaldırma (kalan kullanıcı = 0 kanıtı + silme) | `parse.rs`, `lower/ui.rs` | golden .60 |
| SAL-A12 | D | Motor-nesnesi wait (`for a in agents` + wait) | `flow_plan.rs`, `stmt.rs`, `flow.rs` | golden .60 |
| SAL-A13 | D | İç içe flow çağrılarında kopya adresleme (`wait f()` kopya üzerinden) | `flow.rs` | golden .60 |
| SAL-A14 | D | D3k-c oyun deneyi prep'i (W2 interval-0 + mission-bound sim senaryoları) | `uw_sim/tests/` | audit .30 |
| SAL-A15 | E | `uw_check` şema okuyucu taşıma (E14 devamı) | `uw_check`, `uw_record_patch` | golden .60 |
| SAL-A16 | E | Legacy emeklilik envanteri (kalan kullanıcılar + silme sırası belgesi) | `docs/bilgi/` | audit .30 |
| SAL-A17 | B0 | Span'li literal Types tablosu (checker yan tablosu) | `ty.rs`, `check.rs` | golden .60 |
| SAL-A18 | C | Troop partial-bits downstream pin'i (`uw_record_patch` testi) | `uw_record_patch` tests | golden .60 |
| SAL-A19 | B0 | `Scaled` modu kararı (kaldır ya da belge+testle kilitle) | `lower/mod.rs`, `ty.rs` | golden .60 |
| SAL-A20 | — | SAL-A doğrulama koşumu (tam workspace kapısı sayısı + rapor) | salt-okunur | kapı |

## 5. Alt-dalga B — F + G: okuma ve döküm (20 şerit)

| ID | Durak | İş | Dosya alanı | Hedef kanıt |
|---|---|---|---|---|
| SAL-B01 | F | F3 akış+koşul görünümü (`try_/eq/ge/this_or_next` → `if/or/not`) | `uw_core/src/view.rs` | golden .60 |
| SAL-B02 | F | F4 atama/aritmetik görünümü (`val_*`/`store_*` → `let`/`+=`) | `view.rs` | golden .60 |
| SAL-B03 | F | F5 `call_script` görünümü (20 gerçek Native çağrısı) | `view.rs` | golden .60 |
| SAL-B04 | F | F6 slot görünümü (`x.<slot_adı>`) | `view.rs` | golden .60 |
| SAL-B05 | F | F7 döngü görünümü (`try_for_*` → `for`) | `view.rs` | golden .60 |
| SAL-B06 | F | F8 metin/konum blokları görünümü + kaçış | `view.rs`, `view_text.rs` | golden .60 |
| SAL-B07 | F | F9 `kit_ops()` düzeltmesi (30 op params) + probe genişletme (363 kelime) | `coverage.rs`, `kit_ops` | golden .60 |
| SAL-B08 | F | F10 kayıt bütünü görünümü (menü/diyalog tek görünüm) | `uw_cli/src/view.rs` | golden .60 |
| SAL-B09 | F | F11 `uw view --verify` corpus altkümesi | `uw_cli`, `view_corpus` test | kit .80 |
| SAL-B10 | F | F12 belge (CORE-v0 "Reading Native" + kılavuz) | `docs/dil/`, kılavuz | audit .30 |
| SAL-B11 | G | G1 klasör düzeni çekirdek biçimi (27 tablo yolu) | `uw_decomp/src/project/` | golden .60 |
| SAL-B12 | G | G3a `Stmt::Attempt` çekirdeğe (parser+check+lower, `require` kararı) | `ast.rs`, `parse.rs`, `lower/` | golden .60 |
| SAL-B13 | G | G3b `for` parser-teach (eski okuyucu bare-var + `a..b`, ×1000 ölçek kararı) | `uw_syntax` | golden .60 |
| SAL-B14 | G | G3c decomp yazıcıları çekirdek biçime (attempt/for aileleri) | `uw_decomp/src/decompile.rs` | golden .60 |
| SAL-B15 | G | G4 `uw roundtrip` çekirdek ayrıştırıcıya | `roundtrip.rs` | kit .80 |
| SAL-B16 | G | G5 geri derleme anlam ölçümü (Native vs dökülmüş, fark sınıfları) | `uw_cli/tests/` | kit .80 |
| SAL-B17 | G | G6 karışık kip (`base=native` + dökülmüş altküme) | `uw_decomp/project/` | golden .60 |
| SAL-B18 | G | G7 bağ denetimi (silinen dosyaya bağlılar hatası) | `uw_cli/src/impact.rs` | golden .60 |
| SAL-B19 | G | G8 eski test girdileri çekirdeğe (`grep uw_syntax::` envanteri) | `uw_cli/tests/` | golden .60 |
| SAL-B20 | G | G9a silme öncesi kullanıcı envanteri (kalan satır satır liste) | salt-okunur rapor | audit .10 |

## 6. Alt-dalga C — H + I: motor tamamlama ve boş taban (20 şerit)

| ID | Durak | İş | Dosya alanı | Hedef kanıt |
|---|---|---|---|---|
| SAL-C01 | H | H1 kalan işlemler (`skipped` listesi kapatma) | `uw_core/src/view.rs` çevresi | golden .60 |
| SAL-C02 | H | H2 kaçış kapısı tamamlama (UW adı bağlama + uyarı) | `lower/ms.rs` | golden .60 |
| SAL-C03 | H | H3 `ti_*` altınları grup 1 (spawn/hit/scene_prop) | yeni golden kasaları | golden .60 |
| SAL-C04 | H | H3 `ti_*` altınları grup 2 (mission/game tetikleri) | yeni golden kasaları | golden .60 |
| SAL-C05 | H | H3 `ti_*` altınları grup 3 (kalan kancalar) | yeni golden kasaları | golden .60 |
| SAL-C06 | H | H4 presentation overlay tam liste (listbox/entry dahil) | `std/ui.uw` + golden | golden .60 |
| SAL-C07 | H | H5 `uw_sim` kapsam listesi (sınıf sınıf senaryolar) | `uw_sim` tests | golden .60 |
| SAL-C08 | H | H6 sıcak yol sayaç/maliyet raporu (`--debug` sayaçları) | `uw_cli` | golden .60 |
| SAL-C09 | H | H7 belge (escape hatch + events by table) | `docs/dil/` | audit .30 |
| SAL-C10 | I | I1 deney prep'i (boş taban çökme/required listesi, sahibi oyunu) | CHECKUP + `docs/bilgi/` | audit .30 |
| SAL-C11 | I | I2 `base: empty` derleme yolu | `core_build.rs` | golden .60 |
| SAL-C12 | I | I3 hardwired yer tutucu üretimi (61 kayıt) | `core_build.rs` | golden .60 |
| SAL-C13 | I | I4 `game_*`/`native()` boş tabanda | `core_build.rs`, tyr | golden .60 |
| SAL-C14 | I | I5 `raw` alan tipleri (faction relations vb.) | şemalar + `ty.rs` | golden .60 |
| SAL-C15 | I | I6 sıfırdan `new` grup 1 (ref_tag'siz tablolar) | örnek mod + golden | golden .60 |
| SAL-C16 | I | I6 sıfırdan `new` grup 2 (kalan tablolar) | örnek mod + golden | golden .60 |
| SAL-C17 | I | I7 adlı kümeler boş tabanda (18 asker örneği) | örnek mod | golden .60 |
| SAL-C18 | I | I8 dünya ilişkileri bağ denetimi | `uw_cli` impact | golden .60 |
| SAL-C19 | I | I9 karakter/parti tanımı (bits + inventory) | örnek mod + golden | golden .60 |
| SAL-C20 | I | I10 harita ön ayarı + I11 belge | `core_build.rs`, `docs/dil/` | audit .30 |

## 7. Alt-dalga D — J + K + L: varlık, kütüphane, araçlar (20 şerit)

| ID | Durak | İş | Dosya alanı | Hedef kanıt |
|---|---|---|---|---|
| SAL-D01 | J | J1 `assets.lock` + ad doğrulama (çakışma = hata) | `assets.rs`, lock | golden .60 |
| SAL-D02 | J | J2 BRF ad okuyucu (`brf_names`, fixture altın) | `uw_emit` yanı | golden .60 |
| SAL-D03 | J | J3 şemalarda varlık alanları (`kind="asset"`) | `kit-meta/records/*.toml`, `ty.rs` | golden .60 |
| SAL-D04 | J | J4 sounds/music dosyadan (yalnız başvurulan) | `core_build.rs` | kit .80 |
| SAL-D05 | J | J5 sahne kopyası + `new scene` bağlama | `core_build.rs`, örnek | golden .60 |
| SAL-D06 | J | J6 çıktı klasörü tam (Resource/SceneObj/Sounds/Music, hash-skip) | `build_project.rs` | kit .80 |
| SAL-D07 | J | J0 deney prep'i (sahibi: mesh yükleme sırası/adlandırma) | CHECKUP | audit .30 |
| SAL-D08 | K | `std/time.uw` (saat yardımcıları) | `std/time.uw` | golden .60 |
| SAL-D09 | K | `ui.list_view` (listbox semantiği kanıtlanırsa; yoksa dürüst ret) | `std/ui.uw` | golden .60 |
| SAL-D10 | K | `ui.table`/`settings` bileşenleri tamamlama | `std/ui.uw` | golden .60 |
| SAL-D11 | K/L | `std/debug.uw` oyun-içi hata menüsü (L8; modcu kodu) | `std/debug.uw` | golden .60 |
| SAL-D12 | L | L3 `uw explain` çekirdeğe bağlama (kalan L3k yayılımı) | `anlam.rs`, hata yolları | golden .60 |
| SAL-D13 | L | L5 `uw tried` yazma yolu (CHECKUP satırı, veri kaybı testi) | `uw_cli` | golden .60 |
| SAL-D14 | L | L1' ikame: diagnostics JSON sözleşme kilidi (LSP öncesi zemin) | `uw_cli/tests/` | golden .60 |
| SAL-D15 | L | L2' ikame: tamamlama verisi (`uw words --core` alan/konum genişletme) | `words.rs` | golden .60 |
| SAL-D16 | L | L4 `uw install-editor` komutu (pack.py tek komuta) | `uw_cli`, `editors/` | golden .60 |
| SAL-D17 | L | L9 LLM ölçümü prep'i (3 görev paketi; koşum sahibi/modeller) | `docs/bilgi/` | audit .10 |
| SAL-D18 | J | J7 terrain (yalnız J-D2 olumluysa; olumsuzsa `[-]` kaydı) | araç prep | audit .30 |
| SAL-D19 | K | `std/math.uw` genişletme (kalan genel yardımcılar) | `std/math.uw` | golden .60 |
| SAL-D20 | — | SAL-D doğrulama koşumu (build+assets+std tam kapı) | salt-okunur | kapı |

## 8. Alt-dalga E — M + N + O + kanıt toplama (20 şerit)

| ID | Durak | İş | Dosya alanı | Hedef kanıt |
|---|---|---|---|---|
| SAL-E01 | M | M1 `save_effect` 16 satır tablosu | `uw_cli/tests/save_effect.rs` | golden .60 |
| SAL-E02 | M | M2 `$uw_save_schema` yazımı + S1 prep'i | `lower/` game_start zinciri | audit .30 |
| SAL-E03 | M | M3 `merge_variables` testi | `uw_core/tests/` | golden .60 |
| SAL-E04 | M | M4 kayıt etkisi raporu + `--save-break-ok` | `build.rs` | golden .60 |
| SAL-E05 | M | M5 belirlenimcilik testi (iki derleme bayt-aynı + yol taraması) | `uw_cli/tests/` | golden .60 |
| SAL-E06 | M | M6 tick raporu (statik üst sınır + `uw_sim` sayacı) | `lower/`, `uw_sim` | golden .60 |
| SAL-E07 | M | M7 fuzz smoke hedefleri (parse + lock okuyucu) | `uw_core/fuzz/` | golden .60 |
| SAL-E08 | M | M8 ölçek: 3 gerçek sistem tek projede + derleme süresi kaydı | örnek proje | golden .60 |
| SAL-E09 | M | M9 `migrate` kelimesi (yalnız M-D2 olumluysa) | parser + `uw_sim` | golden .60 |
| SAL-E10 | N | N1 pilot iskelet (`examples/pilot`) | örnek mod | audit .30 |
| SAL-E11 | N | N4 öğretici grup 1 (menü/diyalog/when/wait) | `docs/ogretici/` | golden .60 |
| SAL-E12 | N | N4 öğretici grup 2 (class/override/std/varlık) | `docs/ogretici/` | golden .60 |
| SAL-E13 | N | N5 paket `[deps]` çözümü (rev zorunlu) | `uw_cli/src/deps.rs` | golden .60 |
| SAL-E14 | N | N6 dış kullanıcı görevi prep'i (1 saatlik paket) | `docs/` prep | audit .10 |
| SAL-E15 | O | O0.1 coverage %100 eşiği ölçümü (eksik listesi) | `coverage.rs` ölçümü | audit .30 |
| SAL-E16 | O | O0.2 parite_1: Diplomacy temsilî sistem kit-derleme testi | `examples/parite_1/` | kit .80 |
| SAL-E17 | O | O0.5 kaçış kapısı goldenları (`raw_escape_*`) | yeni golden kasaları | golden .60 |
| SAL-E18 | — | Kanıt toplama: coverage gold taraması (CHECKUP Sonuç satırları) | `docs/coverage-gold.txt` | audit |
| SAL-E19 | — | Kanıt yeniden denetimi + başlık hesabı (entegratör) | `ilerleme-yuzdesi.md` | ölçüm |
| SAL-E20 | — | Kapanış: DEVIR/PROGRESS/README + verim analiz + güvenli nokta | docs | belge |

## 9. Sahibi oyun partileri (her alt-dalga sonu, ~7 madde × 2 dk)

1. **A sonu:** S1 alan+liste+kayıt+wait ekle-yükle; B-fnv probu; C-ui ekranı; D3k-c görev ortası kaydet/yükle.
2. **B sonu:** F-1 köy menüsünü `uw view` çıktısından anlat; dökülmüş Native ile bir savaş + kaydet/yükle.
3. **C sonu:** Boş taban açılışı (I10); kendi `ti_*` kancası oyunda; presentation galeri bakımı.
4. **D sonu:** Kendi modelli kılıç (J-1); kendi müziğin (J-2); küçük harita (J-3); std debug menüsü.
5. **E sonu:** Pilot dilim tam akış (N-1); S1 tam tur; W2 tick deneyi; kit bless + alfa kararı.

## 10. Riskler ve dürüst notlar

- **Oyun tavanı:** Kanıt merdiveninde "oyunda denenmedi" .80 ile tavanlanır; hedef kredilerin çoğu .60 (golden) seviyesinde
  tanımlı — %50 hesabı sahibinin oynamasına **bağımlı değildir**. Oyun partileri %52+ bandını açar.
- **`uw_lsp` yasağı:** AGENTS.md `crates/uw_lsp/`'yi dokunulmaz sayar; L1/L2 yukarıda ikame işlerle yazıldı.
  Gerçek LSP şeridi ancak sahibi yasağı kaldırırsa açılır (L'ye +.30 daha).
- **Kit bless:** Entegrasyon yeşili `kit_identity` hariç tutulur (bilinen istisna); sahibi bless yaparsa kapı tam yeşil olur.
- **Dilin donması (O):** Bu operasyon O1-O5'i **kapsamaz** (CORE-v1 dondurma L/N sonrasıdır); O kredisi yalnız
  O0.x kapı ölçümlerinden gelir. %50, v1'in bittiği anlamına gelmez — kapı ölçütleri ayrıdır.
- **Paralel şerit gerçeği:** 20 şeritlik partilerde bile cargo kilit kuyruğu yaşanır; her alt-dalga ayrı base hash ile başlar,
  çözen şerit olursa güvenli noktadan dönülür.
