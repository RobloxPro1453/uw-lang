# wasmtime (bytecodealliance/wasmtime)

> **Özet:** Bytecode Alliance'ın üretim kalitesinde, Cranelift JIT ve Pulley yorumlayıcısıyla desteklenen standalone WebAssembly runtime'ı; yakıt (fuel) ile deterministik talimat bütçesi, epoch/MMU kesinti kesmesi, `ResourceLimiter` ile bellek/tablo/örnek limitleri ve çağrı kancaları gibi olgun mekanizmalara sahip (Apache-2.0 WITH LLVM-exception). UW için **ana sim VM'si değil**; `uw_sim` zaten deterministik yorumlayıcı ve `step_limit` (varsayılan 200.000) sunuyor (`crates/uw_sim/src/lib.rs:718-818`, `ops.rs:633-634`). Değeri; bütçe/kesinti/limit/kanca tasarımı ve test desenleridir. P2 — referans; runtime bağımlılığı ağır ve v1 yolunda değil.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/bytecodealliance/wasmtime> |
| Son commit | 2026-12-18, `b25ce2f` (`git log -1`: `2026-12-18 18:36:55 +0000`; GitHub API `pushed_at=2026-12-18T19:06:42Z`, `stars=19.012`, `forks=2.005`, `open_issues=853`, `archived=false`; erişim 2026-12-18) |
| Lisans | **Apache-2.0 WITH LLVM-exception** — GitHub API `license.spdx_id=Apache-2.0` (tek alan); kök `Cargo.toml:6` ve `crates/wasmtime/Cargo.toml:7` `Apache-2.0 WITH LLVM-exception`; `LICENSE` Apache 2.0 + `--- LLVM Exceptions to the Apache 2.0 License ----` (`LICENSE:205+`) |
| Klon | `_yerel/acikkaynakarastirma/repolar/wasmtime/` — SHA `b25ce2f3ccc08e9ac16ced4c70dd222f3cea07a7` (`git log -1`; boyut için `git clone --depth 1 --filter=blob:none --no-checkout` + sparse-checkout: `crates/wasmtime crates/environ crates/runtime crates/jit crates/cranelift cranelift/codegen cranelift/frontend docs examples tests fuzz ci`) |
| Dil / boyut | Rust; sürüm `53.0.0-dev`, edition 2024, `rust-version = "1.98.0"` (`Cargo.toml:228-233`); API `size=179.744 KB`. Tam ağaçta 7.796 dosya, 2.134 `.rs`, 49 crate `Cargo.toml`'u; incelenen sparse alt kümede 745 `.rs` ≈ 402.807 satır, 102 `.md` (bunlardan 78'i `docs/*.md`) |
| Öncelik | **P2** — üretim runtime'ı olarak ağır (Cranelift + çok sayıda crate, aylık sürüm, JIT/unsafe yüzeyi); UW'nin ihtiyacı olan bütçe/limit fikirleri zaten `uw_sim`'de kısmen var, Wasm eklenti sandbox'ı yol haritasında değil |

## Ne yapar (kanıtlı)

- **Standalone Wasm runtime + CLI:** README kendini WebAssembly için bağımsız runtime olarak tanıtır; kurulum ve örnek CLI kullanımı (`README.md:1-70`). Workspace 53.0.0-dev, edition 2024, MSRV 1.98.0 (`Cargo.toml:228-233`); `tests/all/` içinde 1.058 `#[test]` özniteliği (incelenen alt kümede), `fuzz/fuzz_targets/` altında 14 hedef (`compile`, `instantiate`, `differential`, `cranelift-fuzzgen`, `gc_ops`, `oom` vb.).
- **Yakıt (fuel) ile deterministik bütçe:** `Config::consume_fuel` (`crates/wasmtime/src/config.rs:669`), işlem maliyeti `Config::operator_cost` (`:685`); `Store::get_fuel`/`set_fuel`/`fuel_async_yield_interval` (`crates/wasmtime/src/runtime/store.rs:1091-1155`). Belge yakıtın **tamamen deterministik** olduğunu, aynı programın aynı yakıtla aynı yerde kesileceğini, buna karşılık epoch'lardan daha yüksek çalışma zamanı maliyeti getirdiğini söyler (`docs/examples-interrupting-wasm.md:24-36`); copy-on-write bellek başlatma açıkken modül örneklemenin platforma göre farklı yakıt yakabileceği uyarısı da vardır (`:36-40`).
- **Yakıt testleri:** `tests/all/fuel.rs` el ile yakıt, sınır durumları, özel işlem maliyeti, değişken başına maliyet, ulaşılamayan kontrol işlemi maliyeti, `const` ifade, modül başlangıç çağrısı ve else/end dallarında maliyet gibi 9 ayrı test fonksiyonu içerir (`tests/all/fuel.rs:5-397`).
- **Epoch / MMU kesintisi:** `Config::epoch_interruption` (`config.rs:814`), `Store::set_epoch_deadline` (`store.rs:1193`), `epoch_deadline_trap` (`:1224`), `epoch_deadline_callback` (`:1256`), async yield varyantları; MMU tabanlı düşük maliyetli kesinti alternatifi de belgelenir (`config.rs:823-855`). `tests/all/epoch_interruption.rs` 15 fonksiyonla fonksiyon girişinde/loop başlığında yield, sonsuz döngü kesme, callback'in devam/yield/trap etmesi, future düşürme, taşma ve sentinel durumlarını sınar (`tests/all/epoch_interruption.rs:83-541`).
- **Kaynak limitleri:** `ResourceLimiter` trait'i (`crates/wasmtime/src/runtime/limits.rs:32`), `StoreLimitsBuilder` ile `memory_size`, `table_elements`, `instances`, `tables`, `memories`, `trap_on_grow_failure` (`limits.rs:232-313`); `Store::limiter` (`store.rs:1029`), `Config::max_wasm_stack` (`config.rs:968`), `memory_reservation` (`:2080`), async stack ayarları (`:989`, `:4461`). Testler: `tests/all/limits.rs` (bellek/tablo/örnek limitleri, özel limiter, async limiter, limiter içinde panik), `tests/all/pooling_allocator.rs`.
- **Çağrı kancası ve gözlemlenebilirlik:** `Store::call_hook` (`store.rs:1065`, `:1519`); `tests/all/call_hook.rs` sarmalanmış/bağlanmış fonksiyon, örnekleme, özyineleme, trap ve async kanca senaryolarını sınar. `Config::wasm_backtrace`, `wasm_backtrace_details`, `wasm_backtrace_max_frames` (`config.rs:520-602`), profiling (`:1649`), `docs/wmemcheck.md` gibi teşhis araçları.
- **Belirlenimcilik rehberi:** `docs/examples-deterministic-wasm-execution.md` tüm importların deterministik olmasını, IEEE-754 NaN kanonikleştirmeyi, relaxed SIMD'in deterministik kipini, bellek/tablo büyümesinin limiter ile deterministik kılınmasını anlatır (`:7-55`).
- **Kapsam sınırı:** Klon sparse'tir; yalnız yukarıdaki dizinler çekildi, tam repo (49 crate) ve tüm testler (WASI, bileşen modeli, Winch, Cranelift'in kalanı vb.) bu istatistiklerin dışındadır. Klonda derleme/test çalıştırılmadı (kural: cargo yok).

## Lisans ve kod alınabilir mi

- **Alınabilir (Apache-2.0 WITH LLVM-exception; izin verici).** README'nin lisans kuralına göre Apache-2.0 "kod alınabilir; atıfla". `LICENSE` Apache 2.0 tam metnini ve LLVM exception'ını (`LICENSE:205+`) içerir; kaynak dosyalarında telif/lisans bildirimi korunmalı, değiştirilen dosyalarda değişiklik belirtilmeli, NOTICE varsa taşınmalıdır. LLVM exception'ı, kodun derlenmesiyle oluşan nesne kodunu Apache 2.0'ın ek yükümlülüklerinden muaf tutar (LLVM ekosistemi standardı).
- Crate bağımlılığı olarak eklenirse transitif crate'lerin (cranelift, wasmparser, wasmtime-* vb.) lisans bildirimleri dağıtıma girer; bu incelemede transitif lisans denetimi yapılmadı. Kod alıntılanırsa `LICENSE` + LLVM exception metni ve telif satırı korunur.

## UW'ye somut kazanç

- **Mevcut UW durumu:** `uw_sim`, Module System işlem listelerini oyunsuz yürüten bağımlılıksız, tohumlanabilir belirlenimci bir VM'dir (`crates/uw_sim/README.md:1-12`); `step_limit` varsayılanı `200_000`'dir (`crates/uw_sim/src/lib.rs:718-818`) ve adım aşımı `SimError::StepLimitExceeded` ile durur (`crates/uw_sim/src/ops.rs:633-634`). Yani "sonsuz döngüyü bütçeyle kesme"nin ilkel hâli vardır; eksik olan **bütçe ile duvar saati zaman aşımının ayrılması, kaynak türü başına limit politikası, kanca/trace olayları ve bunların test matrisi**dir.
- **Aktarılabilir fikirler (kod değil tasarım):**
  1. `step_limit`'i "deterministik yakıt" gibi belgelemek ve ayrı bir "gerçek zaman aşımı/watchdog" mekanizmasından ayırmak (Wasmtime fuel vs epoch ayrımı: `docs/examples-interrupting-wasm.md`).
  2. `StoreLimitsBuilder` benzeri tür bazlı limit seti: örnek/ajan/parti/sahne nesnesi sayısı, metin sayısı, dizi uzunluğu, çağrı derinliği (`call_depth_limit` `uw_sim/src/lib.rs:719`'da zaten alan) ve büyüme denemesi başarısız olunca trap seçeneği (`limits.rs:232-313`).
  3. `call_hook` benzeri, her betik/fonksiyon çağrısına/çıkışına isteğe bağlı hafif gözlem kancası → Studio `Simülasyon` panelinde adım sayacı + son çağrı yığını + yakıt raporu; `uw log --tick` (M-K5) maliyet ölçümüne hizmet eder (`docs/ROADMAP.md:1061`).
  4. `tests/all/fuel.rs` ve `limits.rs` test matrisi: sınır değerleri, özel maliyet, ulaşılamayan dal, limiter içinde panik, async yield → `uw_sim` için örnek test listesi.
- **Nereye değil:** Wasmtime'ı `uw_sim`'in yerine koymak veya Warband modlarını Wasm'a derlemek gündemde değil; notlar da bunların "mevcut Warband Module System işlemlerini yorumlamak için hazır adapter" olmadığını açıkça söyler (`docs/acikkaynakarastirma/notlar/12-vm.md:61`). Gerçek bir Wasm eklenti kum havuzu ancak ayrı bir ürün hedefi olursa gündeme gelir.

## Maliyet (gün)

- **Referans okuma + tasarım notu: 1–2 gün** — fuel/epoch, limiter, call hook, deterministik rehber ve testlerin UW karşılıklarıyla eşlenmesi.
- **`uw_sim`'e ayrık duvar-saati watchdog + tür bazlı limit raporu + kanca/trace ve test matrisi: 3–5 gün** — bütçe ilkelinin bir kısmı (`step_limit`, `call_depth_limit`) zaten var; iş, API ayrımı, hata mesajları, `Simülasyon` paneli gösterimi ve testlerdir. Gerekçe: "fuel" mekanizmasını sıfırdan yazmak değil, mevcut sayacı ayırmak ve limiter/hook katmanını tasarlamaktır.
- **Wasmtime'ı bağımlılık olarak ekleyip Wasm eklenti sandbox'ı: 20–40+ gün** — Cranelift + wasmtime crate ağacı, derleme süresi/binary boyutu, aylık sürüm takibi, güvenlik güncellemeleri, host ABI ve WASI kısıtları; v0.4.0/v1 için önerilmez.

## Riskler ve tuzaklar

- **Ağır bağımlılık ve bakım:** Tam repo 49 crate, 2.134 `.rs`, aylık sürüm (53.0.0-dev; `RELEASES.md` 52.0.x ve öncesi dallarda), MSRV 1.98.0 / edition 2024. Crate olarak eklemek derleme süresi, binary boyutu ve sürekli sürüm/uyum bakımı getirir; UW'nin "tek `uw.exe`, hafif dağıtım" hedefiyle çelişir.
- **Güvenlik yüzeyi:** JIT, `unsafe`, büyük unsafe/FFI alanı ve sürekli fuzzing (14 hedef) gerektiren bir çalışma zamanı; kendiniz güncellemezseniz CVE birikir, güncellerseniz API kırılmaları olur. PolyForm-Noncommercial lisanslı UW ile izin verici lisans uyumludur ama bildirim yükümlülükleri dağıtıma girer.
- **Determinizm yanılgısı:** Yakıt deterministik olsa bile modül örneklemenin kendisi COW bellek başlatma açıkken platforma göre farklı yakıt yakabilir (`docs/examples-interrupting-wasm.md:36-40`); epoch ve MMU kesintileri ise doğası gereği deterministik değildir (`config.rs:837-855`). UW'de "adım bütçesi" ile "duvar saati zaman aşımı" ayrılmazsa replay/golden testleri kırılır.
- **İnceleme sınırı:** Sparse klonda tam repo ve tüm testler yok; derleme/test yapılmadı. Sayılar (7.796 dosya, 49 crate, 1.058 `#[test]`) `git ls-tree` ve seçili dizin taramasından alınmıştır; tam test sayısı daha yüksektir.
- **Yanlış hedef:** UW'nin simülatörü Warband işlemlerini *bağımlılıksız* ve hızlı yürütmek için tasarlandı; Wasmtime eklemek simülatörü değil ayrı bir çalışma zamanını çözer. Bu rapor "Wasmtime'ı dahil et" önermez.

## Öneri

**P2 — yalnız referans (şimdilik geç; bağımlılık eklenmez).** İlk somut adım: `uw_sim` için 1 günlük bir tasarım notu + test listesi çıkarıp `step_limit`'i deterministik "yakıt" olarak belgelemek, yanına ayrı bir duvar-saati watchdog ve tür bazlı limit kümesi (`max_agents`, `max_texts`, `max_instances`, `call_depth_limit` mevcut, büyüme başarısızlığında trap/uyarı) ile isteğe bağlı çağrı kancası eklemek; örnek testler `tests/all/fuel.rs` + `limits.rs` + `call_hook.rs` matrisinden uyarlanır. Wasmtime crate'i ancak Wasm eklenti kum havuzu ayrı bir ürün hedefi olursa ayrı bir feature arkasında değerlendirilir.
