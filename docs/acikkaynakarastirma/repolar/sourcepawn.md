# alliedmodders/sourcepawn

> **Özet:** SourceMod'un C++ ile yazılmış küçük, statik tipli gömülü betik dili; ayrı V2 derleyici (lexer → parser → anlam → kod üretimi → assembler), x86/x64 JIT'li VM, bytecode doğrulayıcı ve 1.050 `.sp` testlik deterministik regresyon düzeneği içerir. BSD-3-Clause; doğrudan kod alınabilir ama asıl değer **derleyici/VM katmanları ve test disiplini referansı** (P1).

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/alliedmodders/sourcepawn> |
| Son commit | 2026-12-14, `e76a8a7` (GitHub API `pushed_at=2026-12-14T03:10:52Z`; klon `git log -1`: `2026-12-13 19:10:48 -0800`; `archived=false`, `stars=431`, `default_branch=master`; erişim 2026-12-18) |
| Lisans | BSD-3-Clause — `LICENSE.txt` (3 maddeli BSD metni: AlliedModders LLC 2005-2026 + "Select portions of the compiler" ITB CompuPhase 1997-2005); 222 kaynak dosyada `SPDX-License-Identifier: BSD-3-Clause` (ör. `vm/v2/method-verifier.h:3`). GitHub API `license.spdx_id=NOASSERTION` döndürüyor: otomatik tanıyıcı `LICENSE.txt`'in ek cümleli metnini eşleştiremiyor; metin ve dosya başlıkları BSD-3-Clause olduğunu doğruluyor |
| Klon | `_yerel/acikkaynakarastirma/repolar/sourcepawn/` — SHA `e76a8a7305c294c4bd5d3a82f100e6abad5a78d3` (`git log -1`; `git clone --depth 1`) |
| Dil / boyut | C++/C (C++17); klon 2.720 dosya, 6,9 MB. `compiler/` 73 dosya, `vm/` 135, `tests/` 2.316; testlerde 1.050 `.sp`, 417 `.out`, 343 `.smx`, 43 `.err`, 355 `.txt`, 15 `manifest.ini`. Alt modüller klonda boş (`third_party/amtl`, `gtest`, `mimalloc`, `capstone`); `third_party/zlib` 27 dosya gömülü |
| Öncelik | **P1** — derleyici/VM mimarisi, ayrık safhalar, verifier ve deterministik regresyon düzeni referansı; C++ ağırlıklı olduğundan UW'ye kopyalanacak değil okunacak değer |

## Ne yapar (kanıtlı)

- **V2 derleyici** (`README.md` "Overview"; `compiler/`): safhalar dosya adlarına açıkça ayrılmış — `lexer.cpp`/`lexer.h`, `parser.cpp`/`parser.h` (`class Parser` `parser.h:17`), `semantics.cpp` + `semantics.h` (`class Semantics final` `semantics.h:124`), `coercion-rules.cpp`, `constant-fold.cpp`, `code-generator.cpp`/`.h` (`class CodeGenerator final` `code-generator.h:39`), `assembler.cpp`/`.h` (`class Assembler` `assembler.h:27`), `name-resolution.cpp`, `scopes.cpp`, `rtti-builder.cpp`, `source-manager.cpp`, `errors.cpp`, `ast-printer.cpp`, `data-queue.cpp`. `compiler/main.cpp` komut satırı ve istatistik seçeneklerini taşır (`--show-stats`, `-v` seviyeleri; `main.cpp:88,240-270`).
- **Eski V1 derleyici de ağaçta** (`legacy-compiler/`, 75 dosya) ve test planı `oldspcomp` ikilisi varsa 1.12/1.13 altın listesiyle (`tests/oldspcomp-golden.txt`) eski derleyiciyi de karşılaştırır (`tests/runtests.py:130-140`).
- **VM iki taraf:** v2 `vm/v2/` altında `interpreter.cpp`/`.h` (`class Interpreter final` `interpreter.h:53`), `runtime.cpp`, `method-verifier.cpp`/`.h` (SPDX başlığı `method-verifier.h:3`), `control-flow.cpp`, `graph-builder.cpp`, `scripted-invoker.cpp`, `lowering/` (`lowering.cpp`, `llcode.h`) ve `x86/` + `x64/` JIT (`jit_x86.cpp`, `jit_x64.cpp`, `code-stubs-*`). `vm/` kökünde `smx-image.cpp`, `debugging.cpp`, `linking.cpp`, `heap.cpp`, `watchdog_timer.cpp`, `platform-windows.cpp`.
- **SMX biçimi ve araçlar:** `libsmx/` (`smx-builder.cpp`, `data-pool.cpp`, `smx-encoding.h`), `include/` (`smx-v1-opcodes.h`, `smx-v2-opcodes.h`, `smx-typeinfo.h`, `sp_vm_api.h`), `tools/` (`smxdump`, `smxdasm`, `smxviewer`, `smxtools`, `verifier/` = `verifier.cpp` + `verify.py`, `corpus/run.py` eski/yeni derleyici davranış farkı bulucu).
- **Dil evrimi belgeli:** `docs/SourcePawn2.md` 2.0 değişikliklerini başlıklarla ayırır — Arrays (`:19`), Classes (`:117`), Closures (`:188`), Type Inference (`:241`), New Types (`:259`), Garbage Collection (`:290`), New SMX (`:321`), New Interpreter (`:365`). `product.version` = `2.0`; README 1.12/1.13 uyumluluğundan söz eder.
- **Test düzeneği** (`tests/runtests.py`): `--coverage`, `--no-jit`, `--fail-fast`, `--no-binary`, `--compile-only`, `--runtime-only`, `--filter`, `--arch`, `--spcomp-arg` seçenekleri (`:24-44`); her testi hem varsayılan (JIT açık, `--leak-check`) hem `--disable-jit` yorumlayıcıyla koşar (`:111-126`); `.sp`, `.smx` ve `fail*` önekli testleri, `.out`/`.err` beklenen çıktı dosyalarıyla eşler (`:223,270-292`). Test klasörleri: `basic=95`, `compile-only=493`, `regressions=81`, `sourcemod=75`, `arrays=39`, `double=34`, `enum-structs=33`, `int64=24`, `closures=25`, `exceptions=22`, `int8=19`, `int16=16`, `intptr=17`, `classes=19`, `let=12`, `compound-literals=6`, `api=3`, `warnings=1`, `spcomp-crashes=32`, `benchmarks=4`, `binary` (0 `.sp`, yalnız önceden derlenmiş `.smx`/beklenen çıktılar). `tests/spcomp-crashes/manifest.ini` `type: no-crash`; `tests/binary` içinde bilerek bozuk `.smx` + `.err` çiftleri var.
- **Harici korpus:** README `dvander/sourcepawn-corpus` deposunu GPL betiklerden oluşan büyük korpus olarak anar ve `tools/corpus/run.py` ile parall koşturmayı tarif eder; bu korpus klonda yoktur ve lisansı ayrıdır.

## Lisans ve kod alınabilir mi

- **Alınabilir (BSD-3-Clause), atıfla.** `LICENSE.txt` 3 maddeli BSD metni + feragatname; "Select portions of the compiler" ITB CompuPhase telifini de korur. Kaynak başlıklarının 222'sinde `SPDX-License-Identifier: BSD-3-Clause` var (ör. `vm/v2/method-verifier.h:3`). Kod alınırsa AlliedModders LLC + ITB CompuPhase telif/lisans metni ve değiştirildi bildirimi korunmalı.
- **Kapsam dışı bırakılacaklar:** (1) `tests/sourcemod/` altındaki SourceMod kökenli eklentiler/include'lar (75 `.sp` + ~70 `.inc`) SourceMod projesinden gelir; bu deponun `LICENSE.txt`'i bu üçüncü taraf ağacı otomatik lisanslamaz, UW'ye kopyalanmaz. (2) README'nin andığı `sourcepawn-corpus` GPL betikleri klonda değil, kopyalanmaz. (3) `third_party/` alt modülleri (`gtest`, `capstone`, `mimalloc`, `amtl`) kendi lisanslarına tabidir; klonda boş. (4) `third_party/zlib` gömülü kopyası kendi zlib lisansındadır.
- GitHub API'nin `NOASSERTION` sonucu lisanssızlık değildir; `LICENSE.txt` metni ve dosya başlıkları açık BSD-3-Clause'tır. Yine de yeni bir dosyaya kod taşınırken lisans/atıf başlığı eklenmeli ve copyleft etkisi olmadığından emin olunmalıdır.

## UW'ye somut kazanç

- **`uw_syntax` / `uw_check` / `uw_lower` / `uw_emit` safha sınırı için referans:** SourcePawn'ın `parser → semantics → coercion-rules → constant-fold → code-generator → assembler` ayrımı ve tek yönlü veri akışı, UW'nin derleyici katmanlarının sorumluluk listesini karşılaştırmak için olgun bir C++ emsali; özellikle `coercion-rules`, `constant-fold` ve `name-resolution` gibi ayrı dosyalar, UW'de hangi kuralın hangi safhada test edileceğini netleştirir.
- **`uw_sim` + bytecode/verifier için fikir:** `vm/v2/method-verifier.*` + `control-flow.*` + `graph-builder.*` (çalıştırmadan önce metot doğrulama, CFG çıkarma), iki arka uç (interpreter + x86/x64 JIT) ve `--disable-jit` ile aynı testin iki motorda koşulması. UW'nin `uw_sim`'i için "verifier katmanı + yorumlayıcı/derlenmiş iki yol aynı golden ile" düzeni; `tests/binary`'deki bilerek bozuk `.smx` + `.err` çiftleri doğrudan örnek alma deseni.
- **Test altın düzeni:** 1.050 `.sp` için `.out`/`.err`/`.txt` yan dosyaları, `manifest.ini` ile klasör tipi (`no-crash`, benchmark), `compile-only` 493 testin ayrı sayılması, `--filter` ve `--leak-check`; UW'nin golden/regresyon ve derleyici çökme korpusu (panik/no-crash) için düzenlenebilir bir kalıp.
- **Dil tanıtımı ve sürüm uyumu:** `docs/SourcePawn2.md` gibi "dil değişikliklerini başlık başlık, VM karşılığıyla" belgeleyen dosya, UW'nin sürüm notu/dil referansı biçimine örnek; `oldspcomp` altın listesi ise eski derleyiciyle uyumluluk testleri fikri verir.
- **Doğrudan kullanım alanı sınırlı:** UW Rust'tur; C++ derleyici/VM kodu doğrudan bağlanamaz. Kod ancak küçük algoritma/veri yapısı taşımaları (ör. opcode/type-info yardımcıları, test betiği kalıbı) için atıfla alınabilir; büyük ölçüde **okuma ve tasarım referansı**dır.

## Maliyet (gün)

- **Referans inceleme: 0,5-1 gün** — `compiler/` safha dosyaları, `vm/v2/` verifier + interpreter + JIT ve `tests/runtests.py` düzenini okuyup UW `uw_check`/`uw_sim`/golden düzenine madde madde aktarmak.
- **Seçici uyarlama (isteğe bağlı): 2-4 gün** — yalnız test koşucusu kalıbı (manifest + `.err`/`.out` eşleme, `compile-only` ayrımı, no-crash klasörü, iki arka uçla aynı golden) ve verifier test çiftleri fikrini Rust test altyapısına taşımak; derleyici/VM kodu kopyalanmaz.
- **Kod taşıma (önerilmez): 10+ gün** — C++ derleyici/VM parçalarını Rust'a çevirmek UW'nin kendi mimarisini ikizler, lisans başlığı yükü ve test baskısı getirir.

## Riskler ve tuzaklar

- **Lisans kapsamı karışık:** Kök `LICENSE.txt` BSD-3-Clause olsa da `tests/sourcemod/` SourceMod kökenli, `sourcepawn-corpus` GPL, alt modüller ayrı lisanslı; "repo BSD" diye bütün ağaç kopyalanamaz. GitHub API `NOASSERTION` ile uyumsuzluk raporlarda karışıklık yaratabilir; `LICENSE.txt` + SPDX başlıkları esas alınmalı.
- **Dil/amaç farkı:** SourcePawn küçük, statik tipli, C benzeri gömülü bir dildir; UW'nin bildirimsel/tabloya dayalı dili ve Native üstüne mod modeliyle semantiği örtüşmez. "UW'ye SourcePawn verifier'ı eklenir" beklentisi yanlış olur; değer yöntemdedir.
- **C++/AMBuild bağımlılığı:** Derleyip test etmek Python 3 + AMBuild + clang/VS + alt modüller ister; UW'de bu ağır C++ aracını çalıştırmak PC'yi zorlar ve CI maliyeti getirir. Klon `--depth 1` olduğu için alt modüller boştur; derleme denenmedi ("çalıştı" iddiası yok).
- **Kodun kopyalanması cazibesi:** `coercion-rules`, `constant-fold` gibi dosyalar küçük ve okunaklı olsa da C++ kodu Rust'a satır satır çevirmek telif/lisans bildirimi ve bakım yükü doğurur; tercih edilen yöntem kendi kodunu yazıp kural listesini özümsemektir.
- **Bakım/sürüm:** Proje aktif (son commit 2026-12-14), ancak sürüm 2.0 ve dil hâlâ SourceMod ihtiyaçlarına göre evriliyor; referans alınan davranış ileride değişebilir.

## Öneri

**Yalnız referans (P1); seçici uyarlama yalnız test/verifier düzeni için.** İlk somut adım: `compiler/` (lexer→parser→semantics→coercion-rules→constant-fold→code-generator→assembler) ve `vm/v2/` (method-verifier + control-flow + interpreter/JIT) sorumluluklarını `tests/runtests.py` koşu modlarıyla (`--no-jit`, `--fail-fast`, `--no-binary`, `manifest.ini` `no-crash`) birlikte 1 sayfalık bir eşleme notuna çıkar; UW `uw_check`/`uw_sim` golden düzenine farkları (eksik verifier katmanı, `compile-only` ayrımı, bilerek bozuk girdi + beklenen hata çiftleri) işaretle. Kod kopyalama yalnız küçük ve lisansı açık bir parça için ayrı iş maddesiyle düşünülür; `tests/sourcemod` ve GPL korpus asla kopyalanmaz.
