# cartographer (Swyter)

> **Özet:** Warband stratejik haritası (`map.txt`) ve `module_parties.py` konumlarını 3B önizleyip düzenleyen, `map.txt` kaydeden ve OBJ gidiş-dönüşü yapan LuaJIT/OpenGL masaüstü aracı. Lisans beyanı **yok**: kodu kopyalanamaz, ancak `map.txt` yazıcısı/OBJ/WSE2 değişkenleri için davranış ve format referansı olarak P0 değerindedir.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/Swyter/cartographer> |
| Son commit | 2026-11-17, `32375ef` (GitHub API `repos/Swyter/cartographer`: `pushed_at=2026-11-17T12:26:16Z`, varsayılan dal `revamp`; klon `git log -1`: 2026-11-17 13:25:15 +0100, "add the .obj extension when exporting…") |
| Lisans | **Yok / belirsiz** — GitHub API `license=null`; kök dizinde `LICENSE`/`COPYING` yok; tüm metin dosyalarında lisans/copyright taraması yalnızca bir yerleşim adına ("Mit Nun") rastladı; `Readme.txt` yalnız Lua/LuaJIT, SOIL, LuJGL teşekkürünü yazıyor, lisans şartı koymuyor. Erişim: 2026-12-18 |
| Klon | `_yerel/acikkaynakarastirma/repolar/cartographer/` — SHA `32375ef7f729c0a00f7071c5b13f4ab0c21e76ef` (`git rev-parse HEAD`) |
| Dil / boyut | Lua/LuaJIT (uygulama kodu ~1.950 satır: `cartographer.lua` 602, `mab-map.lua` 473, `mab-parties.lua` 330, `winapi.lua` 201, `mab-font.lua` 149, `soil.lua` 106, `mab-msys.lua` 80, `vectors.lua` 63, `mab-registry.lua` 43; ayrıca 8.021 satırlık `lujgl.lua` FFI bağlaması), C registry 176 satır, `res/` örnekleri, Windows için `luajit.exe`/DLL'ler; GitHub boyutu 10.838 KB |
| Öncelik | **P0** — Studio Map Editor 2.0 / `map.txt` yazıcısı ve OBJ/WSE2 round-trip testleri için en doğrudan davranış referansı (kod alınamaz) |

## Ne yapar (kanıtlı)

- **3B harita görüntüleyici/düzenleyici:** `cartographer.lua` OpenGL+GLFW FFI ile 800×600 pencere açar (`:1-6,50-52`), oyunun `Modules/<mod>/map.txt` dosyasını ve `module_parties.py`'yi yükler (`:62,74,78`), partileri araziye oturtur (`mab-parties.lua:290-330`). Girdi: sol tuş+fare kamera, sağ tuş seçim, tekerlek yükseklik, R döndür, G zemine taşı, Ctrl×3 hız, Tab faceted/smooth (Readme.txt "The instructions"; `cartographer.lua:113-114,430-434`). W/S ve ok tuşlarıyla kamera hareketi kodu `:113-120`'de görülür.
- **Klavye akışı** (`cartographer.lua:442-465`): F7 OBJ içe al (`loadobj`), F8 OBJ dışa ver (`saveobj`), F5 `map.txt` kaydet (`save(mod.."\\map.txt", true)`), F6 yeniden yükle, F9 düzenlenmiş partileri `module_parties.py`'ye kaydet, F10 partileri yeniden yükle. Readme.txt'deki "west: map / mid: obj / east: parties / outer keys: save / inner keys: load" hatırlatması bu kısayol düzenini anlatır (F5/F7/F9 kaydeder, F6/F10/F7 yükler).
- **`map.txt` okuma** (`mab-map.lua:124-171`): satırları boşlukla böler; ilk sayı vertex sayısı `vtx`, `vtx+2`. satır face sayısı `fcs` (`:140-142`); vertex satırları 3 sayı, koordinatlar `(-x, z, y)` olarak iç modele alınır (`:149`); face satırında ilk alan terrain türü (`r[1]`→`curr[11]`), 4–6. alanlar 1 tabanlı üçgen köşe indeksleri (`:155-160`). Eksen tersse yeniden eşler (`:166-170`).
- **`map.txt` yazma** (`mab-map.lua:173-198`): önce mevcut dosyayı `map.txt.OLD-YYYY.MM.DD-HH.MM.SS` adıyla yedekler (`:175`), sonra sırasıyla vertex sayısı, `%.6f %.6f %.6f` vertex'ler, face sayısı ve `"%d 0 3 %d %d %d\n"` biçiminde (terrain, sabit 0, 3, üç köşe) face'leri yazar (`:178-195`).
- **OBJ gidiş-dönüşü ve materyaller** (`mab-map.lua:239-345+ ve 347+`): `saveobj()` `.obj` uzantısını gerekirse ekler (`:242-245`), `v`/`g`/`usemtl`/`f` satırları yazar, terrain başına grup/material üretir ve `swycartographer.mtl` dosyasını renklerle birlikte yazar (`:247-283,288-302`); `loadobj()` OBJ okur, `usemtl` adından terrain türünü çıkarır ve `.1` gibi Blender soneklerini temizler (`:347-375`). Terrain türleri tablosu (`rt_water=0 … rt_deep_water=15`, resmi olmayan deep_water dahil) `mab-map.lua:4-34`, renkler `:63-79`.
- **WSE2 doku varyantları** (`mab-map.lua:81-105`; Readme.txt "WSE2 texture variants"): face türü `terrain_type + 256 * variant` (variant 1–127), materyal adı `map_<terrain>_<variant>` (ör. `map_plain_2`); oyun mantığı yalnız temel terrain türünü görür. OBJ'de varyant adı `plain_2` gibi sona eklenir, Blender'da aynı adlı materyal atanıp geri alınır.
- **Parti düzenleme** (`mab-parties.lua:177-221,223-288`): `module_parties.py` içindeki Python tuple satırlarını kendi ayrıştırıcısıyla okur; kayıtta dosyayı satır satır kopyalayıp yalnız değişen partinin eski koordinat/rotasyon metnini regex ile yeni değerlerle değiştirir (`:246-265`), istenirse satır sonuna `#[swycartographr] prev. coords: …` yorumu ekler (`:267-273`). Bu yaklaşım biçim/sözdizimi değişimine kırılgandır.
- **Paketteki örnekler:** `res/mod/map.txt`, `res/mod/data/FONT_DATA.XML`, `res/mod/textures/FONT.dds`, `res/msys/module_info.py`, `res/msys/module_parties.py` ve `src/` altında lregistry/def dosyaları. `Readme.txt` bu aracı "erken aşama; asıl amaç Star Wars Conquest modu için dünya partilerini gerçek zamanlı konumlandırmak" diye tanımlar.

## Lisans ve kod alınabilir mi

- **Kod kopyalanamaz.** GitHub API lisansı `null`, kökte lisans dosyası yok, metinlerde açık lisans beyanı yok. UW kuralı gereği lisanssız/belirsiz kaynak yalnız **fikir, davranış ve format gözlemi** için okunur; Lua kodu, C registry kodu, yorumlar veya readme metni kopyalanmaz/çevrilmez.
- **Bundled ikililer dağıtılmaz:** `luajit.exe`, `lua51.dll`, `glfw.dll`, `soil.dll`, `msvcr100.dll`, `registry.dll` depoda gömülü; kendi lisansları belirsiz/üçüncü tarafa ait, UW deposuna veya kurulumuna alınmamalıdır.
- **Örnek veriler:** `res/mod/map.txt` ve `res/msys/module_parties.py` muhtemelen oyun/mod verisinden türetilmiş örneklerdir; lisans yokken UW test fixture'ı olarak kopyalanmamalı, sentetik fixture üretilmelidir.
- **Format gerçekleri:** `map.txt` satır düzeni ve WSE2 `terrain + 256*variant` kuralı birer olgu olarak bağımsız Rust kodu yazılırken kullanılabilir; ancak bunların bizim parser/yazıcımızla doğrulanması gerekir (ikincil kaynak: RAPOR §7'deki forum `map.txt` açıklaması ve Native dosyası). Lisanssız repo "normatif şartname" sayılmaz.

## UW'ye somut kazanç

- **Studio Map Editor 2.0 / `uw_map` yazıcısı:** Bugün Rust tarafı `map.txt`'yi yalnız okur (raster + 3B mesh) ve derleyicide yalnız doğrulayıp kopyalar/tek düğüm ön ayarı üretir; keyfi dünya haritası düzenleyip **kaydetme yoktur** (`studio/src-tauri/src/map_terrain.rs:138,368`; `crates/uw_cli/src/core_build_map_preset.rs:125-127,258-293`). Cartographer'ın `mab-map.lua:173-198` yazıcı davranışı; satır düzeni, `.OLD-<zaman>` yedekleme, yuvarlama ve `0 3` sabitleri için kabul testi referansıdır.
- **OBJ gidiş-dönüşü:** Map Editor 2.0'ın Blender iş akışı için `v`/`g`/`usemtl`/`f` çıktısı, terrain→materyal adı eşlemesi ve import'ta Blender sonek temizliği (`mab-map.lua:239-375`) doğrudan uyarlanacak davranış listesini verir.
- **WSE2 varyant desteği:** `terrain + 256 * variant` ve `map_<terrain>_<variant>` kuralı (`mab-map.lua:81-105`) Studio harita render'ında face rengi/varyant seçimi ve ileride `map.txt` yazıcısında varyantlı face üretimi için P1/P0 arası somut bir yetenektir.
- **Parti yerleşimi:** Map paneli zaten parti koordinatlarını tablo alanı olarak kaydeder (`studio/src/panels/map/index.tsx:1523`), ancak Cartographer'ın "arazi üçgeni ağırlık merkezinden zemin yüksekliği" yaklaşımı (`mab-parties.lua:290-330`) yerleştirme sırasında otomatik zemine oturtma önerisi olarak değerlendirilebilir.
- **UX davranışları:** F5–F10 kısayol düzeni, seçili parti için R/G (döndür/zemin) ve "dış tuşlar kaydet/iç tuşlar yükle" yerleşimi (Readme.txt; `cartographer.lua:442-465`) Studio Map Editor'ün kısayol ve güvenli kaydetme akışı için referanstır.

## Maliyet (gün)

- **Kod alımı yok (0 gün).** Lisans olmadığı için uyarlama maliyeti yoktur; tek maliyet bağımsız Rust yazımıdır.
- **Bağımsız `map.txt` oku/yaz + OBJ round-trip:** tahminen **2–3 gün** (mevcut okuyucuyu ortak modele çıkarma, yazıcı, `.OLD-` yedekli atomik kaydetme, sentetik fixture'larla round-trip ve OBJ testleri). WSE2 varyantlı face encode/decode + material adı eşlemesi ek **0,5–1 gün**. 3B düzenleme UI'ı ayrı iş maddesidir.

## Riskler ve tuzaklar

- **Lisans yokluğu:** Kod, yorum, sabit tablo veya örnek veri kopyalanamaz. Geliştirici "formatı gördüm" diye Lua satırlarını birebir çevirmemeli; davranışı bağımsız testlerle tarif edip Rust'ta sıfırdan yazmalıdır.
- **Eksen/yuvarlama farkları:** `mab-map.lua:149,166-170,181` X işaretini çevirip Y/Z takas ediyor; oyun sürümüne göre `aretheaxisreversed` kontrolü var. Yazıcı `%.6f` yuvarlaması yapar; kayıpsız round-trip iddiası ancak gerçek dosyalarla doğrulanır.
- **Kırılgan parti düzenleme:** `mab-parties.lua:246-265` eski koordinat metnini regex ile bulup değiştirir; ondalık basamak/yorum/biçim değişince ıskalayabilir. Studio'nun tablo kaydı yolu (`tableSaveRecordFields`) bundan daha güvenlidir; örnek alınacak şey kaydetme akışı ve UX'tir.
- **Doğrulanmamış davranış:** Depoda test yok; `map.txt` alanlarının ikinci değeri (bizim doğrulayıcıda "herhangi tam sayı, korunur" denir; `core_build_map_preset.rs:129-137`) ve `.obj` materyal adı `map_<terrain>_<variant>` yorumu oyun içi deneyle teyit edilmelidir. DeepWater=15 yorumda "resmi değil" diye işaretli (`mab-map.lua:17`).
- **Platform:** Windows'a özgü DLL'ler, dosya yolları (`\\`), registry; başka platformda çalışmaz. Bağımlılık yapılamaz.
- **Aşırı güven:** Readme "erken aşama" diyor; aracın kaydetmesini kabul testi yerine koymak veri kaybına yol açabilir. Her zaman yedek + staging + oyun içi doğrulama gerekir.

## Öneri

**Yalnız referans (davranış/format/UX); kodu kopyalama.** İlk somut adım: Map Editor 2.0 için iki üçgenli sentetik `map.txt` + OBJ goldens üretip Rust oku/yaz round-trip testlerini kurmak; yazıcıda `.OLD-<zaman>` yedekleme davranışını örnek almak; ikinci adım WSE2 `terrain + 256 * variant` encode/decode desteğini ekleyip oyun deneyi kuyruğuna (`CHECKUP`) yazmak. Harita düzenleme UI'ında 3B/2B araç çubuğu, kısayol ve "iç=oku, dış=yaz" zihin modeli için referans olarak tutulmalıdır.
