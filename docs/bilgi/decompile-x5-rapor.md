# X5 Bayt Eşitliği Kapısı + X3c Kayıt Gövdeleri — Rapor (2026-12-10)

> Entegratör notu: bu belge `docs/HARITA.md`'ye aynı commit'te işlenmeli
> (yoksa `docs_map` testi kırılır). Commit/push bu oturumda yapılmadı.

## Sonuç (özet)

- **Native `.txt → UW (uw decompile) → proje → kit ile .txt` gidiş-dönüşü:
  yeniden üretilen 32 dosyanın 31'i bayt bayt aynı.** Tek fark
  `item_kinds1.txt`'te 1 bayt (boşluk). Kalan 2 dosya (`map.txt`,
  `game_variables.txt`) kit çıktısı değil, motor verisi — yeniden derleme
  kapsamı dışında (aşağıda).
- **X3c tamam:** op tablolarının (scripts/menus/dialogs/mission_templates/
  presentations/triggers/simple_triggers) kayıt gövdelerindeki skaler
  alanlar artık okunuyor; `records/<table>.uw` bu 7 tabloda da tam kayıt
  gövdesi basıyor. Toplam kayıt: 20 tabloda 8.981 → **27 tabloda 12.815**.
- Canlı decompile (Native kopyası): 5.551 blok, 83.227 işlem, tamamı
  yapılandırılmış (raw 0, failed 0), bilinmeyen işlem kodu yok, hata yok,
  placeholder 0. Light & Darkness kopyasında da aynı: 16.030 kayıt,
  27 tablo, hata yok, placeholder 0 (bayt kapısı LND'de koşulmadı).

## Yöntem (X5 harness'ı)

Steam klasörüne hiç yazılmadı; her şey `TEMP\opencode\x5-decompile\` altında:

1. Native'in 34 `.txt` dosyası `src\` altına kopyalandı.
2. `uw decompile src` koşuldu (çıkış `src\uw\`, atlas
   `target/uw-staging/atlas.json`).
3. `uw new nativeproj --from native` ile proje iskeleti kuruldu
   (6.194 dosya, 12.815 kayıt, 1.111 oyun adı).
4. Harness (Python, geçici): decompile'ın `records/*.uw` kayıtları proje
   dosyalarındaki aynı kayıtlarla değiştirildi (eşleşme: tablo + atlas
   kaydı + yineleme sırası; proje başlık satırı korundu — oyun adı
   biçimi `uw.lock` düzenini bozmasın diye). 12.815 kaydın tamamı eşleşti.
5. `uw build-project nativeproj --compare-native --no-install`
   (kit: `Module_system 1.171`, `UW_KIT` ile verildi; çıkış
   `target/uw-build/nativeproj/staging/out`).
6. Çıktılar `src\` kopyalarıyla bayt bayt karşılaştırıldı (bu tablodaki
   sayılar bu karşılaştırmanın çıktısıdır).

## Bayt kapısı tablosu (Native, 34 dosya)

| Dosya | Sonuç | Asıl (bayt) | Yeniden (bayt) |
|---|---|---:|---:|
| actions.txt | EQUAL | 68.690 | 68.690 |
| conversation.txt | EQUAL | 863.921 | 863.921 |
| dialog_states.txt | EQUAL | 37.720 | 37.720 |
| factions.txt | EQUAL | 13.301 | 13.301 |
| game_variables.txt | NOT-REBUILT | 56.755 | — |
| info_pages.txt | EQUAL | 13.780 | 13.780 |
| item_kinds1.txt | **DIFF (1 bayt)** | 99.103 | 99.102 |
| map.txt | NOT-REBUILT | 1.636.114 | — |
| map_icons.txt | EQUAL | 10.444 | 10.444 |
| menus.txt | EQUAL | 301.236 | 301.236 |
| meshes.txt | EQUAL | 66.955 | 66.955 |
| mission_templates.txt | EQUAL | 367.329 | 367.329 |
| music.txt | EQUAL | 2.508 | 2.508 |
| particle_systems.txt | EQUAL | 22.828 | 22.828 |
| parties.txt | EQUAL | 33.181 | 33.181 |
| party_templates.txt | EQUAL | 5.491 | 5.491 |
| postfx.txt | EQUAL | 1.210 | 1.210 |
| presentations.txt | EQUAL | 316.262 | 316.262 |
| quests.txt | EQUAL | 8.887 | 8.887 |
| quick_strings.txt | EQUAL | 58.772 | 58.772 |
| scene_props.txt | EQUAL | 99.661 | 99.661 |
| scenes.txt | EQUAL | 98.571 | 98.571 |
| scripts.txt | EQUAL | 1.163.507 | 1.163.507 |
| simple_triggers.txt | EQUAL | 85.129 | 85.129 |
| skills.txt | EQUAL | 4.412 | 4.412 |
| skins.txt | EQUAL | 5.792 | 5.792 |
| sounds.txt | EQUAL | 18.493 | 18.493 |
| strings.txt | EQUAL | 477.373 | 477.373 |
| tableau_materials.txt | EQUAL | 16.839 | 16.839 |
| tag_uses.txt | EQUAL | 52 | 52 |
| triggers.txt | EQUAL | 15.166 | 15.166 |
| troops.txt | EQUAL | 569.489 | 569.489 |
| variable_uses.txt | EQUAL | 4.023 | 4.023 |
| variables.txt | EQUAL | 36.885 | 36.885 |

Özet: **EQUAL 31/34** (yeniden üretilen 32'nin 31'i). Baseline
(`kit-meta/native.baseline.json`) ile karşılaştırmada `strings.txt`
"farklı" görünür (477.373'e karşı baz 477.268): baz `.py` yolunun
çıktısıdır; Steam'deki aslıyla bayt eşit olan `.txt` yoludur — yani
ölçüm asıl dosyaya göredir, baz farkı değildir.

### Tek bayt farkı: item_kinds1.txt

İlk fark offset 66.139: `itm_sword_viking_1` kaydında asıl metin
`sword_viking_c_scabbard␣␣3458...` (çift boşluk), yeniden derlenen tek
boşluk. Kök neden: atlas değerinde mesh adı `"sword_viking_c_scabbard "`
(sonda boşluk, kaynak `.py` özelliği); `.txt` tokenizer boşluğu
taşıyamaz, bilgi derlenmiş dosyada zaten kayıptır. Anlam farkı yok.
Bilinçli olarak düzeltilmedi (korunan-boşluklu tokenizasyon bütün
items ayrıştırıcısını riske atar; tek bayt/tek kayıt).

### NOT-REBUILT ikisi

- `map.txt`: motor harita verisi; kit yazmaz, proje taşımaz (harita ayrı konu).
- `game_variables.txt`: motorun çalışma anında yazdığı değişken değerleri
  dökümü; kit çıktısı değildir.

## X3c: eklenen kayıt ayrıştırıcıları

Hepsi atlas-değeri biçiminde `(id, value)` döndürür ve `records/` altına
basılır; alan düzenleri kit yazıcılarından + atlas örneklerinden doğrulandı:

| Tablo | Dosya | Alanlar |
|---|---|---|
| scripts | `scripts.txt` | `[ad, blok]`, zamanlıysa `[ad, zaman, blok]` |
| menus | `menus.txt` | `[ad, bayraklar(u64), metin, mesh, giriş bloğu, {list: seçenekler}]`; seçenek `[ad, koşul, metin, sonuç, sıçrama?]` (`.` yoksa 5. alan yok) |
| dialogs | `conversation.txt` | `{list: [konuşmacı, giriş durumu, koşul, metin, çıkış durumu, sonuç, ses?]}`, durumlar `dialog_states.txt` sırasından |
| mission_templates | `mission_templates.txt` | `[ad, bayraklar, tür, açıklama, {list: spawn grupları}, {list: tetikler}]` |
| presentations | `presentations.txt` | `[ad, bayraklar, mesh indeksi, {list: [[olay, blok], …]}]` |
| simple_triggers | `simple_triggers.txt` | `[aralık, blok]` |
| triggers | `triggers.txt` | `[denetleme, gecikme, yeniden, koşul, sonuç]` |

Kayıt sayıları (canlı koşu): scripts 610, menus 217, dialogs 2.773,
mission_templates 50, presentations 49, triggers 25, simple_triggers 110
— atlas sayılarıyla birebir.

Değerlerin atlas ile karşılaştırması (sayı/çıplak-kod yazımları
normalize edilerek): kalan farklar yalnızca bilinen, bayt açısından
güvenli sınıflar — yerel değişken adları (`:l5` ↔ atlas `:cur_scene`;
`.txt` yalnız sırayı tutar), metinlerde boşluk↔alt çizgi (yazıcı ikisini
de aynı tokene çevirir) ve benzeri. Bayt kapısının 31/32 eşitliği bunun
kanıtıdır: anlam farkı üreten fark kalmadı.

## X5 koşusunda bulunan ve düzeltilen hatalar

1. **Register operandları (`crates/uw_decomp/src/txt/decode.rs`):**
   tag-1 operandları `"reg0"` dizgisine çevriliyordu; bu, proje
   derlemesinde kit'e çıplak Python tanımlayıcısı olarak gidip
   `Illegal Identifier:reg4` uyarılarıyla yanlış yazılıyordu (6 op
   tablosu kısa çıkıyordu). Artık atlas biçiminde etiketli tam sayı
   kalıyor (`records_c` ile aynı); yazdırıcı `reg0` sabit adına çevirip
   derleyici tam sayıya geri çözüyor. 6 tablo bununla bayt eşit oldu.
2. **Blok bulucu yanlış pozitifleri (`crates/uw_cli/src/decompile.rs`):**
   sözdizimsel arama, parti koordinat çifti `[1, 1]`'i ve yığın
   demetini `[37, 3, 6]` işlem bloğu sanıp `ops { … }` basıyordu;
   kit `process_parties.py`/`process_party_tmps.py` yarıda kesiliyordu
   (parties 358 bayt, party_templates 2.979 bayt çıkıyordu). Artık kayıt
   atlas'ta biliniyorsa blok yolları atlas çıkarıcılarından
   (`extract::all`, `uw new` ile aynı) alınıyor; bilinmeyen kayıtlar
   sözdizimsel aramaya düşüyor. İki tablo da artık bayt eşit.
3. **Animasyon/parçacık kuyruk alanları
   (`crates/uw_decomp/src/txt/records_c.rs`):** ayrıştırıcı, hiçbiri
   olmayan kuyruğu da varmış gibi üretiyordu. Kit yazıcısı eksik alanı
   düz `0`/`0.0` tokeniyle yazar, var olanı `%d`/`%f` ile; ikisini
   ayıran token metninin kendisi. Ayrıştırıcı artık token metnine bakıp
   kaynağın gerçekten hangi alanları yazdığını koruyor
   (actions + particle_systems bayt eşit oldu).
4. **Placeholder sayımı (`decompile.rs`):** metin içindeki `#`
   karakteri de sayılıyordu (9 sahte uyarı; ör. `@Candidate #1:`).
   Artık yalnız çözülmemiş `#<sıra>` adlı operandlar sayılıyor: 0.

## Testler

- `cargo test -p uw_decomp`: **255 passed, 0 failed** (lib 144 +
  entegrasyonlar). Yeni birim testler: scripts/menus/dialogs/
  presentations/triggers/mission_templates kayıtları, token-duyarlı
  kuyruklar, register biçimi, placeholder biçimi.
- `cargo test -p uw_cli --bin uw decompile`: **6 passed, 0 failed**.
- Canlı kapı: yukarıdaki 34 dosyalık tablo (komut çıktısından).
- `kit_identity` hatası bu oturumda dokunulmadı (bilinen önceden var olan).

## Kalan boşluklar (sıralı)

1. `item_kinds1.txt` 1 bayt (yukarıda; kök neden `.txt`'te kayıp bilgi).
2. **Viking Conquest bayt kapısı koşulmadı.** Harness Native atlasına
   bağlı (kayıt eşleştirme atlas kimlikleriyle); VC için atlas'sız
   eşleştirme (yalnız sıra) gerekir. Canlı decompile VC'de de koşulabilir
   (op adları atlas'tan), ama bayt ölçüsü Native kalıbıyla değildir.
3. **Değer yazımı farkları (bayt-güvenli):** yerel adlar, boşluk/alt
   çizgi, müzik parça adı (`.txt`'te yoktur, dosya kökü kullanılır),
   asker adında büyük/küçük harf — hiçbiri yeniden yazımı etkilemiyor;
   değer-düzeyi atlas eşitliği istenirse sınıf sınıf kapatılır.
4. **Ertelenen sağlamlık (bilinçli yapılmadı):** aşamalı yayın (başarısız
   koşuda son sağlam `uw/` çıktısının korunması) ve sembolik bağla
   güvenli yazma. İkisi de uyarı değil sessiz veri kaybı yolu açabilir;
   mevcut akış yazımları doğrudan yapıp bildiriyor. Ayrı, testli bir
   iş olarak ele alınmalı (bkz. DEVIR ertelenenler).
5. `docs_map` kaydı: bu dosyanın HARITA satırı entegratörde.

## Değişen dosyalar

- `crates/uw_decomp/src/txt/mod.rs` — `dialog_states.txt` listesi + çözücü
- `crates/uw_decomp/src/txt/ops.rs` — `block_json`/`num_json` yardımcıları
- `crates/uw_decomp/src/txt/decode.rs` — register operandı tam sayı kalır
- `crates/uw_decomp/src/txt/scripts.rs` — `parse_script_records`
- `crates/uw_decomp/src/txt/menus.rs` — `parse_menu_records`, `parse_dialog_records`
- `crates/uw_decomp/src/txt/triggers.rs` — simple/triggers/mission_template kayıtları
- `crates/uw_decomp/src/txt/presentations.rs` — `parse_presentation_records`
- `crates/uw_decomp/src/txt/records_c.rs` — token-duyarlı kuyruk alanları
- `crates/uw_cli/src/decompile.rs` — op-tablo kayıtları `records/`'a;
  atlas çıkarıcı blok yolları; placeholder sayımı
