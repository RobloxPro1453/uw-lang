# pyportable

> **Özet:** 2015 tarihli, Python 2.7.10rc1'i Windows'ta klasörden çalıştırmak için MSI indirip pip'leyen ve zip'leyen **kısa bir toplu iş betiği** (MIT); depoda çalışan Python yoktur, kendi başına UW `uw_kitrun` için kullanılabilir bir runtime değildir. Bugün bağımlılık URL'lerinin bir kısmı ölü (Gohlke arşivi 403); P2, yalnız fikir/yerleşim referansı.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/sganis/pyportable> (repo HTML 2026-12-18'de 200; arşiv değil; HTML'de 13 commit) |
| Son commit | 2021-10-24, `2bfb274` — "Merge pull request #1 from mrexodia/patch-1" (`git log -1`: `2021-10-24 08:42:32 +0300`; GitHub API bu koşuda 403 rate-limit) |
| Lisans | MIT — `LICENSE.txt:1-2` ("The MIT License (MIT) / Copyright (c) 2015 Santiago Ganis"); GitHub API `license.spdx_id` 403 nedeniyle okunamadı; `tools/` altındaki üçüncü parti ikililer bu lisansın kapsamı dışında (aşağıda) |
| Klon | `_yerel/acikkaynakarastirma/repolar/pyportable/` — SHA `2bfb274889157d5b5ab77036892e399e68460639` (`git log -1`, `--depth 1`) |
| Dil / boyut | Windows batch + 2 Python betiği (`patchpip.py` 581 B, `test.py` 372 B) + `README.rst`; klonda 15 dosya, 3,56 MB — bunun neredeyse tamamı `tools/` içindeki ikililer (`7za.exe`, `7z.sfx`, `wget.exe`, `libeay32.dll`, `libssl32.dll`, `libiconv2.dll`, `libintl3.dll`) |
| Öncelik | **P2** — UW'nin Python 2.7 ihtiyacı `uw_kitrun`'ın `C:\Python27\python.exe` / `UW_PYTHON27` sözleşmesiyle sınırlı ve kitin kendi staging'inde karşılanıyor; bu depo ne çalışan Python 2.7 dağıtır ne de test edilmiş bir CI runtime'ıdır. RAPOR'daki P1 adaylığı kanıtla P2'ye çekildi |

## Ne yapar (kanıtlı)

- **Amaç (`README.rst`):** Python 2.7'nin Windows'ta kurulum gerektirmeyen, klasörden/USB'den çalışan portatif sürümü (pip dâhil); `portablepython.com`'dan esinlenilmiş; amaç 64-bit paketler ve pip'i azami kullanmak. README kendi sınırını açıkça söylüyor: yalnız 64-bit Windows 7/8/8.1 ve Server 2008/2012'de, **Visual Studio kurulu** makinelerde test edilmiş; "less tested", yeni makinelerde daha çok test gerekiyor.
- **`build.bat` ne yapıyor (satır satır):** `VERSION=2.7.10rc1`; `python.org/ftp/python/2.7.10/python-%VERSION%.amd64.msi` indirilir (bu koşuda HEAD isteği 200 döndü); `msiexec /quiet /a ... TARGETDIR=` ile yönetim gerektirmeyen MSI çıkarımı yapılır; `PATH` `Pyportable-2.7.10rc1` ve `Scripts`'e çevrilir; `get-pip.py` indirilip `patchpip.py` ile taşınabilir yapılır; UCI (Gohlke) adresinden üç ön-derlenmiş wheel kurulur (`numpy 1.9.2+mkl`, `scipy 0.15.1`, `PyQt4 4.11.3`); ardından pip ile `dateutils, ipython, pyreadline, sphinx, pillow, matplotlib, pandas` kurulur; `Doc/` vb. silinip `tools/7za.exe` ile `pyportable-<VERSION>.zip` üretilir.
- **`patchpip.py` (fikir olarak değerli tek parça):** `Scripts` altındaki her `.exe`'nin içindeki `#!<mutlak-kurulum-yolu>\python.exe` bayt dizisini `#!python.exe` ile değiştirir; böylece pip giriş noktaları klasör taşınınca çalışır.
- **`terminal.bat`:** `PATH`/`PYTHONPATH` ayarlar, VS `VS*COMNTOOLS` değişkenlerini eşler; son satırında geliştiricinin kendi makinesine ait mutlak bir yol (`C:\Users\sant\AppData\Local\Programs\Common\Microsoft Visual C++ for Python\9.0`) komut gibi duruyor — başka makinede taşınabilirlik iddiasıyla çelişen bir artık.
- **`test.py`:** Yalnız iki `unittest` (`platform.python_version() == "2.7.10rc1"`, `numpy.version.version == "1.9.2"`); başka test yok.
- **Depoda runtime yok:** Klonda `Pyportable-*` klasörü, `python.exe` veya kurulmuş paket yok (`README.rst` indirilen sürüm için GitHub release zip'ine işaret ediyor; `releases/expanded_assets/v2.7.10rc1` HTML'i 2026-12-18'de 200 ve `pyportable-2.7.10rc1.zip` bağlantısını içeriyor — yani çalışan ürün ayrı bir ikili arşiv, kaynak depo değil).
- **Bugünkü çürüme kanıtı:** `build.bat`'taki UCI/Gohlke kütüphane URL'si (`http://www.lfd.uci.edu/~gohlke/pythonlibs/r7to5k3j`) bu koşuda **403 Forbidden** döndü; README o bağlantıya dayalı numpy/scipy/PyQt4 wheel'lerini anlatıyor. `VERSION=2.7.10rc1` bir sürüm adayıdır, 2.7.10 final değildir.

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT, atıfla) — ancak yalnız deponun kendi yazdığı az sayıda dosya için:** `build.bat`, `patchpip.py`, `terminal.bat`, `test.py`, `README.rst`, `LICENSE.txt` (Copyright (c) 2015 Santiago Ganis).
- **Ampul değil — `tools/` altındaki ikililer:** `7za.exe`/`7z.sfx` (7-Zip), `wget.exe` (GNU Wget), OpenSSL/iconv/gettext DLL'leri üçüncü parti ürünlerdir ve klonda lisans metinleri yoktur; bunlar MIT kapsamında sayılamaz, kopyalanmamalıdır.
- GitHub API bu koşuda 403 (rate limit); lisans `LICENSE.txt` + repo HTML (200) ile teyit edildi. Kopyalama gerekirse dosya başına telif/lisans ve kaynak bağlantısı zorunludur.

## UW'ye somut kazanç

- **UW tarafındaki gerçek ihtiyaç:** `crates/uw_kitrun/src/lib.rs:27-31` Python 2.7 için varsayılan `C:\Python27\python.exe` ve `UW_PYTHON27` ortam değişkeni kullanır; `lib.rs:487-501` her adımı `<python> -B -E -s <step>` olarak `PYTHON*` değişkenleri temizlenmiş ortamda koşturur; staging her derlemede yeniden kurulur (`lib.rs:434` civarı). Yani Py2 runtime'ı makinede/CI'da önceden kurulu olmalıdır.
- **Alınabilecek fikir (kod değil, tarif):**
  1. `msiexec /a` ile .NET kurulumu gibi **yönetici hakkı gerektirmeyen MSI çıkarma** ve klasöre kopyalanabilir Py2 düzeni — `uw_kitrun` için taşınabilir bir Py2.7 "test runtime" klasörü kurgulanacaksa ilk denenecek yöntem.
  2. `patchpip.py`'nin **`#!` shebang'ini göreli hâle getirme** fikri, gömülü/taşınabilir bir Python paketinde pip giriş noktalarını taşınabilir kılmak için referans.
  3. `test.py`'deki gibi sürüm sabitlemeli minimal smoke test fikri.
- **Neden kodu alınmaz:** `build.bat` 2015'in PyPI/wheel dünyasına çivili; Gohlke URL'si 403; indirdiği ikililer (eski wget/7za/OpenSSL) güncel güvenlik denetiminden geçmemiştir; `terminal.bat` kişisel yol içerir; Python 2.7.10rc1 RC'dir. UW'nin `uw_kitrun`'ı zaten kullanıcının kurulu Python'ını çağırıyor; yeni bir Py2 dağıtımı kit klasörüne yazılmama kuralı ve Py2'nin EOL'ü (2020) nedeniyle kapsam dışıdır.

## Maliyet (gün)

- **Şimdilik geç: 0 gün.** Tarif referansı olarak `docs/KNOWLEDGE.md`'ye birkaç satır yeter.
- **Build.bat'ı canlandırmak (istenmez): 2-5 gün + sürekli bakım**; ölü wheel adreslerini bulmak, güncel olmayan PyPI bağımlılıklarını sabitlemek, ikilileri güvenilir kaynaklardan değiştirmek gerekir.
- **UW kitrun için taşınabilir Py2 staging'i ayrı iş olarak:** tariften yola çıkılıp kendi betiğimizle (resmî python.org 2.7.10 MSI + `msiexec /a`) 1-2 gün içinde kurulabilir; ama önce oyun/CI ihtiyacı kanıtlanmalı (CHECKUP ilkesi).

## Riskler ve tuzaklar

- **Güvenlik:** `wget.exe --no-check-certificate`, eski OpenSSL DLL'leri, 2015 tarihli `7za.exe`/`wget.exe`; üretimde veya CI'da çalıştırılmamalı. Üçüncü parti ikililerin lisans metni depoda yok.
- **Çürümüş dış bağımlılıklar:** Gohlke/UCI bağlantısı 403 (doğrulandı); `get-pip.py`'nin bugünkü sürümünün Python 2.7'yi desteklediği bu koşuda doğrulanmadı (2015 URL'si); PyQt4/scipy 0.15/numpy 1.9.2 wheel'leri bugün bulunamaz.
- **Yanlış güven:** "Klonladım, portatif Python 2.7 elimde" yanılgısı — depoda çalıştırılabilir Python, pip veya wheel yok; çalışan ürün GitHub release'inin ikili zip'i. Repo README'si yalnız eski Windows + VS kurulu makinelerde test edildiğini kendisi söylüyor.
- **RC sürüm:** 2.7.10rc1, 2.7.10 final değil; `test.py` tam olarak `"2.7.10rc1"` bekliyor.
- **Kişisel iz:** `terminal.bat` son satırında `C:\Users\sant\...` mutlak yolu var; README de UCI kullanıcı adını içeriyor.
- **Erişim notu:** GitHub API 2026-12-18'de 403 rate-limit; doğrulama klon (`git log -1`), repo HTML ve release asset HTML'i (hepsi 200) ile yapıldı.

## Öneri

**Şimdilik geç — yalnız fikir/tarif referansı (P2).** İlk somut adım: yeni kod almadan, `uw_kitrun` için taşınabilir bir Python 2.7 test runtime'ı ihtiyacı doğarsa `docs/KNOWLEDGE.md`'ye "resmî python.org 2.7.10 amd64 MSI'ı `msiexec /a` ile çıkar; pip giriş noktalarının `#!` mutlak yolunu göreli yap (pyportable tarifi)" notunu düşmek ve kendi betiğimizi yazmak; `build.bat`'ı çalıştırmamak.
