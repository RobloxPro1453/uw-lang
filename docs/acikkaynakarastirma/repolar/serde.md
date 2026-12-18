# serde

> **Özet:** Rust'un fiilî standart serileştirme/deserileştirme çatısı (MIT OR Apache-2.0); UW zaten 10 crate'te doğrudan `serde`/`serde_json` kullanıyor, dolayısıyla yeni bağımlılık değil. Asıl kazanç, `uw_sim`'in bellekteki `FlowSave` benzeri kayıtlarını dosyaya, açık şema sürümü ve ileri/geri uyum kararıyla taşımak; P0.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/serde-rs/serde> (repo HTML 2026-12-18'de 200; arşiv değil) |
| Son commit | 2026-12-08, `0233d41` — "Release 1.0.230" (`git log -1`: `2026-12-08 14:28:41 -0800`; repo HTML 4.390 commit; GitHub API bu koşuda 403 rate-limit döndü) |
| Lisans | `MIT OR Apache-2.0` — `LICENSE-MIT` (izin metni) + `LICENSE-APACHE` (Apache 2.0, 150 satır), workspace'teki tüm `Cargo.toml`'larda `license = "MIT OR Apache-2.0"`, `README.md:99-111`; GitHub API `license.spdx_id` 403 nedeniyle okunamadı |
| Klon | `_yerel/acikkaynakarastirma/repolar/serde/` — SHA `0233d417233589e5429d6235cacdb93d738d543a` (`git log -1`, `--depth 1`) |
| Dil / boyut | Rust (edition 2021, MSRV 1.71, sürüm 1.0.230); 5 paketli workspace (`serde`, `serde_core`, `serde_derive`, `serde_derive_internals`, `test_suite`); klonda 361 dosya, 1,31 MB; `.rs` satırları: `serde` 4.659, `serde_core` 10.935, `serde_derive` 8.143, `test_suite` 14.533; `test_suite` altında 151 `.rs` dosyası, repoda toplam 416 `#[test]`, 118 `tests/ui/*.rs` derleme-hatası testi |
| Öncelik | **P0** — UW'nin 10 crate'i zaten `serde`/`serde_json`'a bağımlı (`Cargo.lock`: serde 1.0.229, serde_json 1.0.154, toml 0.8.23); mevcut bağımlılıkla `uw_sim` kayıt/snapshot biçimi ve şema sürümleme tasarımı yakın işi doğrudan açar; RAPOR'daki P0 gerekçesi kanıtla doğrulandı, tek düzeltme "yeni eklenecek bağımlılık" değil "zaten var olan bağımlılığın kullanılmayan yüzü" olması |

## Ne yapar (kanıtlı)

- **Reflection'sız trait çatısı:** Veri tipi `Serialize`/`Deserialize` uygular, veri biçimi (JSON, TOML, Postcard, CBOR, RON, MessagePack…) ayrı crate'tir; `Serialize` trait'i `serde_core/src/ser/mod.rs:234`'te, `Serializer` `:355`'te tanımlıdır. `serde/src/lib.rs:273` `#[derive(Serialize, Deserialize)]` makrolarını `serde_derive`'ten yeniden dışa verir; veri biçimlerinin uzun listesi `serde/src/lib.rs` doküman başındadır.
- **`serde_core` ayrımı:** Trait tanımları `serde_core`'a taşınmıştır; `serde_core/src/lib.rs:8-14` bunun gerekçesini açıkça söyler: derive kullanmayan crate'ler `serde_core`'a bağlanınca `serde_derive` ile **paralel derlenir** (derleme süresi kazancı). `serde` yine `serde_core`'u exact sürümle (`=1.0.230`) çeker (`serde/Cargo.toml`).
- **Özellik bayrakları:** `default = ["std"]`, `derive`, `std`, `alloc`, `rc`, `unstable` (`serde/Cargo.toml`; `serde_derive` opsiyonel bağımlılık). `no_std` + `alloc` desteklenir; `serde/build.rs` rustc sürümüne göre özel `__private` modülünü üretir.
- **Zengin derive denetimleri:** `serde_derive/src/internals/attr.rs:158-249` şu alanları işler: `deny_unknown_fields`, `default`, `rename_all`/`rename_all_fields`, `tag`/`content`/`untagged` (iç etiketli, komşu etiketli, etiketsiz enum'lar), `flatten`, `skip`, `borrow`, `remote`, `transparent`, `with`/`serialize_with`, `from`/`try_from`, `bound`, `crate` vb. Bu, elle yazılan JSON okuma-yazma kodunun yerini alır.
- **Test düzeni:** `test_suite/tests/` altında `test_ser.rs`, `test_de.rs`, `test_enum_internally_tagged.rs`, `test_enum_adjacently_tagged.rs`, `test_enum_untagged.rs`, `test_borrow.rs`, `test_remote.rs`, `test_roundtrip.rs`, `test_value.rs`, `macros/` ve `regression/`; `test_suite/tests/compiletest.rs:9-13` `trybuild` ile `tests/ui/**/*.rs` (118 dosya) derleme-hatası testlerini koşar — ancak bu test nightly ister (`rustversion::attr(not(nightly), ignore)`).
- **Sürüm/uyum:** Son commit "Release 1.0.230" (2026-12-08); README rozeti MSRV 1.71 (Rust 1.71). `Cargo.toml` çalışma alanı `syn = "3"` kullanır (`[workspace.dependencies]`).

## Lisans ve kod alınabilir mi

- **Alınabilir (MIT OR Apache-2.0, atıfla).** İki lisans dosyası da klonda: `LICENSE-MIT` ve `LICENSE-APACHE`; beş paketin `Cargo.toml`'unda `license = "MIT OR Apache-2.0"`; `README.md:99-111`. Kod alınırsa dosya başına/commit'e telif + lisans bildirimi ve kaynak bağlantısı konur; pratikte zaten crates.io'dan bağımlılık olarak kullanıldığı için kaynak kopyalamaya gerek yoktur.
- **API notu:** `api.github.com/repos/serde-rs/serde` bu koşuda 403 (rate limit) döndü; `license.spdx_id` okunamadı. Lisans klondaki dosyalar, `Cargo.toml` ve HTML repo sayfasıyla (200) teyit edildi.

## UW'ye somut kazanç

- **Mevcut kullanım (kanıt):** UW'de `serde` bağımlılığı olan crate'ler: `uw_atlas`, `uw_check`, `uw_cli`, `uw_core`, `uw_decomp`, `uw_easy`, `uw_kitrun`, `uw_patch`, `uw_record_patch`, `uw_studio`; `serde_json` bunların çoğunda ve `studio/src-tauri`'de var. `serde_json` özelliği olarak `arbitrary_precision` `uw_core`, `uw_atlas`, `uw_decomp`'ta açık; kök `Cargo.toml:26-28` `serde_json` için dev profile'da `opt-level = 2` veriyor ("15 MB atlas.json ~10x hızlı yüklenir" yorumu). `uw_easy/src/ops.rs:25,76,88` `rename_all = "snake_case"` ve `skip_serializing_if`; `uw_studio/src/data.rs:10-26` `#[serde(default)]` DTO'ları; `uw_studio/src/storage.rs:46-47` JSON okuma. Yani serde zaten veri sözleşmelerinin taşıyıcısı.
- **Asıl boşluk — `uw_sim` kayıt biçimi:** `crates/uw_sim/src/load.rs:1-27` `Vm::save_flows` / `Vm::load_flows` ile akış durumunu, kampanya saatini ve `FlowSpec` listesini **bellekte** (`FlowSave`) tutuyor; dosya biçimi, şema sürümü, ileri/geri uyum yok; belge açıkça RNG, slot, ekran, parti durumunun kapsam dışı olduğunu söylüyor. `FlowSave` ve gelecekteki dünya snapshot'ı `#[derive(Serialize, Deserialize)]` ile işaretlenir; üst düzeyde açık `schema_version` alanı (veya `#[serde(tag = "version")]` enum'u) tutulur; format seçimi (JSON/TOML/Postcard/CBOR) koddan ayrılır. Bugün `uw_sim/Cargo.toml` `[dependencies]` boştur (sıfır bağımlılıklı simülatör) — bu bilinçli bir sınır, serde eklemek karar gerektirir.
- **Şema sürümleme deseni (örnek yerleşim):** `FlowSaveV1 { schema_version: u32, clock: ..., flows: Vec<SavedFlow> }`, eski → yeni dönüştürücü `try_from`; yeni alanlarda `#[serde(default)]` **yerine** `Option<T>` + doğrulayıcı (sessiz varsayılan veri kaybını maskeler); bilinmeyen alanları reddetmek için `#[serde(deny_unknown_fields)]` (dikkat: `flatten` ile birlikte kullanılamaz); eski alan adı için `#[serde(alias = "...")]`; büyük/ortak başlık için `flatten`.
- **Studio ve CLI JSON sözleşmeleri:** `uw explain --json`, `uw words --editor-json`, `uw coverage`, `uw record-patch` çıktıları `serde_json::json!` / `Value` ile elle kuruluyor (`uw_cli/src/words.rs:207,306` gibi); tipli `Serialize` DTO'larına + `skip_serializing_if` / `rename_all` / `deny_unknown_fields` testlerine geçiş alan adı kırılmalarını derleme zamanına çeker. Bu, "maksimum kapsam" için Studio panellerinin (27 panel, `uw_studio/src/data.rs` DTO'ları) tek sözleşme dili kullanmasını sağlar.
- **Derleme süresi:** `serde_core` ayrımı sayesinde derive kullanmayan bağımlılıklar paralel derlenir (`serde_core/src/lib.rs:8-14`); UW zaten 1.0.229'da; 1.0.230'a çıkmak lock dosyasını yeniler, davranış değişikliği beklenmez.

## Maliyet (gün)

- **Tasarım + `FlowSave` round-trip: 1-2 gün** (derive, `schema_version`, JSON/TOML seçimi, birim testi; zaten bağımlılık olduğu için kurulum yok).
- **Sürüm uyumu/geriye dönük testler + `deny_unknown_fields`/`Option` denetimleri: 2-3 gün** (eski şemayı okuma, eksik/bozuk alanı reddetme, sürüm yükseltme testleri).
- **Kaynak kopyalama/uyarlama: 0 gün — gereksiz** (crates.io bağımlılığı doğrudan kullanılır; `uw_sim`'in sıfır-bağımlılık ilkesi ayrıca kararla değiştirilmeli).
- Toplam **P0 için 2-5 gün**; `uw_studio`/`uw_cli` JSON sözleşmelerini tiplendirmek ayrı iş (panel başına 0,5-1 gün, fırsatçı).

## Riskler ve tuzaklar

- **Format seçimi serde'nin işi değil:** serde yalnız soyutlamadır; JSON'da 64-bit sayılar Studio/TS tarafında `number` (2^53) hassasiyetini kaybeder — UW'nin sabit noktalı 1000× değerleri ve büyük kimlikler JS'e okutulacak kayıtlarda dize veya 64-bit güvenli kodlanmalı. `HashMap` sırası garantisizdir; deterministik kayıt için `BTreeMap`/sıralı `Vec` kullanılmalı.
- **`#[serde(default)]` / `#[serde(untagged)]` sessiz hata:** eksik alanı varsayılanla doldurmak bozuk kaydı fark ettirmez (veri kaybı en ağır hata türü); etiketsiz enum'larda hata mesajı "data did not match any variant" kadar belirsizdir. `deny_unknown_fields` + `flatten` birlikte kullanılamaz.
- **RNG ve gizli durum:** serde yalnız alanları yazar; `uw_sim` RNG'si, işleyici kuyruğu, slot/parti gibi dış durumlar kayda kendiliğinden girmez — `load.rs:26-27`'nin açıkça söylediği sınır tasarımda kapatılmalı.
- **Sıfır-bağımlılık ilkesi:** `uw_sim`, `uw_diag`, `uw_syntax`, `uw_emit`, `uw_lower` şu an bağımlılıksız; `uw_sim`'e serde eklemek bu ilkeyi bozar. Alternatif: snapshot serileştirmesini `uw_cli`/`uw_studio` katmanında yapmak (veri modeli `uw_sim`'de kalır).
- **Sürüm/lock:** Klondaki 1.0.230, `Cargo.lock`'taki 1.0.229'dan bir minor yeni; yükseltme CI'da lock + tüm crates'i etkiler. `unstable` özelliği kullanılmamalı; MSRV 1.71 (UW edition 2024 kullanıyor, sorun değil).
- **Upstream testler:** `test_suite` UI testleri nightly + `trybuild` ister, UW CI'ında koşturulmaz; serde'ye katkı/regresyon için kaynak değil, davranış referansı.

## Öneri

**Al — zaten bağımlılık; yeni bir kopya değil, `uw_sim` kayıt biçimini tiplendir ve sürümle.** İlk somut adım: `FlowSave` için `Serialize`/`Deserialize` + `schema_version: u32` taslağını ve "v1 kaydını oku → v2'ye yükselt → round-trip" birim testini yaz; format olarak önce insan-okur JSON (Studio'da gösterilebilir) / TOML, ikili gerekiyorsa Postcard'ı ölç. Kaydetme/silme/taşıma akışı olduğu için (AGENTS kural 1) test edilmeden dosya yazımına geçilmez. Paralel fırsat: `uw_studio`/`uw_cli` JSON DTO'larında `deny_unknown_fields` + `skip_serializing_if` tutarlılığını tek tek ekle.
