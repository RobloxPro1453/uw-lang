# gzdoom

> **Özet:** DOOM motorunun C++ kaynak portu olan GZDoom, kendi ZScript dili için Lemon grameri, AST, anlam denetleyici, VM bytecode üreticisi, VM ve DAP hata ayıklayıcısını aynı repoda taşır; kök lisans GPL-3.0 olduğundan kodu alınamaz, yalnız dil/motor sınırı, tanılama ve VM tasarımı için **P2 referans**tır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/ZDoom/gzdoom> |
| Son commit | 2026-08-10, `c26ce2e6` (`git log -1`: `2026-08-10 13:23:39 -0400`; `git ls-remote origin HEAD` aynı SHA; repo HTML sayfası HTTP 200, arşivli değil, erişim 2026-12-18). GitHub API `api.github.com/repos/ZDoom/gzdoom` bu oturumda anonim kota nedeniyle HTTP 403 (rate limit) verdi. |
| Lisans | **GPL-3.0** — kök `LICENSE` GNU GPL v3 metni; `README.md:15` "Source code licensed under the GPL v3"; `docs/licenses/README.TXT` üçüncü taraf istisnalarını (LGPL/BSD-benzeri) listeler; `wadsrc/static/zscript/zscript_license.txt` ZScript `engine/` dışı GPLv3, `engine/` içi BSD-3 der. GitHub HTML lisans sayfası HTTP 200; API `license.spdx_id` kota nedeniyle doğrudan okunamadı. |
| Klon | `_yerel/acikkaynakarastirma/repolar/gzdoom/` — SHA `c26ce2e6ca2a0c770f140cb25dde0d30073ca8f7` (`git log -1`). Yöntem: `git clone --depth 1 --filter=blob:none --no-checkout` + sparse checkout (`README.md`, `LICENSE`, `docs/`, `wadsrc/static/zscript/`, `src/common/scripting/`, `src/scripting/`); tam ağaç indirilmedi. |
| Dil / boyut | C++ (ZScript derleyicisi, VM, DAP) + ZScript kütüphanesi. İncelenen alan: `src/common/scripting/` 94 dosya (~51 bin satır; frontend 7 dosya/`zcc_compile.cpp` 115 KB, backend 4 dosya ~15,3 bin satır, core 13 dosya ~7,7 bin, vm 6 dosya ~5 bin, dap 52 dosya ~7,3 bin, jit 10 dosya ~5,1 bin, interface 2 dosya ~2,2 bin satır); `wadsrc/static/zscript/` 294 dosya (~80 bin `.zs` satırı). |
| Öncelik | **P2** — GPL-3.0 nedeniyle kod kopyalama yok; ZScript'e özgü büyük C++ motor kodu v0.4.0 kapısını doğrudan açmaz. Yine de "motor API'si ↔ betik dili" ayrımı, çok hatalı parse politikası ve DAP tabanlı oyun içi hata ayıklama için okunur referans değeri var. |

## Ne yapar (kanıtlı)

- **Ürün ve lisans:** `README.md:1-15` GZDoom'u "modder-friendly OpenGL and Vulkan source port based on the DOOM engine" diye tanımlar, güçlü betikleme yeteneklerini ve GPL v3 lisansını belirtir. `docs/licenses/README.TXT` bazı bileşenlerin ayrı lisanslı olduğunu (ör. `game_music_emu` LGPL, özgün kod için BSD-benzeri metin) ve `gzdoom.pk3` içindeki betik kodunun aksi belirtilmedikçe GPLv3 olduğunu söyler.
- **ZScript ön yüzü:** `src/common/scripting/frontend/zcc-parse.lemon` (`:1-3` "ZScript parser grammar", 2,431 satır) Lemon grameridir; AST düğümleri `ast.cpp` içinde `ZCC_Class` (`:309`), `ZCC_Struct` (`:322`), `ZCC_Enum` (`:363`), `ZCC_States` (`:380`), `ZCC_StateLabel`/`ZCC_StateGoto` (`:396`, `:428`) gibi sınıf, struct, enum ve durum makinesi yüzeyleri içerir. `zcc_parser.cpp` 1,534 satır: sürüm yönergelerini denetler (`:455-473`), parse hatası sayacı sıfırdan büyükse derleyiciyi hiç başlatmadan `I_Error` ile durur (`:513-516`: "it'd only flood the output with endless errors").
- **Anlam denetimi:** `zcc_compile.cpp` 114,789 bayt (~3,7 bin satır) sınıf/struct/özellik/eylem kurallarını işler; örneğin final/sealed sınıfın genişletilmesini hata olarak reddeder (`:875-879`), izin verilen sınıf/metot bayraklarını listeler (`:1795`: native, static, private, virtual, override, extend, action, deprecated…). Doom'a özgü kısım ayrı `src/scripting/zscript/zcc_compile_doom.cpp` (~1,2 bin satır) içindedir.
- **Bytecode üretimi ve VM:** `src/common/scripting/backend/codegen.cpp` ve `vmbuilder.cpp` ifadeleri VM opcode'larına çevirir (`codegen.cpp:369` `EmitStatement` kaynak konumunu kaydeder; `:396` `OP_LK` gibi opcode üretimi). `src/common/scripting/vm/vmexec.cpp:123-150` iki yürütme kipi tanımlar: denetimli `VMExec_Checked` ve denetimsiz `VMExec_Unchecked`, çalışma zamanında seçilir (`:175-178`). `vmops.h`, `vmframe.cpp`, `vmintern.h` VM çekirdeğini tamamlar; `jit/` altında 10 dosyalık ayrı bir JIT alanı vardır (bu incelemede ayrıntılı okunmadı).
- **Oyun içi hata ayıklayıcı:** `src/common/scripting/dap/` 52 dosya (~7,3 bin satır): `DebugServer.cpp`, `BreakpointManager.cpp`, `DebugExecutionManager.cpp`, `GameEventEmit.h` ve `Nodes/` altında kapsam/register/struct durum düğümleri. IDE'ye DAP üzerinden kesme noktası, adım ve değişken inceleme sunan motor-entegre bir debugger mimarisidir.
- **ZScript standart kütüphanesi ve lisans başlığı:** `wadsrc/static/zscript/` altında `actors/`, `engine/`, `scriptutil/`, `ui/` klasörleri ve `doombase.zs`, `events.zs`, `constants.zs` gibi dosyalarla 294 dosya (~80 bin satır). `zscript_license.txt` `engine/` dışının GPLv3, `engine/` içinin BSD-3 olduğunu belirtir. Ayrıca `src/common/scripting/interface/` yerlileştirme (`vmnatives.cpp`, `stringformat.cpp`) içerir.
- **Test/build kanıtı:** Seyrek klonun tam ağaç listesinde (`git ls-tree -r`) ZScript derleyicisi/VM'i için ayrı bir birim test klasörü görülmedi; bulunan `*test*` dosyaları çoğunlukla `libraries/` altındaki üçüncü taraf testleri ve `tools/re2c` testleriydi. Derleme/çalıştırma yapılmadı (ağır C++ projesi, bu görevde yasak); yukarıdaki bulgular kaynak okumasıdır.

## Lisans ve kod alınabilir mi

- **Kök lisans GPL-3.0'dır; copyleft kuralı gereği bu repodan kod kopyalanamaz, uyarlanamaz ve UW'ye bağımlılık olarak alınamaz.** Yalnız fikir, davranış, iş akışı, yerleşim ve format gözlemi aktarılabilir; kaynak bağlantısı verilmelidir. Bu raporda hiçbir kod taşınmadı.
- **Karışık dosya lisansları dikkat ister:** `docs/licenses/README.TXT` üçüncü taraf bileşenleri (BZip2, LGPL'li `game_music_emu`, BSD-benzeri özgün kod vb.) listeler; `wadsrc/static/zscript/zscript_license.txt` ise `engine/` altındaki ZScript dosyalarının BSD-3 olduğunu söyler. Kök lisans GPL-3.0 olduğundan bu incelemede tüm repo "kod alınamaz" kabul edildi; tek tek BSD başlıklı dosyalardan parça almak bile ayrı hukuki değerlendirme ve net atıf gerektirir. Güvenli yol: yalnız referans.
- Repodaki `wadsrc/static/zscript` dosyaları oyun içeriği/standart kütüphanedir; Warband kitiyle ilgisi yoktur ve kopyalanmamalıdır.

## UW'ye somut kazanç

1. **"Motor API'si ↔ betik dili" sınırı ve `native` yüzeyi:** ZScript'te motor fonksiyonları/sınıfları `native` bayrağı ve sürüm yönergeleriyle betiğe açılır (`zcc_compile.cpp:1795`, `zcc_parser.cpp:455-473`). UW'de kit işlemleri/tetiklerinin derleyiciye nasıl tanıtıldığı ve sürüm/cap bağlamının (`uw words`/`uw explain`, kit sürümüne göre sembol kümesi) nasıl belgelendirileceği için kavramsal karşılaştırma; özellikle "derleyici motor ayrıntısını bilmez, kit sözleşmesini kullanır" ilkesinin olgun bir örneği. Kod değil, tasarım notu olarak 1–2 paragraf.
2. **Parse hatasında "sel" kontrolü politikası:** `zcc_parser.cpp:513-516` ilk parse aşamasında hata sayacı varsa derlemeyi tamamen durdurup anlam denetiminin hata yağdırmasını engelliyor. UW'nin `uw_diag`/parse toparlanmasında "kritik parse hatası varken ikincil anlam hatalarını bastırma" eşiği için somut karşılaştırma noktası; Chumsky raporundaki çoklu-hata toparlanmasıyla birlikte okunmalı.
3. **Sınıf/struct/enum/durum makinesi anlam denetimi kontrol listesi:** `ast.cpp:309-438` ve `zcc_compile.cpp:875-879,1795` final/sealed genişletme yasağı, override/virtual/action/deprecated bayrakları, durum makinesi düğümleri gibi kuralları gösterir. UW'nin sınıf/struct ve benzeri dil yüzeyleri için tanılama kodu + olumsuz test senaryosu listesi çıkarırken "hangi hatalar erken, hangileri derleme ortasında verilmeli" sorusuna örnek olur.
4. **Bytecode VM'de denetimli/denetimsiz yürütme ve kaynak konumu:** `vmexec.cpp:123-150` iki ayrı yürütücüyü aynı `vmexec.h` şablonuyla üretip çalışma zamanında seçiyor; `codegen.cpp:369` her ifade için kaynak konumu kaydediyor. UW'nin `uw_sim`/runtime hata ayıklama ve performans modları için "güvenli yavaş / hızlı denetimsiz" ayrımı ile bytecode→kaynak satırı eşlemesi fikrine referans.
5. **Oyun içi DAP hata ayıklayıcı yerleşimi:** `src/common/scripting/dap/` altındaki sunucu, kesme noktası yöneticisi, yürütme yöneticisi ve durum düğümleri; UW/Studio'nun gelecekteki oyun içi betik debugger'ı için dosya/rol yerleşimi ve protokol ayrımı örneği (PapyrusDotNet ve diğer Papyrus raporlarındaki debugger notlarıyla birlikte değerlendirilmeli).
6. **Dil kütüphanesi ölçeği:** ~80 bin satırlık `wadsrc/static/zscript` evreni, bir oyun dilinin standart kütüphanesinin ne kadar büyük olduğunu gösterir; UW için test korpusu değildir, kopyalanmaz. Yalnız kapsam karşılaştırması.

## Maliyet (gün)

- **Kod entegrasyonu: 0 gün** (lisans nedeniyle mümkün değil).
- **İsteğe bağlı tasarım notu: 0,5–1 gün** — yukarıdaki 5 maddeyi UW `uw_diag`/`uw_sim`/Studio debugger tasarım notuna kaynak bağlantılarıyla özetlemek. Ek bir prototip veya bağımlılık denenmez; tam klon/derleme maliyetine girilmez.

## Riskler ve tuzaklar

- **Lisans riski en yüksek risk:** Kök GPL-3.0 + karışık üçüncü taraf lisansları; çevrimiçi örneklerde BSD başlıklı ZScript parçaları kopyalanırsa bile atıf/lisans yükümlülüğü ve repo bütünlüğü karışabilir. UW tarafında GPL koduyla türev riski doğmaması için "yalnız fikir, sıfır kod" çizgisi korunmalı.
- **Yanlış güven:** Bu inceleme tam klon değil, seyrek klon (blob:none) ve kaynak okumasıdır; `jit/`, `playsim/`, `menu/`, `rendering/` gibi alanlar okunmadı. Derleyici/VM için ayrı test ağacı görülmedi; "test edilmiş" diye anlatılmamalı. Derleme/çalıştırma yapılmadı.
- **Bağlam farkı:** ZScript, Doom motoruna gömülü C-benzeri, sınıf/durum-makinesi ağırlıklı bir dildir; UW'nin Warband module sistemi ve genel amaçlı dil hedefiyle doğrudan örtüşmez. Buradan gelen fikirler UW'nin Perspektif Anayasası'na (mekanik/özellik deposu değil, saf dil) uyarlanmadan taşınmamalı.
- **Bakım/erişim:** GitHub API anonim kota nedeniyle 403 verdi; son commit ve lisans HTML + klon + tek dosya kanıtlarıyla doğrulandı. Büyük C++ reposu sık `master` hareket eder; bu rapordaki tüm satırlar `c26ce2e6` anına aittir.
- **Doküman/örnek kopyalama tuzağı:** `wadsrc/static/zscript` ve `docs/licenses` dosyaları da GPL/karma lisans kapsamındadır; rapora uzun alıntı taşımak yerine yalnız konum ve kısa kavram özeti verildi.

## Öneri

**Yalnız referans, şimdilik P2 (kod alma yok).** İlk somut adım: `src/common/scripting/frontend/zcc_parser.cpp:513-516` ve `src/common/scripting/vm/vmexec.cpp:123-150` dosyalarını, UW `uw_diag` toparlanma politikası ve `uw_sim` yürütme kipleri notuyla yan yana koyup yarım sayfalık bir "hata bastırma + denetimli/denetimsiz yürütme" tasarım notu çıkarmak; ayrıca `src/common/scripting/dap/` klasör yapısını Studio oyun içi debugger yerleşim adayı olarak not etmek. Bağımlılık, klonlama zorunluluğu veya kod taşıma yoktur.
