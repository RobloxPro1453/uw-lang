# catplomacy (catmagi/catplomacy)

> **Özet:** Diplomacy tabanlı, birçok topluluk modundan derlenmiş eski bir Warband hobi modunun `header_*` / `module_*.py` kaynak ağacı; lisansı yok, bu yüzden UW'ye yalnız **yerel, salt-okunur smoke-test hedefi** olarak bakılabilir, kodu veya fixture'ı depoya giremez.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/catmagi/catplomacy> (erişim: 2026-12-18) |
| Son commit | 2021-10-15, `b12ae7c` (GitHub API `repos/catmagi/catplomacy`: `pushed_at=2021-10-15T19:12:07Z`, 29 commit; klon `git log -1`: `2021-10-15 12:12:07 -0700`, "Update README.md") |
| Lisans | **Belirtilmemiş / lisanssız** — GitHub API `license.spdx_id=null`; klonda `LICENSE`/`COPYING` yok; GitHub `commits?path=LICENSE` ve `path=COPYING` 0 sonuç. README'de yalnız teşekkür/credits listesi var (`README.md:9-36`). Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/catplomacy/` — SHA `b12ae7c1e3ac8cfebb20831f8f50bac64e72f3b7` (`git log -1`) |
| Dil / boyut | Python (Python 2.7 / W.R.E.C.K. dönemi); 114 dosya (`.git` hariç), ~11,57 MB yerel, GitHub boyutu 12.963 KB; 29 `header_*.py`, 30 `module_*.py`, 25 `ID_*.py`, 3 `plugin_*.py`; üst düzey `.py` toplamı 213.887 satır |
| Öncelik | **P2** — lisanssız ve başka modlardan türetilmiş tarihsel hobi ağacı; yalnız sınırlı yerel parser smoke-test değeri var |

## Ne yapar (kanıtlı)

- **Kapsam:** README kendini "custom version of diplomacy", "I'm working on when I'm really bored", "this may never get finished" diye tanımlar (`README.md:2-5`). Modun varlıkları (asset) depoda yoktur; derleyenin en son release'ten asset alması söylenir (`README.md:7`).
- **Kaynak ağacı:** Tam Warband Module System düzeni vardır: 29 `header_*.py` (ör. `header_operations.py` 153.948 bayt, `header_common.py`), 30 `module_*.py` (`module_scripts.py` 3.651.638 bayt, `module_dialogs.py` 2.242.542 bayt, `module_game_menus.py`, `module_presentations.py`, `module_mission_templates.py`), 25 `ID_*.py`, 3 plugin (`plugin_ms_extension.py` 26.443 bayt, `plugin_formation_mesh.py`, `plugin_special_map_icons.py`) ve `colorama/`, `defaults/` yardımcıları. `module_scripts.py:15-19` içinde `##diplomacy start+` / `##diplomacy end+` işaretli Diplomacy blokları görünür.
- **Derleme izi:** `compile.py:1-5` Python 2.6/2.7 ister ve `compile.py:36` "Warband Refined & Enhanced Compiler Kit (W.R.E.C.K.) version 1.0.0" der; `compiler.py` (93.361 bayt) bu kitin derleyicisidir. Buna karşılık `compile.sh:2` sert kodlanmış `/home/nick/.local/Steam/.../Diplomacy_Custom_Rebased/source` yoluyla `process_*.py` dosyalarını çağırır; o dosyalar bu depoda yoktur — `compile.sh` eski/bozuk bir kalıntıdır, güncel iz `compile.py`'dir.
- **Yazarlık/credits:** README'de Diplomacy, Oliver'ın formations+diplomacy katkısı, Camel Kit, More Metal audio, Lavs improved trade goods, Mercenary Camps vb. dış kaynaklar listelenir (`README.md:9-36`). Depo kökünde test, CI veya `.github` benzeri yapılandırma yoktur; gizli tek öğe `.git`'tir.
- **Doğrulanamayan:** Modun derlenip çalıştığı bu incelemede denenmedi; `compile.py` / `compiler.py` çalıştırılmadı.

## Lisans ve kod alınabilir mi

- **Kod kopyalanamaz.** GitHub lisans metadata'sı boş, depoda lisans dosyası yok, commit geçmişinde `LICENSE`/`COPYING` hiç görünmemiş. Ayrıca README'deki credits, dosyaların Diplomacy ve başka topluluk modlarından gelen bölümler içerdiğini gösterir; yazarın kendi özgün kısmı için bile açık bir izin yoktur.
- UW PolyForm-Noncommercial-1.0.0 açısından: yalnız **fikir, davranış gözlemi ve yerel read-only test** serbesttir. Klondaki hiçbir `.py`, `.txt` veya türetilmiş çıktı UW deposuna kopyalanmaz, test fixture'ı olarak commit edilmez, dağıtım paketine girmez.

## UW'ye somut kazanç

- **Yerel parser/decompiler smoke-test hedefi:** `crates/uw_cli/src/corpus.rs`, `roundtrip.rs` ve `decompile.rs` / `crates/uw_decomp` çalıştırılırken bu klon salt-okunur girdi olabilir. Gerçek modlarda görülen `cp1254` kodlama başlıkları (`module_scripts.py:1`), çok büyük `module_scripts.py` / `module_dialogs.py` dosyaları, WRECK'e özgü plugin sözdizimi (`plugin_ms_extension.py`) ve Diplomacy'nin ek script blokları test çeşitliliği sağlar. Bulgular test adı/commit notu olarak özetlenir; fixture veya kaynak kopyalanmaz.
- **Sınır:** Lisanssız olduğu için kalıcı UW test korpusuna, golden dosyaya veya dağıtılan testlere **giremez**; yalnız geliştirici makinesinde elle koşulan geçici bir deneme girdisidir. Yeni bir crate, komut veya Studio paneli gerektirmez.

## Maliyet (gün)

- **~0,5–1 gün (sınırlı deneme):** klon hazır olduğundan `uw` corpus/roundtrip/parse komutlarının bu ağaç üzerinde bir kez koşulup ham hata/performans notu alınması yeterlidir. Entegrasyon, fixture üretimi veya derleyici uyarlaması önerilmez; `compile.py` Python 2.7'ye bağlıdır ve bu incelemede çalıştırılmadı.

## Riskler ve tuzaklar

- **Lisans belirsizliği + çok yazarlı içerik:** Lisans dosyası yok; Diplomacy ve diğer modlardan gelen kodun hakları ayrıca üçüncü taraflarda. "GitHub'da açık" olması kullanım izni değildir.
- **Kopyalama tuzağı:** Kolayca fixture'a dönüştürülebilecek dev `module_*.py` dosyaları cazip görünse de depoya veya test verisine alınmamalı; `uw` testleri sentetik/izinli kaynaklarla beslenmeli.
- **Kırık/yanıltıcı derleme betiği:** `compile.sh` başka makineye ait sert yol ve depoda olmayan `process_*.py` çağırır; README asset'lerin release'ten alınmasını söyler. Kodun tek başına derlenebilirliği garanti değildir.
- **Bakımsız:** 2021'den beri push yok, 0 yıldız, README "bitmeyebilir" diyor; hata düzeltmesi veya uyumluluk güncellemesi beklenmemeli.

## Öneri

**Yalnız yerel, salt-okunur smoke-test hedefi olarak değerlendir; kod/fixture alma.** İlk somut adım: geliştirici makinesinde bu klona karşı `uw` parse/roundtrip/corpus denemesini bir kez koşturup çıkan hataları lisans/kaynak dosyası belirtmeden "özet bulgu" olarak not etmek; herhangi bir çıktı veya kaynak dosyayı UW deposuna kopyalamamak. Kalıcı test korpusu için MIT/BSD/Unlicense gibi izinli mod kaynakları tercih edilmeli.
