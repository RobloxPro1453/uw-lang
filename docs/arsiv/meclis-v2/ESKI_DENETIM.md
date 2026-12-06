# Eski denetim: doğru sanılan ama yanlış ya da yarım çıkanlar (Büyük Meclis 2, 2026-11-29)

> Sahibinin sözü: "Şimdiye kadarki her şey %100 doğru ya da çalışır değil; eskiyi %100 doğru kabul etme." Bu liste
> kanıt dalgası (`calisma/E1/`), koltuklar (`E2/`), çapraz sorgu (`E3/`) ve durak masalarında (`E5/`) bulunan, başkanın
> dosyadan doğruladığı ya da en az iki ajanın bağımsız gördüğü bulgulardır. **Ağırlık:** 🔴 canlı veri/kayıt bozulması ·
> 🟠 sessiz yanlış davranış · 🟡 yanlış belge/ölçü. Düzeltmenin yeri `docs/ROADMAP.md` adım kimliğiyle.

## 🔴 Canlı hatalar (bugün sahibinin kaydını bozabilir)

| # | Bulgu | Kanıt (dosya:satır) | Düzeltme |
|---|---|---|---|
| K1 | UW listeleri ve asker alanları Native'in asker-asker **ilişki dizisiyle** çakışıyor. Native ilişkiyi `troop_set_slot(asker1, asker2_id + 0, …)` ile yazar; dizi slot 0'dan `trp_heroes_end` (463) e kadar. UW `uwlist_*` slotları `trp_player` üstünde 162..253; yoldaşlar 194+, lordlar 210+. Yoldaşla konuşunca liste bozulur, listeye yazınca ilişki bozulur; ikisi de kayda gider. | `Module_system 1.171/module_constants.py:950-953`; `module_scripts.py:40387-40394`; `examples/alex/slots.lock` `[troop]`; `crates/uw_core/src/lower/mod.rs:536-543, 812-823` | A0: UW verisi `uwstore_*` gizli askerlerine (sütun düzeni), nesne alanı tabanı kit taramasından |
| K2 | UW'nin "kendi" dediği metin yazmaçları `s60-67` ve konum yazmaçları `pos56-63` Native'de kullanılıyor: Native diyaloglar `s64-67`'ye "my Lord/Sir" hitabını yazar ve sonraki satırlar okur; `pos63` bir görevde bloklar arası kalıcı. UW kodu Native diyaloğunun ortasında metin üretirse hitap bozulur. | `lower/mod.rs:455, 3005, 3075` ("compiler's own" yorumu yanlış); `module_dialogs.py:152-162` (dosyada `s64-67` 95 satır); `module_scripts.py:18580` ("Do not change pos63"); kit `s60-67` 182 satır, `pos60-63` 33 satır; yalnız `reg52-59` gerçekten boş | A0 + B: yazmaç havuzu kitten ölçülür; `s64-67`, `pos63` yasak; Deney 14 (`s68+`) |
| K3 | Değirmen alanı `party.mill` slot 250'de; Native `slot_town_trade_good_prices_begin = 250`. Köyde değirmen kurmak o köyün ilk ticaret malının fiyat çarpanını ezer, kayda gider. `highest_slot` yalnız adlı `slot_party_*` sabitlerini sayıyor, `begin + ofset` dizilerini görmüyor. | `examples/alex/slots.lock:19`; `module_constants.py:540`; `module_scripts.py:3742-3745`; `lower/mod.rs:538` | A0: `kit-meta/slot_bases.toml` (adlı sabitler ∪ `begin + max ofset`) |
| K4 | `player.agent.speed` bir **konum yazmacını** sayı gibi kopyalıyor (`assign "$uw_main_total", pos56`): getter `position_no` hedefli. | `calisma/E1/06-view-kapsam.md:74` | B: `pos` türü, `pos`→`number` ataması hata |

## 🟠 Sessiz yanlış davranış

| # | Bulgu | Kanıt | Düzeltme |
|---|---|---|---|
| S1 | Bilinmeyen tür sessizce "sayı" sayılıyor; ×1000 dönüşümü iki atama yolunda farklı (`assign_var` vs `assign_field`). | `lower/mod.rs:2779`, `:2814` (`_id`/`_no` ad sezgisi), E1/02 (c) | B0: `ty.rs` + `check.rs`, bilinmeyen = hata |
| S2 | Metin yazmaç havuzu 8'li döner: 9. metin 1.'yi sessizce ezer. | `lower/mod.rs:3077` | B: havuz taşması derleme hatası |
| S3 | Zincir karşılaştırma `a < b < c` sessizce `(a<b)<c`. | `crates/uw_core/src/parse.rs:861-877` | B: hata |
| S4 | 3'ten fazla ondalık sessizce kesiliyor; sayıya yapışık birim kelimesi anlamı değiştiriyor (`3 day`). | `lex.rs:261, 301` | B: hata |
| S5 | `uw build --debug` çekirdek projede sessizce yok sayılıyor. | E1/12 A4 | A1 (araç adımı) |
| S6 | `on mission.*` "adı `multiplayer_` ile başlamayan her şablona" ekleniyor: Native'in adlandırma geleneği Rust'ta; sıfırdan modda yanlış şablona tetik. | `crates/uw_cli/src/core_build.rs:35, 217-233` | A0 / C: şablon seçimi veriden |
| S7 | Görev olayı yanlış tabloda (`on mission.init_item` gibi) hatasız derlenip hiç tetiklenmiyor. | E1/03 (a); `header_triggers.py` "can only be used in" | A0: olay–tablo eşlemesi |
| S8 | `new … like troop.x` yolun yalnız son parçasını tutuyor (`like troop.a` = `like a`). Kayıt gövdesi ham metin; `uw_core` eski ön yüzü (`uw_syntax`) çağırıyor. | `parse.rs:400-432`; `core_build.rs:282-295` | C: kayıt literal'i UW ifadesi |
| S9 | `screen`/`menu` içindeki `on x(a: agent)` tür bilgisi sessizce atılıyor. | `parse.rs:331` (`ast::ScreenOn` `..`) | C: `new presentation` |
| S10 | Kaynağı `uw_runtime.py` içindeki kit adımı hataları "uw bug" diye çıkıyor, kaynak satırı yok. | E1/05 (c) | E: `Patch.origin` sarmalayıcıya |
| S11 | Hardwired listesi eksik: menü 1 `start_phase_2`, 15 sabit diyalog durumu, bütün animasyonlar yok. Sıfırdan modda motor yanlış menüyü açar. | `kit-meta/hardwired.toml`; `module_animations.py:77`; `process_dialogs.py:68`; `ID_menus.py:2` | A0 |
| S12 | `after` hata mesajı yasak kavramı öneriyor ("use a cooldown"); `cooldown` hâlâ ayrıştırılıyor; `lib.rs:178` yorumu `disable(native.character_creation)` örneği veriyor; `alt` takma adı belirsiz (sol/sağ). | `lower/mod.rs:2176-2177`; `ast.rs:87-88`; `parse.rs:534-552`; `lib.rs:178`; `kit-meta/core/properties.toml:43-53` | A0-b |
| S13 | `ui.bar`/`ui.text` derleyici kelimesi; renk, boyut, çapa adları Rust'ta (tasarım kararı derleyicide). | `lower/ui.rs:29, 41-42, 103, 108, 124, 169, 244-251` | C: `std/ui.uw` |

## 🟡 Yanlış ya da eskimiş belge, yanlış ölçü

| # | Bulgu | Kanıt | Düzeltme |
|---|---|---|---|
| B1 | **"28 tablo"** hiçbir yerde doğrulanmadı; kit şemaları ve atlas **27** tablo. | `kit-meta/records/*.toml` (27 dosya); AGENTS.md, `docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md`, eski ROADMAP | Bu meclis belgeleri 27 yazar; AGENTS.md düzeltildi; TEFTİŞ arşiv notu |
| B2 | `uw coverage` 1013/1060 "%95,6 ulaşılabilir" yalnız "bir kelime bu işlemi adlandırıyor" demek; derlenerek kanıtlanan 663, altın testle kanıtlanan 7, oyunda kanıtlanan 0. | `crates/uw_cli/src/coverage.rs`; E1/06, E1/07 | Dört ayrı rakam kuralı (O durağı, KARARNAME) |
| B3 | `uw view` F-adımı yüzdeleri yanlış: atama ~%21 (eski %35), döngü %1,8 (eski %12), `call_script` %4,3 (eski %18), slot %7,6 (eski %15); asıl kalan koşul/akış %35,6. | E1/06 | Yeni ROADMAP F |
| B4 | Değirmen "derleyici şüphelisi" (eski A3.1) büyük olasılıkla yanlış: üretilen koşul doğru (`store_troop_gold` → `ge 500000` → `has_mill` `eq 0`); sınavın kendisi geçilemez: Alex 400 altınla başlıyor, seçenek 500 istiyor (Warband koşulu tutmayan seçeneği gizler). | `target/uw-build/alex/staging/module_game_menus.py:77-93`; `examples/alex/main.uw:20`; `features/mill.uw:19` | A4: önce `--debug` ile altını göster, sonra sınav düzeltmesi (sahibinin onayıyla) |
| B5 | TEFTİŞ "metin içi ifade hata veriyor" ve "yalnız sayısal `for`" diyor; ikisi de yapılmış (CORE-v0 §4/§6, D5). | `docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md`; CORE-v0 | TEFTİŞ yerini DIL_V1'e bırakır |
| B6 | CORE-v0 §3 grameri eksik: `import`, `screen`, `menu`, `extend`, `new … like`, `talk/reply`, `global.`, üst düzey `let`, `list[N]` gramerde yok; anahtar kelime listesi ~16 kelime eksik; "`..` yalnız `var` içinde" yanlış; §3'te `while` deyim deniyor ama kodda yalnız madde. | E1/01 (b) 1-9 | DIL_V1 §3 tam EBNF |
| B7 | `uw_syntax` "emekli olabilir" sanılıyordu; `new … like` ona dayanıyor ve `uw_check` 151 yerde, `uw_decomp`, `uw_cli` (`build.rs`, `core_build.rs`, `roundtrip.rs`, `words.rs`) ve 5 test dosyası kullanıyor. | `core_build.rs:282-295`; E5/G3, E5/G4 | Emeklilik iki adım: E14 (köprü + göç testi), G9 (silme, ölçüt grep = 0) |
| B8 | PROGRESS'teki test sayısı (578) eski: bu meclis başında `cargo test` 646 geçti, 0 düştü, 1 yok sayıldı. | 1. pencere komut çıktısı (DURUM.md) | PROGRESS yeni kayıt |
| B9 | Eski ROADMAP E'nin bağımlılığı "D" idi; E D'ye dayanmıyor (yalnız B'nin değer modeline). D'nin akış çerçevesi ise C'nin etkinlik modeline ve U9 depoya dayanıyor. | CATISMA M5; E3/1-sorgu | Yeni sıra: A0 → A → B → C → E → D → … |
| B10 | Eski kayıt uyumu yalnız M durağında ölçülecekti; A–L boyunca her durak sessizce kayıt kırabilirdi. Testler numara kararlılığını ölçüyor, Native ile çakışmayı ölçmüyor (K1 bu yüzden kaçtı). | `crates/uw_core/tests/slots_lock.rs:41-74`; E3/6-sorgu | Gerileme setine S1 adımı (her durak) + "UW ataması Native aralığında 0" testi |
| B11 | `docs/meclis/DEVIR.md` "2. aşamanın karar belgesi `docs/arsiv/meclis-v1/` altında" diyordu; TASARIM `docs/meclis/v2/` dedi. | DEVIR (eski), TASARIM | Belgeler `v2/` altında |

## Doğrulanıp doğru çıkanlar (güven tazelendi)

- `uw_runtime.py` ezme ilkeleri gerçekten hazır: `replace_field` :110, `replace_body` :115, `prepend_ops`/`append_ops`
  :119-123, `change_option` :257 (E1/05, koltuk 1 sorgusu).
- `reg52-59` Native'de kodda hiç kullanılmıyor: UW'nin metin-içi sayı yazmaçları için seçim doğru.
- Kalıcı metin (`var title: text` = gizli asker adı) zaten çalışıyor (`lower/mod.rs:591-608`); "metin saklanamaz" yalnız `let`/alan için doğruydu.
- Kitin `temp_array_*` gizli asker deyimi (`module_troops.py:1788-1791`) var; `uwstore_*` deposu motorun kendi kalıbı.
- Sınava özel kod dalı derleyicide yok (koltuk 7 taraması: 0).
