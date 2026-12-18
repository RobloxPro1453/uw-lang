# int19h/warbend

> **Özet:** Mount & Blade: Warband `.sav` kayıtlarını okuyan, düzenleyen, yazan ve XML'e aktarıp geri yükleyen MIT lisanslı Python 2.7 kütüphanesi (2018). Alan sırası/türleri, slot adları/işlem geri alma ve XML dump akışı bakımından Rust kayıt okuyucu/yazıcı ve Studio save düzenleyici için değerli bir **format referansıdır**; ancak Python 2.7 zorunluluğu, test/örnek save yokluğu ve 2018'den beri bakımsızlık nedeniyle bağımlılık olarak alınmaz — **P1 / referans olarak uyarla**.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/int19h/warbend> |
| Son commit | 2018-05-27, kısa `1cee2aa` (`git log -1`: `2018-05-27 05:42:32 -0700`, "Load record names from definitions where possible."; GitHub API `pushed_at=2018-05-27T12:42:42Z`, `archived=false`, `default_branch=master`, 4★, dil Python, boyut 60 KB, oluşturma 2018-05-10; erişim 2026-12-18). `--depth 1` klonda tek commit görünür. |
| Lisans | **MIT** — GitHub API `license.spdx_id=MIT`; klonda `LICENSE`: "MIT License, Copyright (c) 2018 Pavel Minaev"; `setup.py` içinde `license='MIT'`, sınıflandırıcı `License :: OSI Approved :: MIT License`. |
| Klon | `_yerel/acikkaynakarastirma/repolar/warbend/` — SHA `1cee2aa547309a15ed02a879a1f3a153f17bbfc4` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | Python 2.7; 47 izlenen dosya; `warbend/` paketinde 31 `.py`, toplam **2.192 satır**; `samples/` (cheat/interactive/env) ve `setup.py`; çalışma zamanı bağımlılıkları `bitstruct>=3.7.0`, `functools32>=3.2.3` |
| Öncelik | **P1** — `.sav` biçimi ve save düzenleme akışı için tasarım/format referansı. RAPOR/notlar P0 diyordu; bu raporda P1'e çekildi: 2018 Python 2.7 kodu, otomatik test ve örnek save yok, çalışma zamanı bağımlılığı olamaz. |

## Ne yapar (kanıtlı)

- **README:** "Python 2.7 package that lets you load Mount & Blade: Warband saves, inspect them, change them, and write them back to disk. It can also export saves as XML, and re-import it back, allowing tools such as XSLT to be used to perform batch updates." GUI için WarBender'e yönlendirir. Çalışmak için resmî Warband module system'in `modules/Native/Module_system 1.171` + `Module_data 1.171` olarak açılmasını, Python 2.7'yi ve `requirements.txt` paketlerini ister; `samples/cheat.cmd` çıktı save dosyasının üzerine **uyarısız yazacağını** açıkça söyler.
- **Kayıt şeması (18 kayıt türü):** `warbend/game/mount_and_blade/__init__.py:1-2` başlığı dosyanın `MnBSaveGameEditor`'ın `SaveGameStructure.cfg`'sinden ve M&B modding wiki'sinden türetildiğini yazar. `records(slots)` (satır 13-352) şu kayıtları tanımlar: `header` (satır 15: `magic_number`, `game_version`, `module_version`, `savegame_name`, `player_name`, `player_level`, `date`), `trigger`, `simple_trigger`, `note`, `quest` (16 `note` dizisi + `slots`), `info_page`, `site`, `faction`, `map_track`, `party_template`, `party_stack`, `party`, `player_party_stack`, `map_event`, `item`, `item_kind`, `troop`, `game`. Sihir/sürüm alanları düz `int32` olarak okunur; bu yapıda sihir sabiti veya sürüm aralığı doğrulaması görülmez.
- **Veri modeli:** `warbend/data/types.py` aralık doğrulamalı `uint8/uint16/int32/uint32/int64/uint64`, `bool8/bool32`, `float32`, `pstr`, `color` tiplerini tanımlar; `data/record.py` `@record` dekoratörü, `data/array.py` sabit boyutlu `array`/`bit_array`, `data/id_ref.py` tabloya başvuran kimlikler, `data/enum.py` enum/flags, `data/mutable.py` `parent/path/root/selector/transaction` sağlar.
- **İkili okuma/yazma:** `warbend/serialization/binary.py` (`format_name='binary'`) tipleri `struct.Struct('=B/H/l/L/q/Q/f')` ile okur/yazar; `pstr` = `int32` uzunluk + baytlar; `Array` düz struct ile toplu ya da öğe öğe; `BitArray` `bitstruct.compile` ile; `Record` alanları sırayla okunur/yazılır. `load` sonunda `assert reader.read() == b''` ile artık veri kalmamasını denetler (dosya sonuna kadar tüketim); `save` ilerleme çubuğuyla yazar. `serialization/xml.py` (`format_name='XML'`) aynı modeli XML'e yazıp geri okur; float'ta `_raw` ve `_r` alanlarıyla bit düzeyi tutarlılığı denetlenir.
- **İşlem (transaction) ve geri alma:** `data/transaction.py` `Transaction` sınıfı `begin/rollback/commit` ile değiştirilmiş (`mutable`) nesnelerin önceki değerlerini geri yükler; context manager hata durumunda `rollback` yapar. `samples/cheat.py` tüm toplu değişiklikleri `with transaction(game):` içinde yapar.
- **Slot türleri:** `game/mount_and_blade/native/__init__.py` `records(Slots())` ile Native kayıtlarını kurar. `native/slots.py` slot adlarını kit sabitlerinden (`module_constants`, `ID_troops`, `header_*`) çıkarır: `slot_faction_*`, `slot_quest_*`, `slot_lord_*` gibi tipli haritalar; `array_troops` sözlüğü (banner renk dizisi, log array, temp array, stack selection, notification menüsü vb. için sahte troop'lar üzerinden dizi taklidi) ve `troop_slots()` bu sahte troop'larda `array(t, troop.num_slots)` döndürür.
- **Module system bağı:** `warbend/game/module_system.py` `module_info`, `header_*`, `ID_*`, `module_*` dosyalarını `PYTHONPATH`'ten import eder ve `module_info.__file__` yanındaki `variables.txt`'yi global değişken listesi olarak okur; bulamazsa TaleWorlds indirme adresini basıp çıkar. Yani kütüphane kitin Python 2 kaynaklarına çalışma zamanında bağlıdır.
- **Örnekler:** `samples/cheat.py` oyuncu ve yoldaşlara eşya/şövalye zırhı/modifier atar, lordlara `lord_reputation_type`, `troop_wealth`, `troop_player_relation` ve karar tohumu (`troop_set_decision_seed`) yazar, şehir `town_prosperity`/`center_player_relation` değiştirir; `samples/interactive.py` ptpython veya `code.interact` REPL'ini kit ve Native kayıtlarıyla açar; `samples/env_check.py` ortam kontrolü.
- **Test yokluğu:** `git ls-files` içinde test dosyası/klasörü ve örnek `.sav` dosyası yoktur; yalnız `samples/` vardır.

## Lisans ve kod alınabilir mi

- **Kod alınabilir (MIT).** `LICENSE` dosyası "MIT License, Copyright (c) 2018 Pavel Minaev"; `setup.py` ve GitHub API lisansı da MIT. Kopyalanan/uyarlanan her parçada telif ve MIT izin bildirimi korunmalıdır. UW lisansı PolyForm-Noncommercial-1.0.0 ile uyumludur; Rust portu/uyarlaması bu koşulla yapılabilir.
- **Köken notu:** `warbend/game/mount_and_blade/__init__.py:1-2` dosyanın MnBSaveGameEditor'ın `SaveGameStructure.cfg`'sinden ve modding wiki'sinden türetildiğini belirtir. WarBend'in MIT lisansı kendi kodunu kapsar; bu türetilmiş alan şeması aktarılırken kaynak/köken atfı korunmalı, MnBSaveGameEditor'ın lisansı ayrıca kontrol edilmelidir (bu raporda doğrulanmadı).
- Module system dosyaları depoda yeniden dağıtılmaz; kullanıcı resmî kiti kendisi indirir. Çalışma zamanında TaleWorlds kitine bağlı olması kod lisansını değiştirmez, ancak kit dosyaları UW deposuna kopyalanamaz.

## UW'ye somut kazanç

- **Rust `.sav` okuyucu/yazıcı için alan şeması:** `header` (magic/game_version/module_version, oyuncu adı/seviye/tarih) ve 18 kayıt türünün alan sırası, tipleri, sabit uzunluklu dizileri (`notes` 16, envanter vb.), `id_ref` bağları; S1 eski kayıt deneyi, G10 eski `.sav` açma, Save Guard ve `$uw_save_schema`/`migrate` için şema taslağı ve karşılaştırma oracle'ı.
- **Slot adı/türü eşlemesi:** `native/slots.py` `slot_*` sabitlerini türlü alanlara ve array-troop konvansiyonuna bağlar; Studio save düzenleyicide slotları `slot_lord_reputation_type` gibi anlamlı adlarla göstermek ve yazma türünü seçmek için örnek yerleşim.
- **İşlem/geri alma modeli:** `with transaction(game):` ile toplu değişikliği geri alınabilir yapma fikri, Studio save düzenleyicinin her hücre düzenlemesini snapshot/undo altında tutmasına doğrudan örnektir (WarBender raporundaki `Game.Snapshot` ile aynı çizgi).
- **XML dump ve geri yükleme:** Save'i XML'e döküp XSLT/betikle toplu güncelleme ve geri alma fikri; UW testlerinde eski/yeni save farkını okunabilir karşılaştırma ve altın fixture üretimi için iş akışı örneği.
- **Senaryo listesi:** `samples/cheat.py` gerçek modlama senaryoları (yoldaş ekipmanı, lord ilişkileri, karar tohumu, şehir refahı, sahte dizi troop'ları) — save düzenleyici kabul testleri için örnek liste.
- **Sınır:** Doğrudan çalışma zamanı bağımlılığı olarak alınmamalıdır (Python 2.7, tek `uw.exe` dağıtımı ve Rust-first yönü); yalnız Rust portu için referans/oracle.

## Maliyet (gün)

- **4–7 gün (tahmin):** `warbend/` paketinin 2.192 satırının Rust portu — kayıt tipleri, ikili okuma/yazma, `id_ref`/slot türleri, module system sabitlerinden ad çözümü, XML dump/geri yükleme ve testler; gerçek Native `.sav` kopyalarıyla doğrulama.
- **0,5–1 gün:** Yalnız alan sırası/tip tablosunu çıkarıp Rust şema taslağı hazırlamak (kod portu olmadan). XML dump fikri için +0,5 gün.
- Python 2.7 oracle'ı kurup WarBend'i çalıştırmak ayrı bir ortam gerektirir (`bitstruct>=3.7.0`, `functools32`); bu incelemede çalıştırılmadı.

## Riskler ve tuzaklar

- **Python 2.7 zorunluluğu:** `long`, `maxint`, `iteritems`/`itervalues`, `setup.py` sınıflandırıcısı Python 2; modern Python 3 veya UW içinde çalıştırılamaz; yürütmek için izole Python 2 ortamı gerekir.
- **Bakımsızlık:** Son commit 2018-05-27, 4★, arşivli değil ama 8 yıldır hareketsiz; hata için upstream destek beklenmemeli.
- **Test ve örnek veri yok:** Otomatik test yoktur, örnek `.sav` yoktur; kodun gerçek save'lerdeki davranışı bu raporda çalıştırılarak değil yalnız kod okunarak değerlendirildi. `load` sonundaki `assert` (artık veri) ve `save` sırasındaki tip kontrolleri hatalı dosyada sert durabilir.
- **Sürüm ve oyun konvansiyonları:** `header.game_version`/`module_version` alanları vardır ama kabul/uyum denetimi görülmez; `array_troops` gibi oyun içi dizi taklidi konvansiyonları ve Native dışı modlarda farklı slot anlamları kırılgandır. Yalnız hedef sürümün gerçek save'iyle doğrulanmalıdır.
- **Veri kaybı riski:** `save()` doğrudan hedefe yazar; transaction yalnız bellekte geri alır; otomatik yedek, geçici dosya veya round-trip doğrulaması yoktur. README/örnek de üzerine uyarısız yazmayı kabul eder. UW tarafı kendi yedek + doğrulama akışını kurmalıdır.
- **Köken zinciri:** MnBSaveGameEditor `SaveGameStructure.cfg` ve modding wiki'sinden türetme notu nedeniyle lisans/atıf zinciri ayrıca kontrol edilmelidir.

## Öneri

**Uyarla / referans olarak al (P1).** Bağımlılık olarak eklenmez; Rust save okuyucu/yazıcı işi açıldığında ilk somut adım: `warbend/game/mount_and_blade/__init__.py` ve `warbend/game/mount_and_blade/native/slots.py` dosyalarından alan sırası/tip/slot tablosunu çıkarıp `uw_sim`/save şeması taslağına dönüştürmek; izole bir Python 2.7 ortamında WarBend'i gerçek bir Native `.sav` kopyası üzerinde (aslına dokunmadan) XML dump için koşturup Rust okuyucunun ilk altın karşılaştırmasını üretmek; MIT telif/lisans bildirimini ve MnBSaveGameEditor köken notunu README/commit'e yazmak.
