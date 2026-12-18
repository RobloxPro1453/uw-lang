# pmndrs/jotai

> **Özet:** React için atomik, türetilmiş ve async durum yönetimi sunan MIT lisanslı, **sıfır çalışma zamanı bağımlılıklı** TypeScript kütüphanesi (v3.1.0, `react >=18`); UW Studio'da hiçbir yerde kullanılmaz ve RAPOR'un da yazdığı gibi Zustand'a alternatiftir — ikisi aynı anda benimsenmemelidir. **P2** — v0.5'te atomik panel-durum seçeneği olarak referans; bugün için eylem yok.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/pmndrs/jotai> |
| Son commit | 2026-12-01 21:37:57 +0900, kısa `cee5763` — klon `git log -1`: `cee57633e01e301cf5a60226f073f9de37544d39 2026-12-01 21:37:57 +0900`; GitHub API (`gh api repos/pmndrs/jotai`, 2026-12-18): `archived=false`, `license=MIT`, `default_branch=main`, `stargazers_count=21406`, `pushed_at=2026-12-01T12:39:01Z`. En son GitHub sürümü `v3.1.0` (2026-12-01); npm `jotai@3.1.0` (klonla aynı). |
| Lisans | **MIT** — `LICENSE:1-3` "MIT License / Copyright (c) 2020 Poimandres"; `package.json:98` `"license": "MIT"`; GitHub API `license.spdx_id=MIT`. |
| Klon | `_yerel/acikkaynakarastirma/repolar/jotai/` — SHA `cee57633e01e301cf5a60226f073f9de37544d39` (`git log -1`, `--depth 1`) |
| Dil / boyut | TypeScript (`.ts/.tsx`); `.git` hariç 336 dosya, ~3,2 MB (docs, website, examples, benchmarks dahil). `src/` yalnız **25 dosya**: `vanilla/internals.ts` 1.362 satır, `vanilla/atom.ts` 139, `vanilla/store.ts` 41, `react/useAtomValue.ts` 76, `react/useAtom.ts` 58, `react/Provider.ts` 49 vb. `tests/` 45 dosya (43 test dosyası + `setup.ts` + `test-utils.ts`). |
| Öncelik | **P2** — v0.5'te granüler/panel-yerel durum için alternatif tasarım referansı; Studio'nun mevcut tek React-context store'u için öncelikli aday Zustand'dır (bkz. `zustand.md`). |

## Ne yapar (kanıtlı)

- **Konum ve çekirdek iddia:** `README.md:17-21` "Jotai scales from a simple useState replacement to an enterprise TypeScript application. Minimal core API (2kb), Many utilities and extensions, No string keys (compared to Recoil)." `package.json:5` sürüm `3.1.0`; `package.json:61` `sideEffects:false`; `package.json:139` peer `react >=18.0.0`, `@types/react >=18.0.0`; **run-time `dependencies` yoktur**. TypeScript 5.5+ için `exports` haritası (`package.json`): `.`, `./utils`, `./vanilla`, `./vanilla/utils`, `./vanilla/internals`, `./react`, `./react/utils` — React'ten bağımsız "vanilla" kullanım da mümkündür.
- **Atom ve store (dosya:satır):**
  - `src/vanilla/atom.ts:75-98` `atom(value)` / `atom(read)` / `atom(read, write)` aşırı yüklemeleri — ilkel (primitive), türetilmiş (read-only) ve yazılabilir türetilmiş atomlar.
  - `src/vanilla/store.ts:14-21` `createStore(): Store`; `:23-28` `INTERNAL_overrideCreateStore`; `:30-49` `getDefaultStore()` — varsayılan store'u tembel kurar, geliştirme modunda `globalThis.__JOTAI_DEFAULT_STORE__` ile **çoklu Jotai kopyası** uyarısı verir (`:38-46`, "Detected multiple Jotai instances. It may cause unexpected behavior with the default store."). Bu, monorepo/çok paketli Studio'da dikkat edilmesi gereken somut bir tuzaktır.
  - `src/vanilla.ts:1-12` dışa aktarım: `atom`, tipler (`Atom`, `WritableAtom`, `PrimitiveAtom`) ve `Store` (`get`/`set`/`sub`). Asıl motor `src/vanilla/internals.ts` (1.362 satır, `INTERNAL_buildStoreRev4` vb. revizyonlu dahili API).
- **React bağlantısı (`src/react/`):** `react.ts:1-8` — `'use client'` yönergesiyle `Provider`, `useStore`, `useAtomValue`, `useAtomValueRaw`, `useAtomValueRawSync`, `useSetAtom`, `useAtom` dışa aktarımı. `Provider.ts:10-49` React context ile `Store` sağlar; `store` prop'u verilmezse `useRef` ile bileşen başına yeni store kurar (`:38-47`), aksi halde `getDefaultStore()` kullanılır (`:18-21`). `useAtomValue.ts:56-66` atom değerine abone olur; `useSetAtom.ts` (43 satır) yalnız yazıcı; `useAtom.ts` (58 satır) ikisini birleştirir. `react/useHydrateAtoms.ts:29-49` sunucu/başlangıç hidrasyonu (`dangerouslyForceHydrate` seçeneği `:8,49`), `react/utils/useResetAtom.ts`, `react/utils/useAtomCallback.ts` (19 satır).
- **Yardımcılar (`src/vanilla/utils/`):** `atomWithStorage.ts` 265 satır (localStorage/custom `Subscribe`/`getOnInit` desteği, `:10-28`), `splitAtom.ts` 216 satır (diziyi atom dizisine bölme), `atomWithObservable.ts` 198 satır (RxJS/observable köprüsü), `unwrap.ts` 139 satır (Promise'lı atomdan değer), `selectAtom.ts` 57, `freezeAtom.ts` 58, `atomWithDefault.ts` 42, `atomWithRefresh.ts` 47, `atomWithReset.ts` 31, `atomWithReducer.ts` 21, `atomWithLazy.ts` 15. `utils.ts` ve `vanilla/utils.ts` bunları paket girişlerine bağlar.
- **Test ve doküman:** `tests/` 45 dosya — çekirdek (`basic`, `async`, `async2`, `abortable`, `dependency`, `error`, `items`, `onmount`, `optimization`, `provider`, `transition`), store (`store`, `storedev`, `internals`, `memoryleaks`), kancalar (`useAtomValue`, `useAtomValueRaw`, `useAtomValueRawSync`, `useSetAtom`, `useHydrateAtoms`, `useResetAtom`, `useAtomCallback`) ve yardımcılar (`atomWithStorage`, `atomWithObservable`, `splitAtom`, `unwrap`, `selectAtom`, `freezeAtom`…). `vitest` + `tsc --noEmit` + `eslint` + `prettier` betikleri `package.json` `scripts` içindedir. `docs/`, `website/`, `examples/`, `benchmarks/` ağaçta mevcuttur (bu incelemede içerikleri ayrıntılı okunmadı; `pnpm install`/test koşturulmadı).

## Lisans ve kod alınabilir mi

- **MIT — kod alınabilir/bağımlılık olarak kullanılabilir.** `LICENSE:1-3` MIT telifi ("Copyright (c) 2020 Poimandres"); `package.json:98` `"license":"MIT"`; API `MIT`. Telif ve izin bildirimi kopyalarda/türevlerde korunur, garanti yoktur.
- Bağımlılık olarak kullanılırsa dağıtılan pakette MIT bildirimi korunur; dosya kopyalanırsa dosya başında/commit'te atıf. Depodaki `website/`/`examples/` içerikleri ayrı lisanslı üçüncü taraf varlık içerebilir; kopyalanmaz. Lisans nettir.

## UW'ye somut kazanç

- **Durum yönetimi karşılaştırması (Studio):** `studio/src/store.tsx` (1.142 satır) tek bir React context tabanlı merkezi store'dur; başlık yorumu "Central app state (React context). Panels talk to the shell only through this store and the dockview handle" der. `studio/src` içinde `zustand`/`jotai`/`@react-three` geçmez (`rg` boş). Panel-durumunun ince taneli (atomik) tutulması düşünülürse Jotai'nin `atom` + türetilmiş atomları, `useAtomValue` ile yalnız ilgili bileşeni yeniden çizmesi, `useHydrateAtoms`, `atomWithStorage` gibi araçlar somut örnektir (RAPOR.md:329: "Büyük tek store yerine bağımsız panel/asset selection durumları atomik ve yerel tutulacaksa seçenek").
- **Zustand'a göre öne çıkanlar:** sıfır çalışma zamanı bağımlılığı; React dışı `createStore()` (`vanilla.ts`) ile test/saf mantıkta kullanılabilirlik; türetilmiş değerlerin `atom((get) => ...)` ile tanımlanması; atom başına bağımsız abonelik. **Buna karşılık:** RAPOR.md:329 ve notlar `14-tauri-monaco.md:43-44` açıkça "Zustand yerine alternatif; ikisini aynı state katmanında birlikte benimsemeyin" der.
- **İlgili UW dosyaları:** `studio/src/store.tsx`, `studio/package.json`; notlar `14-tauri-monaco.md:44,84`, `RAPOR.md:329`; kardeş rapor `zustand.md`.

## Maliyet (gün)

- **Yalnız referans/karşılaştırma: 0 gün.**
- **Tek bir izole panel-durumu için atom pilotu: ~1–2 gün** — `jotai ^3.1.0` kurulumu, mevcut context store'dan bağımsız küçük bir seçim/filtre durumunun atomlara taşınması, `tsc --noEmit` ve Vitest duman testi.
- **Merkezi store'u Jotai'ye taşıma: ~5–10 gün** — önerilmez; `zustand` adayıyla aynı işi iki kez yapmak ve iki state katmanı riski doğurur.

## Riskler ve tuzaklar

- **Yeni ana sürüm (v3.1.0, 2026-12-01):** Klon ve npm en son sürümü yeni bir ana sürüm serisidir; v2→v3 geçiş notları/API kırılmaları bu incelemede okunmadı. Ekosistem (ör. `jotai-*` eklentileri, drei/R3F içi kullanım yok) bu sürümle uyum açısından ayrıca doğrulanmalıdır.
- **İki state yığını:** Studio zaten React context + `dockview` kullanır; Jotai eklemek üçüncü bir desen getirir. RAPOR'un "ikisini birlikte benimsemeyin" kuralına uyulmalı; merkezi iş parçacığı için Zustand, granüler yerel durum için Jotai seçenekleri **birbirinin alternatifi** olarak karara bağlanmalıdır.
- **Dahili API/çoklu kopya:** `vanilla/internals.ts` 1.362 satır ve `INTERNAL_*` adlarıyla revizyona açıktır; dışarıdan içe aktarılması kırılgandır. `store.ts:38-46` çoklu Jotai kopyası uyarısı monorepo kurulumlarında ciddiye alınmalıdır. `'use client'` yönergeleri SSR/istemci sınırında dikkat ister (Studio Tauri istemcisidir, etkisi sınırlı).
- **Test/doküman kapsamı:** 43 test dosyası ve `docs/`/`website/` olgunluk göstergesidir; ancak bu raporda testler koşturulmadı. 21,4 bin yıldız kaliteyi tek başına kanıtlamaz; atom sayısı arttıkça bellek sızıntısı testleri (`memoryleaks.test.ts`) UW senaryosunda tekrarlanmalıdır.
- **Lisans:** MIT; telif bildirimi korunur. Sorun yoktur.

## Öneri

**Şimdilik yalnız referans; P2.** İlk somut adım: state katmanı kararı verilirken `zustand.md` ile yan yana tek bir karşılaştırma yapmak; Studio'nun merkezi store'u için **Zustand** adayını seçmek, Jotai'yi aynı anda kurmamak. İleride yalnız bir panelin yerel durumu için atomik model gerekirse 1–2 günlük izole pilot değerlendirilebilir.
