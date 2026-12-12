# Denetim 05 — py/ üreteçleri, kit-meta/, examples/, kök betikler ve CI

Kapsam: `py/` altındaki tüm üreteç ve araçlar (hooks_meta, event_tables, registers,
slot_bases, atlas_dump, describe, kitrun,uw_runtime, verim, anlam_*, order_ties,
flow_export, round_compare, hizli_kapi.ps1, arsiv/), `kit-meta/` üretilmiş verisi,
`examples/` altındaki bütün örnek ve problar, kök betikler (`progress.cmd`),
`.github/workflows/` (ci, release, discord-release). Yöntem: üreteçleri geçici
klasöre yeniden koşturup committed çıktıyla difflemek, her örneğe `uw check --json`
koşmak, kanıt dosyası:satır ve koşu çıktısıyla yazıldı. KRİTİK bulgu yok; ama
"yeşil" görünen yerlerin çoğu yerel makinede yeşil, CI'da ya skip ya hiç yok.

## Bulgular

- **[ORTA] Amiral örneklerde hiç import yok — legacy "hepsini derle" fallback'ine yaslanıyorlar.**
  Kanıt: `crates/uw_cli/src/core_build.rs:122-126` (import yoksa bütün features/
  derlenir) ve `:211` uyarı metni. `uw check` çıktısı: alex "main.uw imports
  nothing, so all 20 files under features/ are built" (2 uyarının biri), company,
  c8_dip, farewell, log_probe, parite_1 de aynı uyarıyla geçiyor; probes/fn_value
  da öyle. Neden sorun: (a) yeni feature dosyası sessizce oyuna girer; (b) birisi
  main.uw'a tek import eklerse geri kalan her şey sessizce derlemeden düşer
  (`core_build.rs:240-244` yalnız uyarı). Düzeltme aracı hazır
  (`crates/uw_cli/src/fix.rs:1-3`, `uw fix imports`) ama release paketindeki
  alex/company'ye hiç uygulanmamış. Merchant (`examples/merchant/main.uw:1-3`)
  ve pilot zinciri (`pilot/main.uw:11` → `story.uw:19 import talk`) doğru örnek.
  Öneri: `uw fix imports`'ı alex/company/c8_dip/farewell/parite_1/log_probe'a koş.

- **[ORTA] Üreteç tazelik kapıları CI'da sessiz skip; hooks/event_tables için regenDiff testi hiç yok.**
  Kanıt: `crates/uw_core/tests/registers.rs:142-145` (kit yoksa println+return),
  `crates/uw_core/tests/slot_bases.rs:40-43` (atlas yoksa skip — atlas
  `target/uw-staging/atlas.json` committed değil, CI'da asla var değil).
  `crates/uw_core/tests/events.rs:54-62` yalnız ≥45 giriş + 6 spot-check;
  hooks için yalnız sıra/sayı pinleri var (`crates/uw_atlas/tests/real_atlas.rs:50`).
  Bugün dört dosya da üreteçle bayt-bayt aynı (aşağıda temizler), ama yarın
  hooks.toml'a elle kanal ekleyen commit CI'da yakalanmaz. Öneri: kit'siz de
  çalışacak yapısal pinler (örn. hooks.toml ↔ atlas hooks listesi+kanal
  şeması) + regen-diff'i kit'li ortamda zorunlu yapan ayrı CI adımı.

- **[ORTA] `py/test_uw_runtime.py` hiçbir kapıda koşmuyor.**
  Kanıt: `.github/workflows/ci.yml:35-41` yalnız cargo build/test; workflow'larda
  python testi yok (grep: yalnız release.yml Python 2.7 indirimi). Oysa
  `py/uw_runtime.py` her build'e gömülüyor (`crates/uw_cli/src/build_project.rs:104`,
  golden gerekçesi `crates/uw_core/tests/golden.rs:27`). Yerelde koşuldu:
  28 test OK. Yani çalışan test, kapısız duruyor. Öneri: ci.yml'e
  `python py/test_uw_runtime.py` adımı (py3 yeterli, kit gerekmez).

- **[ORTA] `atlas_dump.py` belgeli standalone yolu bu kit kopyasında traceback ile çöküyor.**
  Kanıt: docstring `py/atlas_dump.py:2-5` "atlas staging kopyasında" diyor ama
  önkoşulları yazmıyor; `dialog_ids` (`:226`) `module_info`'u korumasız import
  ediyor. Taze kit kopyasında koşum: `SyntaxError ... module_info.py:5` —
  yereldeki `Module_system 1.171/module_info.py:5` satırında encoding bildirisiz
  UTF-8 Türkçe yorum var. Üretim yolu etkilenmiyor çünkü staging
  `py/kitrun.py:100` module_info'yu ASCII yeniden yazıyor; ama docstring'i izleyen
  kişi temiz hata yerine traceback alıyor ve `conversation.txt` önkoşulu
  (`atlas_dump.py:229`) ancak import geçerse görünür oluyor. Şüphe: resmi steril
  kit kopyasında module_info ASCII ise sorun yalnız bu yereldeki elle düzenlenmiş
  kopyada. Öneri: docstring'e önkoşullar + import'a SystemExit'li sarma.

- **[ORTA] `anlam_check.py` bayat modele göre koşuyor: 34 sahte "YOK", exit 1.**
  Kanıt: araç çıktıları dallardan okuyor (`py/anlam_check.py:66` `git_show cv/T-NNN`,
  merge `:94-98`). Koşum sonucu: TAMAM 11, YOK 34, HATA 1. YOK'un 24'ünde merged
  dosya ağaçta zaten var (örn. T-172 `kit-meta/anlam/islemler/ops-01.json`).
  `docs/HARITA.md:91` hâlâ "denetim py/anlam_check.py" diyor. Yani denetim aracı
  yanlış alarm üretiyor; gerçek denetimi kimse yapmıyor — aşağıdaki bozuk kanıt
  bunun canlı kanıtı.

- **[ORTA] `kit-meta/anlam/globaller/globals-01.json` yanlış kanıt dosyası taşıyor.**
  Kanıt: `globals-01.json:105-106` "`$g_force_peace_faction_1/2` … kim_yazar:
  module_game_menus.py:21998". Dosya 14512 satır; satır yok. Gerçek yazar:
  `module_dialogs.py:21998-21999` (assign) ve bildirimi `variables.txt:268-269` —
  satır numarası doğru, dosya adı yanlış kopyalanmış. Ağaç genelinde anlam/*.json
  kanıt taraması yaptım: bozuk kanıt tam bu 2 kayıt. Araç branch'te HATA demiş
  (T-211) ama dosya yine ağaca girmiş. Öneri: iki kaydı düzelt + anlam_check'i
  ağaç üstünde koşacak hale getir.

- **[KÜÇÜK] `flow_export.py` "birebir aynı dosyayı yazar" iddiası artık yanlış.**
  Kanıt: `py/flow_export.py:10-11` ile `docs/arsiv/graph_viewer/schema.json:5` aynı
  iddiada. Koşum: py 409 düğüm/949 ok (447 KB), `uw graph --json` 512 düğüm/1324 ok
  (2.8 MB); py çıktısı Rust'ın katı alt kümesi, 103 mission_template düğümü eksik,
  `generator` alanı da farklı (`flow_export.py:115`). Mekanizma: py yalnız menü
  gövdelerini tarıyor (`:66-100`). Cross-check aracı artık cross-check edemez.
  Öneri: docstring'i düzelt ya da aracı arsiv'e al.

- **[KÜÇÜK] `menu_garden` aciklama/atlas deliği.**
  Kanıt: `kit-meta/aciklama/menus.json` 216 girdi, atlas 217 menü; eksik
  `menu_garden` (atlas #204, line=null). Kaynakta satırı var:
  `module_game_menus.py:13765 "garden",0,`. `py/describe.py:136` line'sız girdileri
  eliyor, `py/atlas_dump.py:187-201` sıralı `entry_lines` araması bu girdiyi
  bulamamış (mekanizma şüphe: pos önceki girdide ileriye atmış olabilir).
  Kullanıcıya yansıması koşuyla doğrulandı: `uw explain menu_garden` defined
  satırında satır numarası yok, Türkçe not da yok.

- **[KÜÇÜK] alex'te ölü ağırlıklar: 0-bayt feature + yetim slot + decompile kalıntısı.**
  Kanıt: `examples/alex/features/goldcounter.uw` 0 byte
  (git 653de7f "owner's test feature", 2026-11-30'dan beri boş);
  `examples/alex/slots.lock:8 tired = 30` artık hiçbir feature bildirmediği için
  her `uw check`'te uyarı veriyor (grep: alex features altında tired bildirimi
  yok, yalnız `features/sprint.uw:1` yorumda geçiyor);
  `examples/alex/uw/mod.uw` + `.uw-decompile-manifest.txt` decompile çıktısı —
  proje dosyaları yalnız main+features+lib olduğu için hiç derlenmiyor
  (`core_build.rs:51-57`) ama release zip'ine aynen kopyalanıyor
  (`.github/workflows/release.yml:131-133`).

- **[KÜÇÜK] `examples/README.md` bayat.**
  Kanıt: `examples/README.md:12` "six tiny probes" diyor; `examples/probes/`
  altında 17 dizin, 21 check-edilebilir probe projesi var (tut_g2_e12 altında 4).
  c8_dip, farewell, parite_1, pilot, scene_new_j5 README'de hiç anılmıyor.

- **[KÜÇÜK] Release smoke testi pakete giren örneklerin bir kısmını hiç derlemiyor.**
  Kanıt: `.github/workflows/release.yml:131` pakete company, merchant, alex,
  steve, praven_start, menu_demo giriyor; clean-room yalnız merchant/company/alex
  derliyor (`:220-230`) ve .txt sayısı yalnız company/alex için assert ediliyor
  (`:243-250`). steve/menu_demo/praven_start (eski sözdizimli tek dosya,
  `examples/praven_start/praven_start.uw:6`) hiç smoke görmeden yayınlanıyor.
  CI'da da examples check adımı yok. Öneri: pakete giren her örneğe build +
  en az exit-code assert'i.

- **[KÜÇÜK] `verim.py` git hatasını sessizce commit=0'a çeviriyor.**
  Kanıt: `py/verim.py:136-140` `git()` helper'ı OSError/CalledProcessError'ı yutup
  `""` dönüyor; `:166,181` bunu `int(commits or 0)` ile kayda yazıyor. Bozuk git
  ortamında tur kaydı sessizce 0 commit'li yazılır, puan/verim zehirlenir ve
  kimse bilmez. Öneri: git hatasında uyarı bas ya da kaydı reddet.

- **[KÜÇÜK] `describe.py` batch hatalarında kök nedeni öldürüp sessizce devam ediyor.**
  Kanıt: `py/describe.py:121-124` retry sonrası yalnız `type(err).__name__`
  fırlatıyor (asıl HTTP/JSON mesajı kayıp); `:227-229` batch exception'ında
  print+continue — ana koşu eksik kayda rağmen normal biter. Öneri: mesajı sakla,
  sonda eksik sayısını raporla ve exit code'u ona bağla.

- **[KÜÇÜK] CI sertleştirme eksikleri ve kırılgan seçimler.**
  Kanıt: action'lar SHA yerine tag pinli (`.github/workflows/ci.yml:27,30,33`;
  release.yml:333 `softprops/action-gh-release@v2`), job'larda `timeout-minutes`
  yok. `release.yml:39` Cargo version'ı ilk `^version =` eşleşmesinden alıyor
  (bugün doğru: `Cargo.toml:22` workspace.package; üstüne bir dependency version
  satırı gelirse sessizce bozulur). `release.yml:302` vsix'i `First 1` ile seçiyor
  (CI taze checkout'ta tek vsix var, ama editors/vscode/package.json version 0.3.0
  ile Cargo 0.2.0 aynı release'te çelişiyor; yerelde iki bayat .vsix biriktiği görüldü).
  `discord-release.yml:47-50` yalnız webhook boşluğunu denetliyor; role secret'ları
  boşsa `:59,67-75` kırık `<@&>` mention'ı ve boş allowed_mentions rolü gönderiyor.

- **[KÜÇÜK — şüphe] corpus 11-diplado ile 16-warband-ai-chat kayıtları şüpheli biçimde aynı.**
  Kanıt: `kit-meta/corpus/summary.json` içinde iki modun `scripts_defined` (765),
  `scripts_not_in_native` (169) ve `hook_scripts` listesi birebir aynı; py_files
  (38/11) ve satır sayıları farklı. Kaynak modlar bu depoda olmadığı için
  doğrulanamadı — ya tarayıcı bir karışıklık yapmış ya iki mod gerçekten aynı
  script çekirdeğini paylaşıyor.

- **[NOT] Bilerek derlenmeyen problar var; bunlar hata değil ama toplu sweep'i kırar.**
  Kanıt: `examples/probes/empty_new_g1/main.uw:1-8` "does NOT build today, on
  purpose" (uw check: 6 hata, hepsi mandatory-like duvarı, golden pinli);
  `examples/probes/fn_value_syntax/main.uw:1-6` "NOT implemented yet" (3 hata,
  `crates/uw_core/tests/fn_value_design.rs` pinliyor). Buna karşın
  `examples/README.md:12` probları sorunsuz anlatıyor; yeni gelenin `uw check
  examples/**` sweep'i bu ikisinde patlar.

- **[NOT] `py/arsiv/` altındakiler tek seferlik deneyler.**
  Kanıt: company_specs.py (T-218..225 spec üreteci), d2_*/d3_reprint/d4_sonda
  Faz-0 deneyscriptleri. Arsiv etiketi yerinde; ama kök `py/` altında duran
  anlam_prep/anlam_check/flow_export gibi yarı-ölü araçlar arsivdekilerden ayırt
  edilemiyor (bkz. yukarıdaki bulgular).

## Temiz çıkan alanlar

- **Dört py üreteci de bugün committed çıktıyla bayt-bayt aynı** — elle düzenleme
  izi yok: `hooks_meta.py` (py2.7, temp staging'de koşuldu, 49 hooks),
  `event_tables.py` (46 ti_*), `registers.py` (30 dosya), `slot_bases.py`
  (11 space) → hepsi IDENTICAL diff.
- `kit-meta/hardwired.toml`: 78 kanıtın 78'i var olan dosya:satırda.
  `engine_hooks.toml` 6 giriş, `hooks.toml` 49 girişle çakışmıyor.
- `kit-meta/records/` 27 tablo = atlas 27 tablo, eksik/fazla yok.
  `kit-meta/easy/`: ops 1060, types 1060, manual 126 = ops.json hand 126, TODO kalmamış.
- `kit-meta/native.baseline.json` kit_hash'i güncel kit hash'iyle eşleşiyor
  (kitrun.kit_hash ile hesaplandı).
- `py/order_ties.py` çıktısı `docs/bilgi/sira-baglari.md` sayılarıyla birebir
  (236/238 aralık, 191/40/5, 48 zincir, 586 ofset sitesi).
- `py/test_uw_runtime.py` 28/28 yeşil (py3); `py/verim.py durum` çalışıyor;
  bütün `py/**/*.py` py3 sözdizimiyle derleniyor.
- Doğru zincirlenmiş örnekler: merchant (caravan'ın ölü kodu `examples/merchant/README.md:29`
  kaydıyla 2026-12-12'de import'a bağlanmış), pilot, probes/scale_3sys_e08,
  probes/party_ai — `uw check` temiz.
- Geri kalan 19 probe projesi `uw check`'ten hatasız geçiyor (fn_value'nun
  uyarıları probe'un bilerek raw-op kullandığını gösteriyor, çökme değil).
- CI tarafında doğru yapılmışlar: `UW_BLESS=0` pinli (ci.yml:19-20), release
  Python 2.7.18 MSI SHA-256 ile doğrulanıyor (release.yml:62-72), clean-room
  smoke system Python'suz koşuyor (release.yml:204).
- `py/arsiv/` deneyleri ve `py/hizli_kapi.ps1` (statik okuma: çıkış kodu sözleşmesi
  tutarlı; maliyeti yüzünden koşulmadı) düzgün etiketli duruyor.

Not: `uw check` koşuları `target/debug/uw.exe` (2026-12-12 13:35 derlemesi) ile
yapıldı; HEAD aynı gün ilerlediği için sözdizimi/uyarı düzeyindeki bulgular
sürüm farkına duyarlı değildir ama birebir çıktı iddiası değildir.
