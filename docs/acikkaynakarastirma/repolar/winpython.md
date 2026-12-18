# winpython/winpython

> **Özet:** Windows için taşınabilir Python dağıtımı WinPython'ın güncel `wppm` paket yöneticisi ve GitHub Actions tabanlı build araç zinciri deposu; 2026'da Python 3.10–3.15 çağında, `python-build-standalone` tarball'larını sha256 ile sabitleyip serbest bırakır. Python 2.7 döneminden yalnız tarihçe dosyaları kalmıştır; UW için **geçmiş Py2.7 tedarik çözümü değil**, sabit-hash'li taşınabilir Python paketleme/dağıtım deseni ve `wppm`'in bağımlılık-görünürlüğü komutları için **P2 / tarihsel referans**.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/winpython/winpython> |
| Son commit | 2026-12-13, kısa `a460213` — `git log -1`: `2026-12-13 12:31:33 +0100`, stonebig, "Merge pull request #2142 from winpython/changelogs/2026-05b2"; GitHub API `commits?per_page=1` aynı SHA/tarih, `pushed_at=2026-12-13T11:32:34Z`, `default_branch=master`, `archived=false`, `created_at=2014-09-20`, 2.298★, 349 fork, 81 açık konu, dil Python; erişim 2026-12-18 |
| Lisans | **MIT** — GitHub API `license.spdx_id=MIT`; klonda `LICENSE` başlığı "MIT licence, Copyright (c) 2009-2013 Pierre Raybaut, Copyright (c) 2014-2026+ The Winpython development team"; `pyproject.toml:16` `license = {file = "LICENSE"}`, `:18` `License :: OSI Approved :: MIT License`; `README.rst:11-12` "Licensed under the terms of the MIT License" |
| Klon | `_yerel/acikkaynakarastirma/repolar/winpython/` — SHA `a4602136e9b9b19edc311fba78ede2126ac22a4f` (`git clone --depth 1`; `git log -1`) |
| Dil / boyut | Python (araç zinciri ≥3.11, `wppm` ≥3.10); 1.752 izlenen dosya: `changelogs/` 985, `winpython/` 706, `tests/` 14, `wppm/` 12, `.github/` 11, `cycles/` 3, `tools/` 2 + kök dosyalar; depo boyutu ~12,7 MB (API `size=12719` KB) |
| Öncelik | **P2** — RAPOR/notlar `13-py27-txt.md:30` P2 "tarihsel referans" diyor; bu inceleme doğruladı: güncel depo Py2.7 dağıtımı sunmuyor, `wppm` ve döngü config'i ancak dolaylı tasarım esini |

## Ne yapar (kanıtlı)

- **Depo kimliği:** `README.rst:14-25` "This is the `wppm` Python package and build toolchain repository, not the distribution itself." İki ana özellik: (1) WinPython Package Manager (WPPM) — "complementary tool to navigate provided packages, install packages from included Wheelhouse, or register WinPython"; (2) "WinPython build toolchain (historic)" — `generate_a_winpython_distropy_meta.bat` + toml, "from (almost) scratch"; ayrıca "WinPython build toolchain via Github action (news of 2026-01-01)": `build_winpython_cycle.yml` ile `cycles/YYYY_NN.toml` tarifi. Dağıtımın kendisi winpython.github.io ve Releases/SourceForge'dadır (`README.rst:76-84`).
- **WPPM komutları (`README_PYPI.md`):** `pip`'in tamamlayıcısı "keep using pip ... use wppm to see what is actually there", `.github/workflows/` `build_wppm.yml`, `test_wppm.yml`, `build_wppm_prod_publish.yml`, `build_wppm_test_publish.yml`. README başlıkları: paket listesi `-ls`; hiçbir şeyin çekmediği üst düzey paketler `-tl`; ağaç `-tl -p`; extras analizi; requirements dosyası budama; betiklerin okuyabileceği çıktı; iki paket listesi karşılaştırma; Python sürümleri arası değişim ("Changes from WinPythonslim-64bit-3.13.5.0 to ... 3.14.7.0"); güvenlik uyarıları (`Security advisories`); yükseltmeye değer yenilikler (`Upgrades worth taking`); hiç paket kurulmamış ortamlar. Kod: `wppm/wppm.py` 542, `piptree.py` 448, `outdated.py` 475, `utils.py` 340, `associate.py` 280, `diff.py` 238, `wheelhouse.py` 173, `audit.py` 122, `packagemetadata.py` 86, `hash.py` 41 satır (`wppm/__init__.py` 28, `__main__.py` 5).
- **Döngü tabanlı build araç zinciri (`cycles/2026_05.toml`):** "Everything that changes from one cycle to the next lives here, so a new cycle is a new file rather than a copy of the workflow." `cycle_dir = "winpython/portable/cycle_2026_05"`, `release_level = "b2"`; `[pandoc]` 3.1.9 zip + `sha256`; `[pythons."3.13"]` `ver2 = "3.13.18.1"` + `python-build-standalone` `cpython-3.13.18+20261210-x86_64-pc-windows-msvc-install_only_stripped.tar.gz` + sha; aynı yapıda 3.14, 3.14F (freethreaded), 3.15, 3.15F; "Flavors become the job matrix" (2026-02'de `free` → `dotf`). `winpython/portable/` altında `cycle_2025_04`…`cycle_2026_05` klasörleri, her birinde üretilmiş `pylock.64-3_14_11_0dotb2.toml`, `requir.64-...txt` ve `launchers_building/`/`launchers_final/`; `winpython/build_winpython.py` 315, `make.py` 161 satır. Araç zinciri dosyaları Python ≥3.11 ister (`README.rst:41`, `build_winpython_meta.py:2`), `wppm` Python ≥3.10 (`pyproject.toml:14`).
- **Test ve CI:** `tests/` 13 test dosyası + `conftest.py`, toplam 1.614 satır, 190 `def test_` (`test_audit`, `test_build_options`, `test_changelog_files`, `test_cli`, `test_cycle_config`, `test_diff_versions`, `test_distribution`, `test_no_subprocess`, `test_outdated`, `test_piptree`, `test_target_resolution`, `test_top_level`). `.github/workflows/test_wppm.yml` her push/PR'da (wppm/winpython/tests/cycles yollarında) koşar; bağımlılıklar hash-sabitli `tests/requir.wppmtest.txt` iledir, yorumda `pip lock` ile `pylock.wppmtest.toml` yenileme anlatılır.
- **Python 2.7 durumu (kanıt):** `changelogs/` içinde adı `2.7` geçen 50 dosya var (`WinPython-2.7.10.1.md` … `WinPython-2.7.3.1_History.md` gibi) — bunlar yalnız tarihçe metinleridir. `winpython/build_winpython.py`, `winpython/make.py`, `build_winpython_meta.py`, `cycles/`, `winpython_builds.toml` içinde `2.7` eşleşmesi yoktur; `cycles/` yalnız 3.13/3.14/3.15 tarball'larını listeler. Yani güncel depo Py2.7 çalıştırılabilir dosyası/dağıtımı üretmez; RAPOR'daki "Verdiği tarihsel 2.7 dağıtımları" yalnız eski changelog/geçmiş sürüm bilgisidir.

## Lisans ve kod alınabilir mi

- **Kod alınabilir (MIT).** API `MIT`, `LICENSE` MIT metni + telif (Pierre Raybaut 2009-2013, Winpython ekibi 2014-2026+), `pyproject.toml:16-18` dosya/classifier. UW PolyForm-Noncommercial-1.0.0 ile uyumludur; alınırsa telif + izin bildirimi korunur.
- **Dikkat — indirilen ikililer bu lisansın dışı:** `cycles/*.toml` yalnız indirme adresi + sha256'dır; CPython/python-build-standalone, pandoc ve wheel'lerin kendi lisansları vardır (PSF, GPL vb.), repoya girmez. Repodan kod alınabilir diye bu ikililerin lisansı devralınmaz.

## UW'ye somut kazanç

- **Sabit-hash'li taşınabilir çalışma zamanı manifesti deseni:** `cycles/2026_05.toml` (sürüm + URL + sha256 + flavor matrisi, her döngü ayrı dosya, workflow kopyalanmaz) Studio/`uw kitrun` için gömülü Python veya yardımcı araç indirme tasarımına doğrudan örnektir: indirme öncesi hash doğrulama, sürümün tek dosyada beyanı, yeniden üretilebilir release.
- **Bağımlılık görünürlüğü fikirleri (`wppm`):** "hangi paket doğrudan seçildi, hangisi bağımlılıktan geldi" (`-tl`, `piptree.py`), extras analizi, gereksinimi budama, sürümler arası paket farkı (`diff.py`), güvenlik uyarıları (`audit.py`), `pylock` ↔ hash'li `requirements` çevrimi (`wheelhouse.py`) — UW Studio'nun ilerideki bir "ortam/paket sağlığı" paneli ya da `uw report` ortam bölümü için özellik listesi ve çıktı düzeni referansı. Çekirdek derleyiciye doğrudan katkısı yoktur.
- **Sınır — Py2.7 tedariki:** UW'nin geçiş dönemi Python 2.7 gereksinimi bu depodan karşılanamaz; güncel WinPython'da 2.7 artefaktı yoktur, eski dağıtımlar güvenlik güncellemesiz dış kaynaklardadır. Kitin kendi Python 2.7'si / `rust-cpython`+python-build-standalone gibi ayrı hatlara bakılmalıdır.

## Maliyet (gün)

- **0,5 gün (referans okuma):** `cycles/2026_05.toml`, `.github/workflows/build_winpython_cycle.yml` akışı, `wppm/piptree.py` + `outdated.py` + `wheelhouse.py` başlık/fonksiyonları okunup Studio/kitrun indirme manifesti ve ortam paneli için kısa not çıkarmak. Kod alınmaz/uyarlanmazsa maliyet budur.
- **1–2 gün (uyarlama, ancak tetikleyici gelirse):** Hash doğrulamalı taşınabilir çalışma zamanı indirme/çözme adımını Rust ile yeniden yazmak (sıfırdan Rust; MIT kod Python 3.10+ olduğundan doğrudan taşınamaz, yalnız desen).

## Riskler ve tuzaklar

- **Yanlış beklenti — Py2.7:** Repo adı "WinPython" geçmiş 2.7 dağıtımlarını çağrıştırır; oysa bugünkü ağaç yalnız 3.10+ araç zinciri ve 3.13/3.14/3.15 döngüleridir. Py2.7 için ana bağımlılık olarak kesinlikle alınmamalıdır.
- **Dağıtım ikilisi depoda değil:** `winpython/portable/` altındakiler lock/requir metinleri ve launcher parçalarıdır; gerçek dağıtım dış site/release'lerden iner, ağ ve imza/hash güveni gerekir.
- **Bağımlılık/üçüncü taraf lisansları:** `tools/7z.exe` + `7z.dll` (LGPL/BSD karışık) ve indirilen CPython/pandoc/wheel'ler kendi lisanslarına tabidir; kopyalama yapılacaksa ayrı kontrol.
- **Araç zinciri sürüm kayması:** `wppm` Python ≥3.10, build ≥3.11; `tomllib` yoksa `tomli`'ye düşer (`wppm/wheelhouse.py:13-15`). Testler pytest + hash'li gereksinimlere bağlıdır.
- **Tarihsel changelog kalabalığı:** 985 dosyalık `changelogs/` yanıltıcı büyüklük ve eski sürüm gürültüsü yaratır; referans okurken `cycles/` + `wppm/` + `winpython/` dışına bakmak gerekmez.

## Öneri

**Şimdilik geç / yalnız tarihsel referans (P2).** İlk somut adım: ihtiyaç doğduğunda `cycles/2026_05.toml` + `.github/workflows/build_winpython_cycle.yml` + `wppm/wheelhouse.py` okunup "hash-sabitli taşınabilir çalışma zamanı manifesti" ve "paket ağacı/fark/güvenlik uyarısı" notlarını çıkarmak; WinPython'u UW'nin Python 2.7 tedarik yolu sanmamak.
