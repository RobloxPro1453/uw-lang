# Derleme süresi ölçümü — `uw build examples/alex` (2026-12-18)

Ölçüm: `HEAD 018fc7aa` (18.12.2026), Windows, `target/debug/uw.exe` (uw 0.3.1, derlenme 18:54:46).
Komutların hepsi bu depoda, aynı makinede koşuldu. Aşağıdaki tüm sayılar komut çıktısından
alınmıştır; birim saniyedir (ondalık nokta). **Release farkı: ölçülmedi** (release derleme
koşulmadı). Sahibinin bildirdiği 1 dk 43 sn (~103 s) bu iki koşuda yinelemeyle görülmedi: iki tam
koşu 38.807 s ve 40.624 s sürdü. Farkın nedeni (paralel iş yükü, soğuk disk önbelleği, antivirüs
taraması vb.) bu ölçümde ayrıca kanıtlanmadı.

## 1. Tam `uw build examples/alex` (duvar + `--debug-counters`)

İki koşu, aynı komut: `target/debug/uw.exe build examples/alex --debug-counters`
(`--debug-counters` yalnız ölçüm açar; `--debug` modunu açmaz, üretilen kodu değiştirmez).
Her iki koşu da `exit=0` ile bitti ve 32 dosyayı kurdu. İlk koşu öncesinde `cargo/rustc/python/uw`
süreci gözlenmedi (`Get-Process` boş).

| Aşama | Koşu 1 | Koşu 2 | Pay (duvar) |
|---|---:|---:|---:|
| **Duvar (dış `Stopwatch`)** | **38.807** | **40.624** | 100% |
| `kit` (`uw_kitrun::build`, `report.total_seconds`) | 33.661 | 34.614 | 86.7% / 85.2% |
| `lower` (`lower_project_gated`, içinde `parse` + `check`) | 2.287 | 3.336 | 5.9% / 8.2% |
| — `parse` (24 dosya, 33.838 bayt; `lower` içinde) | 0.018 | 0.011 | — |
| — `check` (`lower` içinde) | 0.224 | 0.225 | — |
| — `lower` kalanı (okuma + assign_modules + lowering) | 2.045 | 3.100 | — |
| `install` (`build::install`) | 1.117 | 0.647 | 2.9% / 1.6% |
| `emit` (`uw_emit::emit`) | 0.013 | 0.019 | <0.1% |
| `atlas_load` (yalnız `ensure_atlas` sarmalı) | 0.001 | 0.000 | <0.1% |
| Ölçülen fazların toplamı (iç içe `parse`/`check` hariç) | 37.079 | 38.617 | — |
| **Ölçülmeyen diğer** (duvar − ölçülen fazlar) | **1.729** | **2.007** | 4.5% / 4.9% |

Notlar (kaynak satırları):
- `debug_counters` çıktısındaki `total` satırı (37.320 / 38.853 s) iç içe `parse`+`check`'i de
  topladığı için duvar değildir; yukarıdaki "ölçülen fazların toplamı" iç içe olanları bir kez sayar.
- `parse`+`check`, `lower`'ın içinde ölçülür (`crates/uw_cli/src/core_build.rs:875`, `:925`);
  `atlas_load` yalnız `ensure_atlas`'ı sarar (`core_build.rs:2581-2583`); `Atlas::from_path`
  (`:2584`), şema yükleme, `to_patches_with`, kilit yazımı, overlay yazımı, `native_guard`,
  `sal_e04` ve yazdırma ayrı zamanlanmadı — "ölçülmeyen diğer" bu kalemlerdir.
- `report.total_seconds` (kit) `steps_from_bat` + `stage` + 29 adım + `kit_hash`'i kapsar;
  `outputs()` ve `report.json` yazımı bu süreye dahil değildir (`crates/uw_kitrun/src/lib.rs:546-605`).

## 2. Kit içi alt adımlar (`UW_TIMINGS=1`)

`uw_kitrun`'a opsiyonel `UW_TIMINGS=1` eklendi: ortam değişkeni açıkken stderr'e
`[uw_kitrun timing] <ad>: <saniye> s` satırları basar; boş/`0`/`false`/tanımsızken çıktı yoktur,
varsayılan davranış değişmez. Bu bölümdeki kırılım, aynı `examples/alex` overlay'i ve
`variables.lock`/`quick_strings.lock` girdileriyle geçici bir ölçüm koşucusunun (ölçüm sonrası
silindi) `UW_TIMINGS=1` çıktısıdır: duvar **32.219 s**, `report.total_seconds` **31.799 s**.

| Alt adım | Süre (s) | Not |
|---|---:|---|
| `stage.total` (staging kopyası) | 0.219 | `kit_copy` 0.175 · `overlay` 0.037 · `finish` 0.007 · `clear` 0.000 |
| 29 `process_*.py` adımı (toplam) | 30.840 | aşağıdaki tablo; her adım ayrı Python 2.7 süreci |
| `build.quick_strings_seed` | 0.002 | `process_init.py` sonrası |
| `build.kit_hash` (kitin tamamı sha256) | 0.732 | kit 118 dosya / 8.79 MB (8.39 MiB); `kit_files` `__pycache__`/`.pyc` saymaz |
| `build.outputs` (32 çıktı dosyasının hash'i) | 0.419 | `total_seconds` dışında |
| `build.report_write` (`report.json`) | 0.001 | `total_seconds` dışında |

Tutarlılık: tam koşuların `report.json`'ında `total_seconds − adım toplamı` = 1.073 s (koşu 1) ve
1.151 s (koşu 2); bu, yukarıdaki `stage` + `kit_hash` + seed (~0.95 s) + yuvarlama farkıyla uyumludur.

### 29 `process_*.py` adımı (pipeline sırası, süreye göre azalan değil)

| # | Adım | Süre (s) |
|---:|---|---:|
| 1 | `process_init.py` | 1.596 |
| 2 | `process_global_variables.py` | 2.018 |
| 3 | `process_strings.py` | 0.144 |
| 4 | `process_skills.py` | 0.073 |
| 5 | `process_music.py` | 0.066 |
| 6 | `process_animations.py` | 0.106 |
| 7 | `process_meshes.py` | 0.074 |
| 8 | `process_sounds.py` | 0.089 |
| 9 | `process_skins.py` | 0.084 |
| 10 | `process_map_icons.py` | 1.638 |
| 11 | `process_factions.py` | 0.064 |
| 12 | `process_items.py` | 1.467 |
| 13 | `process_scenes.py` | 1.494 |
| 14 | `process_troops.py` | 0.244 |
| 15 | `process_particle_sys.py` | 0.067 |
| 16 | `process_scene_props.py` | 1.550 |
| 17 | `process_tableau_materials.py` | 1.622 |
| 18 | `process_presentations.py` | 2.370 |
| 19 | `process_party_tmps.py` | 0.083 |
| 20 | `process_parties.py` | 1.529 |
| 21 | `process_quests.py` | 0.066 |
| 22 | `process_info_pages.py` | 0.065 |
| 23 | `process_scripts.py` | 4.483 |
| 24 | `process_mission_tmps.py` | 2.103 |
| 25 | `process_game_menus.py` | 1.888 |
| 26 | `process_simple_triggers.py` | 1.555 |
| 27 | `process_dialogs.py` | 2.881 |
| 28 | `process_global_variables_unused.py` | 1.355 |
| 29 | `process_postfx.py` | 0.066 |

En yavaş beş adım: `process_scripts.py` 4.483 s, `process_dialogs.py` 2.881 s,
`process_presentations.py` 2.370 s, `process_mission_tmps.py` 2.103 s,
`process_global_variables.py` 2.018 s. Adım başına ortanca ~1.4 s; en hızlıları ~0.06 s.

## 3. Darboğaz

- **Kit, duvarın %85–87'si** (33.7–34.6 s). Rust tarafı (`lower` + `emit` + `install` +
  ölçülmeyen diğer) toplamı yalnız ~4.7–5.9 s.
- Kit içinde asıl maliyet **29 ayrı Python 2.7 süreci**: `run_steps` her `process_*.py` için
  `<python> -B -E -s <step>` başlatır (`crates/uw_kitrun/src/lib.rs:489-517`), staging'de
  `.pyc` yoktur (`kit_files` bytecode'u dışlar, `lib.rs:225-256`) ve her süreç büyük üretilmiş
  modülleri yeniden ayrıştırır. 29 adımın 15'i `from process_operations import *` yapar
  (`Module_system 1.171/process_*.py`); `process_operations.py:8-29` ise `module_strings`,
  `module_troops`, `module_scripts`, `module_mission_templates`, `module_game_menus`,
  `module_presentations`… hepsini içe alır. Alex overlay'inde `native_module_scripts.py` 2.40 MB,
  `native_module_dialogs.py` 1.40 MB, `native_module_mission_templates.py` 0.81 MB'dir; bu büyük
  dosyalar her adımda baştan okunur. Zamanlamayla tutarlı olarak tam bu 15 adım 1.3 s üzeri
  sürerken `process_operations`'ı doğrudan içe almayan 14 adım 0.06–0.24 s sürer.
- Staging kopyası (`0.219 s`), `outputs` hash'i (`0.419 s`), `report_write` (`0.001 s`) küçük
  kalemlerdir. `kit_hash` tek başına `0.732 s` (~%1.9) tutar; çünkü `build()` her seferinde
  kitin 118 dosyasını (8.79 MB) yeniden hash'ler (`lib.rs:572`, `:277-289`).
- Adımlar arası paylaşılan durum vardır: birçok adım `out/variables.txt`, `out/tag_uses.txt`,
  `out/quick_strings.txt` dosyalarını sırayla okuyup yazar (ör. `process_dialogs.py:195-205`,
  `process_scripts.py:37-43`, `process_scenes.py:74-80`, `process_items.py:69-75`); bu yüzden
  `build_module.bat` sırası ve tek süreçli yürütme kayıt numaraları için anlamlıdır.

## 4. Güvenli hızlandırma önerileri ve riskler

| # | Öneri | Ölçülen/olası kazanç | Risk | Değerlendirme |
|---:|---|---|---|---|
| 1 | **`UW_TIMINGS=1` ölçüm kancası** (`uw_kitrun`; bu işte uygulandı) | Hız kazancı yok; regresyon ölçümü sağlar | Çok düşük: yalnız env açıkken stderr satırı; varsayılan çıktı/değerler aynı; birim testli | Uygulandı, güvenli |
| 2 | **Değişmeyen staging kopyasını yeniden kurmamak** | En fazla **0.219 s** (duvarın ~%0.6'sı): `stage.kit_copy` 0.175 + `overlay` 0.037 + `finish` 0.007 | Düşük-orta: eski overlay/kept artıkları, silinmiş modül dosyaları, staging'in dışarıdan değişmesi; mevcut `restage_replaces_old_staging_content` testi temiz kurulumu şart koşar | Kazanç küçük; karmaşıklığa değmez, şimdilik önerilmez |
| 3 | **Girdi değişmediyse kit adımını atlamak (fingerprint önbelleği)** | Değişiklik yoksa **33.7–34.6 s** (duvarın %85–87'si) tasarruf; her `.uw` düzenlemesi overlay'i değiştirdiği için tek dosya değişiminde normalde isabet yok, ancak art arda aynı derlemede büyük | Yüksek: girdi parmak izi eksik kalırsa bayat çıktı kurulur; kayıt numaraları/`variables.lock` bozulabilir; Python sürümü, kit içeriği, overlay, kept listeleri ve env eksiksiz kapsanmalı; önbellekli ve tam derlemenin bayt bayt eşitliği test edilmeli; `native_guard`/`sal_e04` kapıları yine koşmalı | En büyük tek kazanç ama dikkatli tasarım ve güçlü test ister |
| 4 | **Adım bazlı önbellek** (yalnız değişen `module_*.py`'ye bağlı `process_*.py` çıktılarını yeniden üretmek) | Tek dosya değişiminde büyük adımların bir kısmı atlanabilir; üst sınır adım toplamı 30.8 s | Yüksek: adımlar paylaşılan `variables.txt`/`tag_uses.txt`/`quick_strings.txt` dosyalarını sırayla değiştirir; hangi adımın hangi girdiye bağlı olduğu kanıtlanmalı; sıra atlanırsa indeks kayar | Paralel işten önce bile riskli; kapsamlı bağımlılık analizi ister |
| 5 | **`kit_hash`'i her derlemede yeniden hesaplamayı kaldırmak/önbelleğe almak** | **0.732 s** (~%1.9) | Orta: `report.kit_hash` kit sözleşmesinin parçası (`kit-meta/native.baseline.json` karşılaştırması); mtime tabanlı önbellek içerik değişimini kaçırabilir; `uw build` yolunda `report.kit_hash` tüketicisi görünmüyor ama API ve `uw build-project --atlas` denetimi korunmalı | Küçük kazanç; öncelik düşük |
| 6 | **Bağımsız `process_*.py` adımlarını paralel koşturmak** | Adım toplamı 30.8 s'nin bir kısmı; kuramsal üst sınır ~30.8 s, gerçek kazanç bağımlılık grafiğine bağlı | Yüksek: 15 adım `process_operations` üzerinden aynı büyük modülleri içe alır; birçok adım paylaşılan `out/*.txt` dosyalarını okuyup yazar (yarış → kayıt numarası kayması, belirlenimcilik kaybı); `build_module.bat` sırası kitte kanoniktir; yalnız kendi dosyasını yazan adımlar izole edilip sıralı birleştirme ile denenebilir | Önce bağımlılık tablosu ve bayt eşitliği testi olmadan önerilmez |
| 7 | **29 Python başlatmasını tek süreçte toplamak / `.pyc` önbelleği** | Kök nedenin kendisi: 30.8 s; tek yorumlayıcıda `sys.modules` paylaşımı büyük kazanç verebilir | Çok yüksek: kitin `process_*.py` dosyalarına dokunulamaz; `-B -E -s` sözleşmesi ve taze süreç durumu değişir; `.pyc` bayatlığı ve baseline hash sapması; aslında v2 TurboUW (saf Rust) yoludur | v1'de önerilmez; mimari yol |
| 8 | **Ortam: antivirüs dışlaması, `uw build` sırasında paralel ağır derleme yapmamak** | Sahibinin 103 s'si ile buradaki 38.8–40.6 s farkı kadar olabilir; **ölçülmedi**, nedeni kanıtlanmadı | Düşük kod riski; antivirüs dışlaması güvenlik politikası kararı, disk/CPU paylaşımı ortam bağımlı | Önce `UW_TIMINGS=1` + `--debug-counters` ile meşgul/sakin makinede karşılaştırma yapılmalı |

**Kısa sonuç:** Yavaşlığın %85–87'si kitin 29 ayrı Python 2.7 sürecidir; Rust ön yüzü ve staging
kopyası küçük kalemlerdir. Bu işte yalnız `uw_kitrun` içindeki zararsız `UW_TIMINGS` ölçüm kancası
uygulandı; hızlandırma önerilerinin hiçbiri henüz uygulanmadı. En umut verici güvenli adım, girdi
parmak izi eksiksiz ve bayt eşitliği testli bir "değişmediyse kiti atla" önbelleğidir; paralel
adımlar ve tek süreçli birleştirme, paylaşılan `out/*.txt` durumu nedeniyle yüksek risklidir.

## Yeniden ölçüm komutları

```powershell
# Tam derleme + faz süreleri (duvarı dışarıdan ölçün):
target/debug/uw.exe build examples/alex --debug-counters
# Kit alt adımları (uw_kitrun derlendikten sonra; UW_TIMINGS stderr'e zaman satırları basar):
$env:UW_TIMINGS = "1"; cargo run -q -p uw_cli --bin uw -- build examples/alex; Remove-Item Env:UW_TIMINGS
```
