# pmndrs/react-three-fiber

> **Özet:** Three.js sahnesini React bileşenleriyle (JSX) kuran MIT lisanslı React renderer'ı; **v9 React 19** ile eşleşir (`react >=19 <19.4`), UW Studio'nun `react ^19.0.0` + `three ^0.187.0` ortamına sürüm aralığı olarak uyar. Studio bugün R3F kullanmadan saf `three` paneli çalıştırdığından rapor **P1** — R3F v9 pilotu için güçlü tasarım/entegrasyon referansıdır.

| Alan | Değer |
|---|---|
| Bağlantı | <https://github.com/pmndrs/react-three-fiber> |
| Son commit | 2026-12-04 03:38:47 +0900, kısa `d23a8b4` — klon `git log -1`: `d23a8b4b6415ba8df3516a37d379c076c5343e28 2026-12-04 03:38:47 +0900`; GitHub API (`gh api repos/pmndrs/react-three-fiber`, 2026-12-18): `archived=false`, `license=MIT`, `default_branch=master`, `stargazers_count=34496`, `pushed_at=2026-12-08T15:33:10Z`. En son GitHub sürümü `v9.8.2` (2026-10-15); npm `@react-three/fiber@9.8.2`. Depoda `packages/fiber/package.json:3` sürümü `9.8.1` (klon commit'i 9.8.2 yayınından sonraki bir geliştirme anına ait olabilir; yayın sürümü npm'de 9.8.2). |
| Lisans | **MIT** — `LICENSE:1-3` "MIT License / Copyright (c) 2019-2025 Poimandres"; `packages/fiber/package.json:13` `"license": "MIT"`; GitHub API `license.spdx_id=MIT`; `packages/test-renderer` ve `packages/eslint-plugin` de MIT. |
| Klon | `_yerel/acikkaynakarastirma/repolar/react-three-fiber/` — SHA `d23a8b4b6415ba8df3516a37d379c076c5343e28` (`git log -1`, `--depth 1`) |
| Dil / boyut | TypeScript/TSX + JavaScript; `.git` hariç 234 dosya, ~4,1 MB. Monorepo `packages/`: `fiber` (çekirdek), `test-renderer` (9.1.1), `eslint-plugin` (0.1.2), `shared`. `packages/fiber/src/` 22 dosya (~3.900 satır); `packages/fiber/tests/` 13 test dosyası (+ snapshot'lar); `docs/` 58 dosya (21 Markdown); `example/` 51 dosya. |
| Öncelik | **P1** — React 19 + three ^0.187 ortamıyla uyumlu tek olgun React-Three renderer'ı; Model3d/MapTerrain3D'yi bileşenleştirmek veya yeni 3B araç panelleri kurmak için başlıca aday, ancak mevcut panel çalışır durumda ve geçiş ayrı bir mimari karardır. |

## Ne yapar (kanıtlı)

- **Tanım ve ana sürüm eşleşmesi:** `readme.md:13-15` "react-three-fiber is a React renderer for threejs. Build your scene declaratively with re-usable, self-contained components that react to state..." `readme.md:22` uyarısı: "Three-fiber is a React renderer, it must pair with a major version of React... `@react-three/fiber@8` pairs with `react@18`, `@react-three/fiber@9` pairs with `react@19`." `packages/fiber/package.json:66-69` peer: `react: ">=19 <19.4"`, `react-dom: ">=19 <19.4"`, `three: ">=0.156"`; `devDependencies` `@types/react-reconciler ^0.33.0` ve `react-reconciler ^0.34.0` (`:45-48`).
- **Bağımlılıklar (`packages/fiber/package.json:51-59`):** `@babel/runtime`, `@types/webxr`, `base64-js`, `buffer`, `its-fine ^2.1.1`, `react-use-measure ^2.1.7`, `scheduler ^0.28.0`, `suspend-react ^0.1.3`, `use-sync-external-store ^1.4.0`, `zustand ^5.0.3`. Yani R3F kendi iç durum makinesini **zustand** store'u ile yönetir (`src/core/store.ts:3-4`, `:146 createStore`).
- **Çekirdek kaynak (`packages/fiber/src/core/`, dosya:satır):**
  - `root.tsx:70` `export function createRoot`, `:124` `configure(props: RenderProps<TCanvas>)`, `:235` `unmountComponentAtNode` — canvas'a bağlanma/kök yaşam döngüsü.
  - `hooks.tsx:36` `useThree`, `:48` `useFrame(callback, renderPriority = 0)`, `:62` `useGraph`, `:139` `useLoader` — React kancalarıyla three durumuna erişim.
  - `reconciler.tsx:4` `Reconciler` içe aktarımı, `:84-85` `attach`/`AttachType`, `:105` `attach` prop'u; `extend.ts:24-26` `extend(...)` ile özel three nesnelerinin JSX kataloğuna eklenmesi.
  - `events.ts:24-78` — `THREE.Intersection`/raycaster tabanlı olay türleri, `onClick`, `onPointerDown/Up/Move/Leave/Cancel` (`:39-52`), `FilterFunction` (`:68`), katman `priority` (`:74-78`), `compute`/`filter`/`stopPropagation`.
  - `loop.ts:76` `state.gl.render(...)`, `:88` `loop(timestamp)` `requestAnimationFrame(loop)` (`:89`), `:130` `invalidate(state?, frames=1)` — isteğe bağlı render döngüsü (`frameloop`).
  - `web/Canvas.tsx:19` `CanvasProps`; `:30` `resize?: ResizeOptions` (`react-use-measure`), `:31-33` `eventSource` ve olay öneki, `:44` `events = createPointerEvents`, `:47-53` `shadows`, `linear`, `flat`, `legacy`, `frameloop`, `dpr` seçenekleri; `native/Canvas.tsx` (273 satır) React Native/Expo yolu.
  - `index.tsx` 6 satır (giriş), `three-types.ts` 89 satır (JSX `ThreeElements` tipleri), `configuration.ts` 345 satır, `store.ts` 340 satır, `utils.tsx` 538 satır, `parameters`/`renderer.ts` 50 satır.
- **Test-renderer ve eklentiler:** `packages/test-renderer/src/index.tsx:97-101` `create`, `act`, `waitFor` ve `ReactThreeTest` dışa aktarımı — three sahnesini WebGL olmadan Jest ile test etmek için (`createTestCanvas.ts`, `createTestInstance.ts`, `fireEvent.ts`, `WebGL2RenderingContext.ts`). `packages/eslint-plugin` R3F JSX kuralları için ayrı paket. `packages/fiber/tests/`: `canvas.test.tsx`, `canvas.native.test.tsx`, `configuration.test.tsx`, `dpr.test.tsx`, `events.test.tsx`, `hooks.test.tsx`, `index.test.tsx`, `loop.test.tsx`, `polyfills.test.ts`, `reconciler.test.ts`, `renderer.test.tsx`, `types.test.tsx`, `utils.test.tsx` (13 test dosyası).
- **Doküman ve örnek:** `docs/` 21 Markdown (klasörler: `advanced`, `API`, `development`, `getting-started`, `tutorials`); `example/` 51 dosya. Kök `package.json` `test` = `jest --coverage`, `typecheck` = `tsc --noEmit --strict`, `build` = `preconstruct build`; `postinstall` `preconstruct dev && yarn patch-react-reconciler` (özel `vite build` yaması). `readme.md:26-28` iddiası "Does it have limitations? None. Everything that works in Threejs will work here without exception" (pazarlama iddiası; UW'de ölçülmeli). Bu incelemede `yarn install`/test/build koşturulmadı; yalnız kaynak okundu.

## Lisans ve kod alınabilir mi

- **MIT — kod alınabilir/bağımlılık olarak kullanılabilir.** `LICENSE:1-3` MIT telifi ("Copyright (c) 2019-2025 Poimandres"); `packages/fiber/package.json:13` `"license":"MIT"`; API `MIT`. Tüm monorepo paketleri (`fiber`, `test-renderer`, `eslint-plugin`, `shared`) MIT'dir. Telif + izin bildirimi korunur, garanti yoktur.
- Bağımlılık olarak kullanılacaksa `packages/fiber/LICENSE` bildirimi dağıtılan üründe korunur; dosya kopyalanırsa başında/commit'te MIT atfı verilir. `example/` ve `docs/` görselleri üçüncü taraf varlık/lisans içerebilir; kopyalanmaz. Lisans net; sorun yoktur.

## UW'ye somut kazanç

- **Model3d paneli (pilot):** `studio/src/panels/model3d/index.tsx` (1.214 satır) ve `studio/src/components/BrfMeshScene.tsx` şu an saf three kullanır (`studio/package.json`: `react ^19`, `three ^0.187.0`, `@react-three/fiber` yok). R3F pilotu `brfThree.buildMesh` verisini `<mesh><bufferGeometry .../></mesh>` bileşenine dönüştürüp `Canvas` (`shadows`, `dpr`, `frameloop="demand"`) + `useFrame` + `useThree` ile sahne kurmayı sağlar. `frameloop="demand"` ve `invalidate` (`loop.ts:130`) boşta GPU tüketimini azaltmak için önemlidir.
- **Neden ayrı bir değer:** R3F yalnız bir kolaylık değildir; `its-fine` + `useThree`/`useFrame` + `events.ts` raycaster katmanı ile 3B sahne öğelerini React durumu/araç çubuğuyla bağlar (RAPOR.md:354: "3B sahne ve araç çubuğu bileşenlerini bağlamak"). Seçim, hover, tıklama olayları (`onPointerMove`, `onClick`, `priority`) Model3d'de mesh/ekipman seçimi için hazırdır; `packages/test-renderer` ile saf three geometri mantığını WebGL'siz test etmek mümkündür.
- **Yeni 3B paneller (v0.5):** Karakter/ekipman önizleme, Forge/model hattı, Harita 2.0'ın 3B tutamaçları gibi bileşen ağırlıklı panellerde `Canvas` + `extend` + hooks, dockview/React panelleriyle aynı dilde geliştirmeyi hızlandırır.
- **Mimari uyum:** Perspektif Anayasası'na göre dil/motor bağımsızdır; R3F yalnız Studio ön yüzünün React render katmanıdır, derleyiciye/ritime dokunmaz. `readme.md:30-32` iddiası "No. There is no overhead. Components render outside of React. It outperforms Threejs in scale due to React's scheduling abilities." olarak geçer; doğruluğu UW senaryosunda ölçülmelidir.
- **İlgili UW dosyaları:** `studio/package.json`, `studio/src/panels/model3d/index.tsx`, `studio/src/components/BrfMeshScene.tsx`, `studio/src/panels/map/MapTerrain3D.tsx`, `studio/src/lib/brfThree.ts`; notlar `15-media.md:9,39`, `RAPOR.md:354`; kardeş raporlar `drei.md`, `three-js.md`.

## Maliyet (gün)

- **R3F v9 pilotu (tek panel, ör. Model3d salt-okunur görünüm): ~3–6 gün** — `@react-three/fiber ^9` + `@react-three/drei` (gerekiyorsa) kurulumu, `tsc --noEmit`/Vite bundle etkisi, `brfThree.ts` mesh kurulumunun `Canvas` + `useFrame` + `OrbitControls` bileşenine taşınması, çoklu mesh/doku/dispose davranışının duman testi, mevcut `OrbitControls`/`Raycaster` etkileşimlerinin paritesinin doğrulanması.
- **Kalan paneller/tutamaçlar (MapTerrain3D, seçim, gizmo): ~5–10 gün** — yalnız pilot başarılı ve ölçüm eşdeğer/iyiyse. Mevcut saf three yolunu korumak **0 gün**; R3F yalnız referans incelenirse bu raporla sınırlıdır.

## Riskler ve tuzaklar

- **React 19 üst sınırı:** peer `react >=19 <19.4` (`packages/fiber/package.json:66`). UW `react ^19.0.0` bildirir; npm çözümlemesi 19.4+ bir sürüme çıkarsa R3F peer uyarısı/çakışması doğar. `package-lock.json` ile React sürümü sabitlenmeli; React 20'ye geçiş ayrı bir R3F ana sürümü ister (README'deki eşleşme kuralı).
- **İki paralel render yığını:** R3F'ye yalnız bir panelde geçmek Studio'da saf three (`brfThree.ts`) ile R3F'yi bir arada yaşatır; ortak geometri/koordinat yardımcıları çift bakım ve tutarsızlık riski taşır. Önce tek yönlü karar (pilot → ya tam geçiş ya iade) ve `brfThree.ts` sınırının korunması gerekir.
- **Test/build altyapısı:** Kök `postinstall` `preconstruct dev && yarn patch-react-reconciler` (özel `vite build` yaması) ve `react-reconciler ^0.34.0` eşlemesi kırılgandır; React sürüm yükseltmelerinde React ekosistemiyle uyum kontrol edilmelidir. `readme.md` "limitation yok" iddiası pazarlamadır; `useFrame` içinde React dışı mutasyonlar, `dispose` ve eşzamanlı render davranışı UW'de test edilmelidir.
- **Sürüm/klon farkı:** Klon `packages/fiber/package.json` 9.8.1 iken npm'de 9.8.2 vardır; doğrudan GitHub tarball'ı yerine npm sürümü kullanılmalıdır. Depo `master` üzerinde 2026-12-08'e kadar ilerlemiştir (klon 2026-12-04).
- **Yanlış güven:** 34,5 bin yıldız olgunluk göstergesidir ancak R3F bir three sarmalayıcısıdır; BRF parser, iskelet/poz, kamera kontrolü veya performans optimizasyonu kendiliğinden gelmez. `example/` (51 dosya) ve `docs/` üretim API taahhüdü değildir; varlık/lisansları ayrıca kontrol edilmelidir.
- **Lisans:** MIT; telif bildirimi korunmalıdır. Transitif `zustand ^5.0.3`, `its-fine`, `scheduler`, `suspend-react` vb. bağımlılıkların lisansları da (çoğu MIT) kurulumda denetlenmelidir.

## Öneri

**Yalnız referans / koşullu pilot (P1).** İlk somut adım: acil iş saf three yolunu (bkz. `three-js.md`) kırmamak; v0.5 planında Model3d'nin salt-okunur görünümü için 3–6 günlük bir R3F v9 + drei pilotu kararlaştırılıp `react` sürümü `<19.4` sınırında lockfile ile sabitlenmeli, bundle boyutu ve etkileşim paritesi ölçülmeden mevcut paneller taşınmamalıdır. Lisans MIT olduğundan uygun atıfla bağımlılık olarak kullanılabilir.
