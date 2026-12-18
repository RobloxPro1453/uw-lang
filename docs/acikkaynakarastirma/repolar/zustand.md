# pmndrs/zustand

> **Özet:** React için hook tabanlı, küçük, sağlayıcısız (provider'sız) merkezi state store'u sunan MIT lisanslı TypeScript kütüphanesi (v5.1.0, `react >=18`); `persist`, `devtools`, `subscribeWithSelector`, `immer`, `shallow` ve deneysel `ssrSafe` araçlarıyla birlikte gelir. UW Studio'nun 1.142 satırlık React-context store'u (`studio/src/store.tsx`) için **P1** — merkezi durum/state yönetimi adayı; R3F ve drei de kendi içlerinde zustand kullanır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/pmndrs/zustand> |
| Son commit | 2026-12-03 08:29:30 +0900, kısa `e76346b` — klon `git log -1`: `e76346b36c1e29e4de747996748fda3b22cda6d9 2026-12-03 08:29:30 +0900`; GitHub API (`gh api repos/pmndrs/zustand`, 2026-12-18): `archived=false`, `license=MIT`, `default_branch=main`, `stargazers_count=59139`, `pushed_at=2026-12-14T18:42:22Z`. En son GitHub sürümü `v5.1.0` (2026-11-06); npm `zustand@5.1.0` (klonla aynı). |
| Lisans | **MIT** — `LICENSE:1-3` "MIT License / Copyright (c) 2019 Paul Henschel"; `package.json:113` `"license": "MIT"`; GitHub API `license.spdx_id=MIT`. |
| Klon | `_yerel/acikkaynakarastirma/repolar/zustand/` — SHA `e76346b36c1e29e4de747996748fda3b22cda6d9` (`git log -1`, `--depth 1`) |
| Dil / boyut | TypeScript; `.git` hariç 101 dosya, ~1,5 MB. `src/` yalnız **16 dosya**: `vanilla.ts` 100, `react.ts` 64, `traditional.ts` 88, `middleware.ts` 17, `middleware/devtools.ts` 740, `middleware/persist.ts` 401, `middleware/immer.ts` 87, `middleware/redux.ts` 50, `middleware/subscribeWithSelector.ts` 73, `middleware/ssrSafe.ts` 25, `middleware/combine.ts` 15, `vanilla/shallow.ts` 74, `react/shallow.ts` 12, `shallow.ts` 2, `index.ts` 2, `types.d.ts` 5. `tests/` 16 dosya (14 test dosyası + `setup.ts` + `test-utils.ts`). |
| Öncelik | **P1** — Studio'nun merkezi çok-panel durumu (aktif çalışma alanı, panel kayıt defteri, seçim, tercihler) için en küçük ve olgun aday; ancak geçiş mimari karar ve ölçülmüş pilot ister, v0.4.0'ı doğrudan bloke etmez. |

## Ne yapar (kanıtlı)

- **Tanım:** `README.md:17` "A small, fast and scalable bearbones state-management solution using simplified flux principles. Has a comfy API based on hooks, isn't boilerplatey or opinionated." `README.md:19` "zombie child", "react concurrency" ve "context loss" tuzaklarını doğru ele aldığını iddia eder; `README.md:31-41` store bir hook'tur, `create` ile kurulur (`README.md:35-39`); `README.md:45` "Use the hook anywhere, no providers are needed." `package.json:6` sürüm `5.1.0`; `package.json:61` `sideEffects:false`.
- **Bağımlılık/peer (`package.json:159-180`):** Çalışma zamanı `dependencies` yoktur; peer'lar `react >=18.0.0`, `@types/react >=18.0.0`, `immer >=9.0.6`, `use-sync-external-store >=1.2.0` — **hepsi `peerDependenciesMeta` ile isteğe bağlı**. Yani React dışında ek zorunlu paket yoktur.
- **Çekirdek (dosya:satır):**
  - `src/vanilla.ts:66` `setState` (`replace` seçenekli partial birleştirme), `:83` `getState`, `:88` `subscribe(listener)`, `:99` `export const createStore` — React'ten bağımsız saf store; React dışından da (test, arka plan görevi) kullanılabilir.
  - `src/react.ts:17-30` `useStore`; `:30` `const slice = React.useSyncExternalStore(...)` — React 18+ eşzamanlı özelliklerle uyumlu abonelik; `:39` `UseBoundStore` tipi (hook + `getState`/`setState`/`subscribe` birleşik). `src/traditional.ts` (88 satır) eşitlik fonksiyonlu `createWithEqualityFn` varyantı; `index.ts` girişi 2 satır.
  - `src/vanilla/shallow.ts:48` `shallow<T>(valueA, valueB)`; `src/react/shallow.ts` `useShallow` sarmalayıcısı (`README.md:93-117` çoklu dilim seçimi örneği).
- **Middleware (`src/middleware.ts:1-17` dışa aktarımı):**
  - **persist** — `persist.ts:31` `createJSONStorage`, `:176` `persistImpl`, `:179` varsayılan `() => window.localStorage`; `:8-22` `getItem`/`setItem`/`removeItem` ve `PromiseLike` dönüşlü asenkron depolamaya izin verir; `:43-56` JSON serileştirme; `version`, `migrate`, `partialize`, `onRehydrateStorage`, `skipHydration` seçenekleri (`:15-22` başlıkları; `README.md:292-298` "persist with createJSONStorage"). 401 satır.
  - **devtools** — `devtools.ts:9-11` `__REDUX_DEVTOOLS_EXTENSION__.connect` erişimi; `:237` `devtoolsImpl`, `:562` `export const devtools`; `:61-75` aksiyon adı/`setState` yakalama; `README.md:366-392` Redux DevTools Chrome eklentisi ile zaman yolculuğu/durum inceleme, birden fazla store için ayrı bağlantı adları. 740 satır.
  - **subscribeWithSelector** — `subscribeWithSelector.ts:72`; seçiciye göre abone olma (React dışı dinleyiciler).
  - **immer** — `immer.ts:87`; değiştirilemez güncelleme yazımını kolaylaştırır (immer ^9+ isteğe bağlı).
  - **redux** — `redux.ts:50`; `(state, action)` şeklinde reducer/action kapsamı. **combine** — `combine.ts` (15 satır); dilim birleştirme.
  - **ssrSafe** — `ssrSafe.ts:3-6` yorumu "This is experimental middleware. It will be changed before finalizing it."; SSR sırasında `setState` çağrısını hata vererek engeller (`:17-24`); `middleware.ts:17` `unstable_ssrSafe` adıyla dışa aktarılır. **Kararlı API değildir.**
- **Test ve doküman:** `tests/` 16 dosya — `basic.test.tsx`, `vanilla/basic.test.ts`, `devtools.test.tsx`, `immer.test.tsx`, `persistSync.test.tsx`, `persistAsync.test.tsx`, `persistPromiseLike.test.ts`, `ssr.test.tsx`, `subscribe.test.tsx`, `shallow.test.tsx`, `middlewareTypes.test.tsx`, `types.test.tsx` vb. `package.json` `test:spec` = `vitest run`, `test:types` = `tsc --noEmit`, `test:lint`; `docs/` altında yalnız `README.md` + `bear.jpg` vardır, ayrıntılı doküman `zustand.docs.pmnd.rs` sitesindedir (`README.md:21`). Bu incelemede `pnpm install`/test/build koşturulmadı; kaynak okundu.

## Lisans ve kod alınabilir mi

- **MIT — kod alınabilir/bağımlılık olarak kullanılabilir.** `LICENSE:1-3` MIT telifi ("Copyright (c) 2019 Paul Henschel"); `package.json:113` `"license":"MIT"`; API `MIT`. Telif ve izin bildirimi kopyalarda/türevlerde korunur, garanti yoktur.
- Bağımlılık olarak kullanılırsa dağıtılan pakette MIT bildirimi korunur; dosya kopyalanırsa başında/commit'te atıf. `tests/`/`examples/` örnekleri ayrı lisanslı varlık içerebilir; kopyalanmaz. Lisans nettir.

## UW'ye somut kazanç

- **Studio merkezi store'u (`studio/src/store.tsx`, 1.142 satır):** Bugün React context + `useState`/`useMemo`/`useCallback` ile tek dosyada tutulur; `studio/package.json` içinde `zustand` doğrudan yoktur (`rg` boş). Zustand'ın `create` + seçici hook modeli (`react.ts:17-39`, `useSyncExternalStore`) aktif çalışma alanı, panel kayıt defteri, seçim, tema/tercih gibi dilimleri ayrı store/slice'lara bölmeye ve **her panelin yalnız kendi dilimine abone olup gereksiz yeniden çizilmemesine** imkân verir (RAPOR.md:328: "Active workspace, panel registry, selection ve app preferences gibi birden fazla panelin paylaştığı durum").
- **Sık değişen durum için geçici (transient) güncelleme:** `README.md:64,252` — `store.subscribe(selector, listener)` (`subscribeWithSelector.ts:72`) ile React render'ı tetiklemeden fare/oyun içi seçim/sürükleme gibi yüksek frekanslı değişiklikler dinlenebilir; panel araç çubukları gereksiz render yapmaz.
- **Kalıcılık (dikkatle):** `persist` middleware (`persist.ts:176-179`, `createJSONStorage`) localStorage veya asenkron/özelleştirilmiş depolama ile JSON kalıcılığı ve `version`/`migrate` şeması verir. RAPOR.md:328'in "layout/prefs kalıcılığını Tauri Store ile ayrıştır" notuyla birlikte değerlendirilmeli: iki ayrı kalıcılık deposu (localStorage + Tauri Store) çakıştırılmamalı, tercihlerin tek sahibi seçilmelidir. `skipHydration`/asenkron `getItem` (`persist.ts:8-22`) Tauri dosya/Store gecikmesine uygundur.
- **Hata ayıklama:** `devtools` middleware (`devtools.ts:9-11,562`) Redux DevTools ile durum geçmişini/aksiyonları izlemeyi sağlar; Tauri WebView'da geliştirme modunda eklenti erişimi yoksa zararsız geri düşer (bu davranış UW'de doğrulanmalı). `vanilla.ts:99` sayesinde arka plan/Tauri tarafındaki saf mantık testleri React'siz yapılabilir; Vitest testleri (`persistSync`/`persistAsync`/`subscribe`) kalıcılık ve abonelik davranışı için örnek yerleşim sunar.
- **İlgili UW dosyaları:** `studio/src/store.tsx`, `studio/package.json`; notlar `14-tauri-monaco.md:43,83`, `RAPOR.md:328`; kardeş raporlar `jotai.md`, `react-three-fiber.md`, `drei.md` (R3F `zustand ^5.0.3`, drei `zustand ^5.0.1` bağımlıdır; sürüm 5.x hizası korunmalıdır).

## Maliyet (gün)

- **Yalnız referans: 0 gün.**
- **Tek dilim pilotu: ~1–2 gün** — `zustand ^5.1.0` kurulumu, `store.tsx`'teki bir dilimin (ör. tema/tercih veya seçim) Zustand'a taşınması, seçici abonelik ve `tsc --noEmit` + Vitest duman testi; context store ile köprü korunur.
- **Kademeli geçiş (merkezi store'un dilim dilim taşınması): ~4–8 gün** — 1.142 satırlık `store.tsx` bağımlılıkları ve dockview/panel çağrıları çıkarılarak dilimler ayrılır, `persist`/Tauri Store sınırı netleştirilir, her panel için davranış testi yazılır. Tek seferde büyük yeniden yazım önerilmez.

## Riskler ve tuzaklar

- **Modül tekil (singleton) store ve test izolasyonu:** Provider gerekmez (`README.md:45`) ama store modül düzeyinde oluşturulursa testler arasında durum sızar; `createStore`/`vanilla.ts:99` fabrikası veya test başına sıfırlama (`store.setState(initial, true)`) gerekir. Çoklu pencere/WebView örneği oluşursa her örnek kendi store'una sahip olur; Tauri pencereleri arası paylaşım kendiliğinden gelmez.
- **Kalıcılık/hidrasyon tuzakları:** `persist` varsayılanı `window.localStorage` (`persist.ts:179`); SSR/ilk yükleme ve asenkron depolamada `getItem` `PromiseLike` dönerse hidrasyon gecikir. `version`/`migrate` olmadan şema değişikliği eski veriyi bozabilir; `partialize` ile yalnız kalıcı dilim yazılmalıdır. Veri kaybı en ağır hata olduğundan (AGENTS.md kural 1) kalıcılık akışı test edilmeden değiştirilmemelidir. Tauri Store ile çift kalıcılık çakışması riski vardır.
- **Deneysel API:** `ssrSafe` açıkça "experimental / will be changed" (`ssrSafe.ts:3-6`) ve `unstable_ssrSafe` adıyla çıkar; üretimde kullanılmamalıdır. Tauri masaüstünde SSR yok denecek kadar alakasız olsa da bu örnek API kaymasının işaretidir.
- **Middleware tip karmaşası ve bundle:** `persist` 401, `devtools` 740 satır; birlikte zincirlenince TypeScript tipleri karmaşıklaşır (`middlewareTypes.test.tsx` bunun için vardır) ve devtools üretim paketine sızabilir. Yalnız gereken middleware içe aktarılmalı, üretim build'inde devtools kapatılmalıdır. `immer`/`redux` peer'ları isteğe bağlıdır (`package.json:159-180`), kurulmadıkça ilgili middleware kullanılmamalıdır.
- **Yanlış güven / durum tasarımı:** 59,1 bin yıldız ve 101 dosyalık minimal çekirdek olgunluk göstergesidir; ancak Zustand durum mimarisini kendiliğinden çözmez — seçicilerde yeni nesne döndürmek (`useShallow` kullanılmazsa) her render'da yeniden çizim doğurabilir. `README.md:19` concurrency/context-loss iddiaları React 19 + Tauri WebView ortamında UW tarafından test edilmelidir. Testler bu raporda koşturulmadı.
- **Lisans:** MIT; telif bildirimi (`LICENSE:3`) korunur. R3F/drei zaten kendi bağımlılıklarında `zustand ^5.0.x` getirdiğinden (bkz. `drei.md`, `react-three-fiber.md`) sürüm 5.x ile çakışma olmaması için tek sürüm hizalanmalıdır.

## Öneri

**Uyarla / koşullu pilot (P1).** İlk somut adım: v0.5 tasarımında Studio merkezi store'u için Zustand'ı Jotai'ye karşı tek aday olarak seçip 1–2 günlük izole dilim pilotu yapmak (ör. tema/tercih + seçim), seçici abonelik ve `persist`/Tauri Store sınırını belgelemek; pilot mevcut context store'a göre ölçülebilir kazanç sağlar ve testler geçerse dilim dilim geçiş planlamak. Lisans MIT'tir; bağımlılık olarak eklemek uygundur.
