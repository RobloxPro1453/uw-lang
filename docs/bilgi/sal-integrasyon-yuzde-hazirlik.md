# SAL entegrasyon yüzde hazırlığı — işlem sonrası yeniden-denetim taslağı (GEÇİCİ, entegratör kesinleştirir)

> **Durum: hazırlık taslağıdır, başlık değildir.** Son yüzdeyi yalnız entegratör,
> kapıları koştuktan sonra `docs/bilgi/ilerleme-yuzdesi.md` §6'ya yazar. Bu dosya o
> satırın girdisidir; `ilerleme-yuzdesi.md` ve `docs/HARITA.md` bu şeritte değiştirilmedi.
> Yöntem: `ilerleme-yuzdesi.md` §2 (ağırlıklar) + §3 (kanıt merdiveni); taban dökümü
> `sal-e19-yeniden-denetim.md` §3.3 (%34,6, taban `6db0324`); şerit listesi
> `v1-yuzde50-saldiri-plani.md` §4–8. Ölçüm: **çalışma ağacı** (HEAD `6db0324` +
> commit'siz şerit işi), bu turda koşulan python/git komutlarıyla; **cargo koşulmadı**
> (kilit meşgul) — geçen test sayısı bu dosyada yoktur, `#[test]` yalnız oluşum sayısıdır.

## 1. Ölçülen sayılar (bugün, çalışma ağacı)

Taban: HEAD `6db03240f9fe892ce03f43d781abde46f30c36a6` (`git rev-parse HEAD`).
Çalışma ağacı kirli: `git status --short` **264** satır (109 ` M`, 3 ` D`, 152 `??` —
bu turda sayıldı). Aşağıdaki sayılar bu ağaçtandır; HEAD farkı ayrıca yazılıdır.

### 1.1 Golden kasalar (`crates/*/tests/golden/*/input.uw`)

| Ölçüm | Değer | Yöntem |
|---|---:|---|
| Çalışma ağacı toplam | **222** (uw_core 194 + uw_cli 28) | `pathlib.Path('.').glob('crates/*/tests/golden/*/input.uw')` |
| HEAD toplam | 153 (uw_core 125 + uw_cli 28) | `git ls-tree -r --name-only HEAD` desen sayımı (E19 §3.2 ile aynı değer) |
| HEAD'e göre yeni kasa | **70** | küme farkı (çalışma − HEAD) |
| HEAD'e göre silinen kasa | 1: `uw_core/tests/golden/hud_two_features/` | küme farkı; silinmenin nedeni entegratör teyidine bırakıldı (K4) |
| Eksik kasa (input var, `expected*` yok) | **0** | dizin taraması: 194 core + 28 cli dizininin hepsinde `input.uw` + ≥1 `expected*` |

Yeni 70 kasanın ailesi (bu turda sayıldı): `ti_g1_*` 12, `ti_g2_*` 5, `ti_g3_*` 11,
`raw_escape_*` 16, `regalloc_*` 5, `scale_*` 4, diğer 17 (`attempt_require`,
`char_party_i9`, `empty_named_sets`, `empty_new_g1`, `empty_new_g2`, `error_ui_old`,
`flow_engine_wait`, `fn_local_pos_list`, `fn_local_text_list`, `ms_bind`,
`overlay_full`, `scene_new_j5`, `std_math_expand`, `std_time`,
`ui_list_view`, `ui_settings`, `ui_table`).

### 1.2 `covers:` etiketleri (ayrı eksen; başlığa toplanmaz)

Etiket kuralı: yalnız satır-başı `// covers: <hücre>` sayıldı; metin içinde geçen
`` `covers:` `` sözleri (ti_g3 red kasalarındaki dürüst-ret notları) etiket sayılmadı.

| Ölçüm | Değer |
|---|---:|
| Ayrı hücre (çalışma) | **57** = `op.*` 14 + `hook.ti_*` 32 + `game_hook.game_start` 1 + tablo-eylem 10 |
| Etiket oluşumu / etiketli dosya | 95 oluşum / 47 dosya |
| Ayrı hücre (HEAD) | 28 = op 14 + `hook.ti_*` 3 + game_hook 1 + tablo-eylem 10 (bu turda `git show HEAD:` ile yeniden ölçüldü; `sal-e19` §3.2 ile aynı) |
| Fark | **+29 hücre, tamamı `hook.ti_*`** (3 → 32) |

`docs/coverage-gold.txt` yorum-dışı satır: **3** (`menus.new`, `hook.ti_on_agent_spawn`,
`op.display_message`) — HEAD ile aynı, bu turda değişmedi. Altın hücre üçlüsünün
(golden + doluluk + altın satırı) madde madde doğrulanması entegratöründür (K6);
kapsama oranı başlığa eklenmez (`ilerleme-yuzdesi.md` §3).

### 1.3 ROADMAP kutuları — **HEAD ile aynı** (şeritler kutu kapatmadı)

`git diff --name-only HEAD -- docs/ROADMAP.md` çıktısı boştur (bu turda ölçüldü):
kutular tabandaki gibidir. Satır-başı sayım (bu turda):

| Dosya/bölüm | `[x]` | `[ ]` | `[~]` |
|---|---:|---:|---:|
| `docs/ROADMAP.md` toplam | 43 | 76 | 1 |
| `docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md` | 53 | 0 | 0 |
| S | 2 | 2 | 0 |
| A0 (ana dosya; 53 kapanış arşivde) | 0 | 0 | 0 |
| A | 1 | 21 | 1 |
| B0 | 2 | 4 | 0 |
| B | 6 | 8 | 0 |
| C | 4 | 12 | 0 |
| E | 18 | 9 | 0 |
| D | 7 | 8 | 0 |
| F, G, H, I, J, K, M, N (madde yok) | 0 | 0 | 0 |
| L | 3 | 7 | 0 |
| O | 0 | 5 | 0 |

Sonuç: durak kredilerindeki artışların tamamı **açık maddelere kısmi kredi**dir;
kapanan kutu yoktur. Entegratör madde kapılarını tek tek denetlemeden hiçbir
kısmi kredi kesinleşmez (K2).

### 1.4 CHECKUP `Sonuç:` yuvaları — yeni yuvalar var, **yeni dolu sonuç yok**

Sınıflandırma bu turda aynı yöntemle (bağımsız `- **Sonuç**` satırları + numaralı
madde içi `Sonuç:`) hem HEAD'de (`git show HEAD:docs/CHECKUP.md`) hem çalışma
ağacında koşuldu:

| | Toplam yuva | Dolu | Boş |
|---|---:|---:|---:|
| HEAD bağımsız (`- **Sonuç**`) | 7 | 4 | 3 |
| HEAD numaralı | 46 | 0 | 46 |
| **HEAD toplam** | **53** | **4** | **49** |
| Çalışma bağımsız | 10 | 4 | 6 |
| Çalışma numaralı | 53 | 0 | 53 |
| **Çalışma toplam** | **63** | **4** | **59** |

Dolu 4 satır değişmedi: `:28` (kısmi), `:34` (olumsuz), `:46` (D `wait`, karma),
`:52` (tüccar, olumlu) — sınıflandırma kaynağı `sal-e18-kanit-taramasi.md` §3.
Yeni 10 yuva (`:241` C-ui, `:247-249` A14, `:253` A14 bağımsız, `:259-261` E02,
`:237` şablon) hep boştur. **Bu yüzden bu taslakta oyunda (1,00) basamağı hiçbir
yeni maddeye verilmez**; mevcut dolu sonuçların kredisi bazda zaten sayılmıştır.

### 1.5 `#[test]` oluşumları (geçen sayısı değildir — cargo koşulmadı)

| Crate | `#[test]` (çalışma) | Test içeren dosya |
|---|---:|---:|
| uw_atlas | 21 | 3 |
| uw_check | 49 | 1 |
| uw_cli | 552 | 89 |
| uw_core | 857 | 80 |
| uw_decomp | 299 | 63 |
| uw_diag | 12 | 1 |
| uw_easy | 28 | 4 |
| uw_emit | 21 | 2 |
| uw_kitrun | 17 | 2 |
| uw_lower | 26 | 1 |
| uw_patch | 9 | 2 |
| uw_record_patch | 3 | 2 |
| uw_sim | 165 | 12 |
| uw_studio | 85 | 5 |
| uw_syntax | 65 | 2 |
| **Toplam** | **2209** | 269 |

HEAD toplamı **1851** oluşumdur (bu turda `git ls-tree` + `git show HEAD:` ile
yeniden ölçüldü; `sal-e19` §3.1'deki `git grep -c` değeriyle aynı); fark
**+358 oluşum**. HEAD crate dökümü: uw_atlas 21, uw_check 49, uw_cli 372,
uw_core 749, uw_decomp 278, uw_diag 12, uw_easy 28, uw_emit 14, uw_kitrun 17,
uw_lower 26, uw_patch 9, uw_record_patch 2, uw_sim 129, uw_studio 85,
uw_syntax 60 (toplam 1851). Crate dizini 15'tir; `uw_lsp` yoktur (bu turda sayıldı).

### 1.6 std dosyaları

| Küme | HEAD | Çalışma |
|---|---|---|
| `crates/uw_core/std/*.uw` | 4 (list, math, text, ui) | **5** (+`time.uw`, SAL-D08) |
| `lib/std/*.uw` | — (HEAD `lib/` yalnız `core.uw`) | **1** (`lib/std/debug.uw`, SAL-D11) |

### 1.7 Varlığı bu turda ölçülen diğer kanıtlar

- `examples/pilot/` var (9 giriş: `main.uw`, `features/story.uw`, `features/talk.uw`, kilitler, README).
- `examples/parite_1/` var (7 giriş; SAL-E16 örneği).
- `docs/ogretici/` var (10 dosya: SAL-E11 grup-1 ×5 + SAL-E12 grup-2 ×5).
- `examples/probes/scale_3sys_e08/` var (10 giriş; raporu §2'de).
- `docs/bilgi/sal-*.md` lane raporu **14** dosya (glob ile sayıldı). Koşum kanıtı
  içerenler yalnız üçüdür: `sal-a10-checkup.md` (sim 4 test geçti iddiası),
  `sal-c10-empty-base.md` (ampirik build yeşil — ama çıktı tam Native, bkz. §3-I),
  `sal-e08-scale.md` (`uw build` + `uw check` yeşil, SAL-E08).
  Geri kalanlar prep/audit/kart raporlarıdır; kit-derlemesi (.80) iddiası taşıyan
  yeni rapor **bulunamadı** — bu taslakta yeni .80 verilmez.

## 2. Varsayımlar (merkez senaryonun şartları — entegratör bunları bozar ya da kilitler)

- **V1 (alt uç):** Yeni golden/test dosyaları koşulmamış sayılır; artış yalnız
  raporu olan koşumlardan gelir (M: `sal-e08`; I: `sal-c10` audit/prep payı).
  Baz krediler (`sal-e19` §3.3) korunur; A0, oyun kaydı olmadığı için .80 tavanına iner.
- **V2 (merkez):** Yeni 70 golden kasanın tamamı entegratör kapısında **geçer**
  varsayılır → o maddeler L3 (0,60). Kit-derlemesi (0,80) yeni maddede **yok**:
  rapor kanıtı olmadan .80 verilmez; bazda zaten sayılan kit kanıtları aynen durur.
- **V3 (merkez):** Raporsuz iskeletler (modül/test dosyası var, koşum raporu yok)
  L2 (0,30) item tavanıyla durak kredisine kısmi yansır; durak toplamı plan
  hedef kredisini (`v1-yuzde50-saldiri-plani.md` §1) **aşmaz**.
- **V4 (üst uç):** Belirsiz her item bir basamak yukarı: kit hedefli işlerde
  (plan §4–8'de "kit .80" yazanlar) test dosyası varsa kapı koşumu tutmuş sayılır;
  üst uç da plan hedef kredisini aşmaz.
- **V5:** Oyunda kredi yok: yeni dolu CHECKUP sonucu yoktur (§1.4); mevcut 4 dolu
  sonucun kısmi/olumsuz olanları (E18 K6) 1,00'a taşınmaz.
- **V6:** Aynı kanıt iki durağa yazılmaz. Çakışan atıflar tek sahibe verildi:
  `raw_escape_*` (16) → **O** (plan SAL-E17); `lib/std/debug.uw` → **K**
  (plan SAL-D11 "K/L"); `c_ui_experiment` sim → **C** prep'i (oyun kartı ayrıdır).
  Entegratör bu seçimleri tersine çevirebilir; toplam en fazla ±0,5 puan oynar (K3).
- **V7:** `ti_g3_*` (11) kasaları `covers:` taşımaz; bir kısmı dürüst reddi
  sabitler. Merkezde H maddesi **kısmi** sayılır (red pini ≠ kanca çalışıyor);
  üst uçta bile plan hedefi (.40) aşılmaz.
- **V8:** Yazılmamış duraklarda (F–O) durak kredisi hüküm değeridir: adlandırılmış
  artifact'ların madde sayısına oranı entegratörün madde denetiminde netleşir.
  Bu taslaktaki F .25 / G .35 / H .38 / I .30 / J .25 / K .30 / M .32 / N .20 /
  O .18 merkez değerleri, plan hedeflerinin kabaca yarısı–üçte ikisidir ve
  V2+V3 şartıyla okunur.

## 3. Durak bazında geçici kredi tablosu

Baz: `sal-e19` §3.3 (plan §1 kaynağı). Katkı = ağırlık × kredi (§2 ağırlıkları:
S1 A0 3 A4 B0 4 B8 C6 E11 D8 F6 G9 H8 I8 J4 K4 L5 M5 N4 O2; toplam 100, çekirdek 45).

| Durak | Ağırlık | Baz | Alt | Merkez | Üst | Merkez katkı | Gerekçe (kanıt yolu / koşum durumu) |
|---|---:|---:|---:|---:|---:|---:|---|
| S | 1 | .500 | .500 | .500 | .500 | 0,500 | Yeni koşum raporu yok; S0 kartı CHECKUP `:130` boş. |
| A0 | 3 | .900 | .800 | .900 | .900 | 2,700 | Oyun sınavı kaydı hâlâ yok (E19 §4.2 kaynağı); alt uç L4 tavanı. |
| A | 4 | .242 | .242 | .242 | .242 | 0,968 | A6 20 yuvanın hepsi boş (§1.4); yeni dolu sonuç yok (V5). |
| B0 | 4 | .656 | .656 | .720 | .780 | 2,880 | `regalloc_*` 5 golden (SAL-A01/A02); checker tek-kaynak (A03) raporsuz → üstte bile yalnız .78. |
| B | 8 | .780 | .780 | .810 | .840 | 6,480 | `scale_*` 4 + `fn_local_*` 2 golden (A04–A06); `fn_value_design.rs` + `docs/bilgi/fn-degeri-tasarimi.md` iskelet (A07, .30). |
| C | 6 | .642 | .642 | .680 | .730 | 4,080 | `error_ui_old` golden + `hud_two_features` silinmiş (A11 tutarlı, K4); sim raporu `sal-a10` yalnız prep(.30 tavan), oyun kartı `:241` boş; `uw_record_patch/tests/` (A18). |
| E | 11 | .652 | .652 | .670 | .700 | 7,370 | `docs/bilgi/legacy-emeklilik-envanteri.md` audit (A16); tablo `covers:` aynı 10 hücre; E8k.2/E11.1 .80 tavanları korunur. |
| D | 8 | .600 | .600 | .650 | .690 | 5,200 | `flow_engine_wait` golden (A12/A13) + `uw_sim/tests/flow_run.rs`; A14 kartı CHECKUP `:247-249` boş. |
| F | 6 | .100 | .100 | .250 | .350 | 1,500 | `view_f3..f7`+`view_text.rs` modülleri, `view_corpus.rs`/`view_record.rs` testleri, `sal-b10` belge; cli golden sayısı aynı 28, koşum raporu yok → iskelet .30 (V3); üst .35 kit-corpus koşarsa. |
| G | 9 | .250 | .250 | .350 | .450 | 3,150 | `attempt_require` golden (B12), `layout_g1_core.rs`, `sal_b17_mixed.rs`, `roundtrip_measure.rs`; kit raporu yok. |
| H | 8 | .120 | .120 | .380 | .400 | 3,040 | `ti_g1_*` 12 + `ti_g2_*` 5 golden → covers hook 3→32 (§1.2); `ms_bind`, `overlay_full`; `ti_g3_*` 11 red pini kısmi (V7). Üst, plan hedefi .40'ta tavanlandı. |
| I | 8 | .000 | .050 | .300 | .300 | 2,400 | `empty_new_g1/g2`, `empty_named_sets`, `char_party_i9` goldenları + `core_build_empty*` modülleri; `sal-c10` build yeşili tam-Native çıktıyı kanıtlar, boş tabanı değil → yeni .80 yok. Alt yalnız audit/prep payı. |
| J | 4 | .100 | .100 | .250 | .400 | 1,000 | `assets.rs` testi, `brf_names.rs`+`uw_emit/tests/`, `scene_new_j5` golden+örnek, `core_build_scenes/sounds.rs`; kit raporu yok. Baz .100: plan §1/E19 kaynağı (E18 tablosunda .020 — uyuşmazlık K5). |
| K | 4 | .000 | .000 | .300 | .450 | 1,200 | `std/time.uw`+`std_time` golden, `std_math_expand`, `ui_list_view/ui_table/ui_settings` goldenları, `lib/std/debug.uw` (§1.6). |
| L | 5 | .290 | .290 | .370 | .450 | 1,850 | `diag_json_contract.rs`, `install_editor.rs`+testi, `tried.rs`+`tried_write.rs`; `uw_lsp` yok (§1.5); `sal-d17` yalnız prep. |
| M | 5 | .000 | .120 | .320 | .450 | 1,600 | `sal-e08`: `uw build`+`uw check` yeşil (M8 item, raporun kendi ifadesiyle .60 → alt uçta yalnız bu item payı); `save_effect`/`determinism_sal_e05`/`merge_variables_sal_e03`/`save_break_sal_e04`/`tick_counter_sal_e06` testleri, `fuzz/`. |
| N | 4 | .000 | .000 | .200 | .350 | 0,800 | `examples/pilot/` + `docs/ogretici/` 10 dosya + `deps.rs`; `sal-e14` prep planıdır, koşum değildir. |
| O | 2 | .030 | .030 | .180 | .300 | 0,360 | `raw_escape_*` 16 golden (V6: tek sahip O), `coverage_missing_sal_e15.rs`, `examples/parite_1/` (kit koşum raporu yok → üstte .30). |
| P/Q/R | 0 | — | — | — | — | 0,000 | Ağırlık 0 (§2); P kredi geri alır, puan vermez. |
| **TOPLAM** | **100** | **34,576** | **35,276** | **47,078** | **53,258** | **47,078** | Aşağıda §4. |

## 4. Toplamlar (bu turda python ile toplandı; ağırlık toplamı 100 doğrulandı)

| Senaryo | Başlık | Çekirdek (S–D, /45) |
|---|---:|---:|
| Baz (%34,6 dökümü, kaynak) | 34,576 → %34,6 | 28,856 → %64,1 |
| Alt (V1) | 35,276 → **%35,3** | 28,556 → %63,5 |
| Merkez (V2+V3+V5+V6) | 47,078 → **%47,1** | 30,178 → %67,1 |
| Üst (V4) | 53,258 → **%53,3** | 31,608 → %70,2 |

**Geçici aralık: %35,3 – %53,3; merkez %47,1 (çekirdek %67,1).** Bu aralık,
yeni golden'ların kapıda geçip geçmemesine ve yazılmamış durakların madde
denetimine bağlıdır; entegratör kapı çıktısıyla aralığı daraltır. Planın
hedefi %50 bu aralığın içindedir; merkez %47,1'in üstüne çıkmak için üst
uçtaki kit koşumlarının (F corpus, G roundtrip, J sounds/assets, O parite)
gerçekten yeşil olması gerekir — bu taslak onları yeşil **saymaz**.
Merkez−baz farkı (+12,5 puan) tamamen F–O kısmi kredilerindendir (+10,7) ve
çekirdekteki golden derinleşmesinden (+1,3); hiçbir puan oyun kanıtından gelmez.

## 5. Ölçülmemiş iddialar (bu dosyada kredi değildir)

- Yeni 70 golden kasanın ve yeni test dosyalarının **geçtiği** — cargo koşulmadı (kilit). Yalnız dosya varlığı + `expected*` tamlığı ölçüldü (§1.1).
- `uw coverage` gerçek çıktısı (silver/gold sayıları) — koşulmadı; §1.2 üst sınırdır.
- `kit_identity` durumu ve bless kararı — bu şeritte bakılmadı.
- Sim op sayısı (148 iddiası), legacy "55/55 varyant" iddiası — yeniden sayılmadı (E19 K8 aynen durur).
- `#[test]` oluşumlarının **geçtiği** — oluşum sayıldı, koşum yapılmadı (§1.5).
- `sal-a10`'daki "4 test geçti" ve `sal-e08`'deki build/check yeşili — rapor beyanıdır; bu şerit yeniden koşmadı. Entegratör kapıda doğrular (K1).
- Dolu CHECKUP sonuçlarının sahiplik atıfları (E18 K3'teki atıfsız 16 boş yuva) — bu taslakta yeni atıf yapılmadı.

## 6. K-listesi (entegratöre)

| ID | Borç / karar | Aksiyon |
|---|---|---|
| K1 | Bu taslaktaki her merkez kredi V2 varsayımına dayanır; kapı koşumu yok | Katman-3 tam kapı (`cargo build/test --workspace` + `docs_map`) koş; kapanan her maddeyi ROADMAP kapısıyla eşleştir, tutmayanı .30'a indir ve §6 günlüğüne köprüyle yaz |
| K2 | ROADMAP kutuları değişmedi (§1.3): artışların hepsi açık-madde kısmi kredisi | Madde madde kapı denetimi (`sal-e19` §4 adım 4–6) yapmadan hiçbir kısmi krediyi kesinleştirme |
| K3 | Tek-sahip seçimleri: `raw_escape_*`→O, `debug.uw`→K, `c_ui_experiment`→C (V6) | Onayla ya da devret; aynı kanıtı iki durağa yazma (kural 2) |
| K4 | `hud_two_features` golden'ı çalışma ağacında silik; `error_ui_old` yeni | Silmenin SAL-A11 (`Item::Ui` kaldırma) parçası olduğunu teyit et; değilse kasayı geri getir, C kredisini düşür |
| K5 | J baz kredisi kaynaklar arası çelişiyor: plan §1 + E19 `.100`, E18 tablosu `.020` | Entegratör tekini seçsin; fark J katkısında 0,32 puandır |
| K6 | Covers üçlüsü (golden+doluluk+altın satırı) bu taslakta doğrulanmadı; altın hâlâ 3 hücre | `sal-e19` §4 adım 7'yi koş; kapsama oranını başlığa ekleme |
| K7 | `sal-*.md` 14 rapor + bu dosya HARITA'da kayıtsız → `docs_map` kırılır | Hepsinin HARITA satırını aynı commit'te ekle (bu şerit yalnız bu dosyayı yazdı) |
| K8 | `sal-a10/a14/c10/d07/e02` kartlarının bir kısmı CHECKUP'a işlenmiş görünüyor (yeni yuvalar §1.4), işlenmeyen var mı denetlenmedi | İşlenmeyen kartları CHECKUP'a işle ya da raporlarda bırakma kararını yaz |
| K9 | `ti_g3_*` red kasaları H kredisine kısmi sayıldı (V7) | Kanca kapılarının "dürüst ret"i kabul edip etmediğine hüküm ver; kabul etmezse H merkez .38→~.30 |
| K10 | Yaz-back: `ilerleme-yuzdesi.md` §6 satırı (tarih+taban+aralık+köprü), DEVIR tek satır, README badging | Bu dosyadaki sayıları aynen kopyalama; kapı çıktısıyla yeniden topla (K1) |

## Ek — bu turda koşulan komut özeti

```powershell
git rev-parse HEAD; git status --short        # taban 6db0324…; 264 satır (109 M / 3 D / 152 ??)
python -c glob('crates/*/tests/golden/*/input.uw')   # 222; aile sayımları; expected tamlığı 0 eksik
python -c covers regex ^// covers:            # 57 ayrı / 95 oluşum / 47 dosya; önek dökümü §1.2
python -c ROADMAP satır-başı + bölüm sayımı   # §1.3; git diff --name-only HEAD -- docs/ROADMAP.md boş
python -c CHECKUP yuva sınıflandırma          # çalışma 63 (4 dolu) + HEAD(show) 53 (4 dolu)
python -c crates/**/*.rs #[test] sayımı       # çalışma 2209 + HEAD 1851, crate dökümleri (§1.5)
python -c std glob / coverage-gold / ls crates / sal-*.md glob / örnek dizin varlıkları (§1.6-1.7)
python -c ağırlık×kredi toplamları            # §4 tablosu (ağırlık toplamı 100 doğrulandı)
```
