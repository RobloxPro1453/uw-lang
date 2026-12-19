# Sahne Atölyesi tasarımı (S19 — Studio birincil, Edit Mode köprüsü)

> **Görev:** S19 [T] P1 — **ONAY damgalı tasarım/öneri belgesi** (ALAN: `tasarim-sahne`; `UW_GOREV_BANKASI.md:179`). **Bu belge kod yazmaz, yapım görevi değildir.** Kod değişmedi, commit/push yok, `Module_system 1.171/` ve `kit-meta/` salt okunur kaldı.
> **Tarih:** 2026-12-19. **Önceki adım:** S18 [A] `docs/bilgi/studio_tasarim/SCO_BICIMI.md` (bitti; `UW_GOREV/bitti/S18.md`) ve karar önerisi **C — Hibrit, Studio birincil**.
> **Kapsam:** Sahne Atölyesi'nin panel yerleşimi, modları, araç çubuğu, kısayolları, 3B görünüm/önizleme taklidi, seçim/tutama taşıma, dönüşüm kuralları, özellik paneli, Edit Mode köprüsü (oyunda doğrula / eski `.sco`'yu Edit Mode'da yeniden kaydet), `.sco` salt-okur inceleme + ham bölüm korumalı güvenli yazıcı (yedek, atomik yazım, geri al/yinele, doğrulama, bilinmeyen alanları koruma), BRF/model önizleme entegrasyonu, HTTP/oyun dışı önizleme taklidi, ASCII ekran krokileri, veri modeli, geçiş planı, riskler ve P0/P1/P2 eksik listesi.
> **Kanıt etiketleri:** `[KOD]` bu oturumda salt okunan depo kodu (`dosya:satır`; çalışma ağacında başka ajanların commit edilmemiş değişiklikleri vardı, bu belge yalnız okunan anlık görüntüyü anar); `[S18]` `SCO_BICIMI.md` (biçim, ölçümler, oracle); `[DENETİM]` `docs/bilgi/studio_denetim/{sahne,genel_yapi}.md`; `[YERLESIM]` `docs/bilgi/studio_tasarim/YERLESIM.md`; `[BRF]` `docs/bilgi/studio_tasarim/BRF_BICIMI.md`; `[RAPOR]` `docs/acikkaynakarastirma/…`; `[DOĞRULANAMADI]` bu oturumda kanıtı olmayan/oyun deneyi bekleyen iddia.
> **Lisans sınırı:** GPL/AGPL/LGPL veya lisanssız kod kopyalanmaz (OpenBRF, Blender, UnityMBToolset, BladeEd, Mud Wizard, WarbandToolset, `warband-terraingen` vb. yalnız fikir/davranış/yerleşim referansı). Unlicense `mab-tools` ve MIT `ScoTools` yalnız davranış/biçim referansı olarak kullanıldı; bu belgede hiçbir araç kodu alınmadı, bu yüzden `THIRD_PARTY_NOTICES.md` değişikliği gerekmedi (§8).

---

## 0. Kısa hüküm (sahibi için)

1. **Karar C korunur: Studio birincil editör, oyun içi Edit Mode köprü.** Gerekçe S18'de kanıtlandı (`SCO_BICIMI.md:15-29,241-251`): `.sco` biçimi 1.028 tekil gerçek dosyada anlaşıldı; `mab_sco_repack.py` ise 6 dosyanın 5'inde bayt-aynı çıkmadı (`SCO_BICIMI.md:184-202`). Bu yüzden **Studio'nun ilk açılışı hiçbir bayt yazmaz** (salt-okur inceleme + Edit Mode köprüsü); güvenli yazıcı ancak altın bayt testleri geçince ve yalnız nesne düzenlemeyle açılır; AI mesh topolojisi ve zemin fırçaları en son, her biri oyun deneyi kapısıyla gelir.
2. **Nerede durur:** S02 `YERLESIM.md` bağlayıcıdır: ayrı bir üst düzey navigasyon öğesi **açılmaz**. Sahne işleri **Harita Atölyesi (`map`) > "Sahneler & Proplar"** çalışma yüzeyinde başlar (`YERLESIM.md:174,194,433-451,662`); bir sahne açıldığında merkezde aynı çatının **"Sahne: `<id>.sco`"** belge sekmesi olur (tam genişlik 3B tuval + kendi mod araç çubuğu). Eski `sceneprop` kind'ı geçiş süresince `map` + `{tab:"sahneler", sceneId?}` parametresine eşlenir; eski panel bileşeni parite dumanı geçene kadar koddan silinmez.
3. **Üç yapım dalgası (S18 §5.2 ile aynı sınır):**
   - **Dalga A (P0, sıfır yazma):** Panelin gerçek atölyeye çevrilmesi — kayıt↔`.sco` eşlemesi, `.sco` salt-okur inceleme/teşhis (v0/v2/v3/v4/"SCO değil"/bozuk), 3B salt-okur görüntüleyici (zemin/varsa BRF prop'ları/işaretçiler), "Oyunda Dene (Edit Mode)" köprüsü + "Edit Mode'da yeniden kaydet" yönlendirmesi, `Tabloda Düzenle` bağlamı, `truncated` uyarısı.
   - **Dalga B (P0/P1, güvenli yazıcı — yalnız nesneler):** Saf Rust `.sco` çekirdeği (ham bölüm koruması, sürüm koruyan yazıcı, altın bayt testleri) + Nesneler modu (seç/taşı/döndür/ölçekle/ekle/sil/kopyala/varyasyon/rastgele) + özellik paneli + geri al/yinele + doğrulayıcı + yedekli/atomik/çakışma korumalı kayıt + yedekten geri yükleme. AI mesh ve terrain bölümleri **ham bayt** kalır; v0 salt-okur; v2/v3 kendi sürümü korunarak yalnız nesne düzenlenir.
   - **Dalga C (P1/P2, ileri modlar):** Zemin Yükselt / Zemin Dokusu / Zemin Rengi fırçaları (kendi RLE kodeki + tüm gerçek katmanlarda çöz→kodla bayt-aynı testi), AI Mesh düzenleme + teşhis, Hava önizlemesi, terrain code çözümleyici/üretici, heightmap/OBJ içe-dışa aktarma, prefab/toplu `raise_height`/`reindex`, prosedürel arazi.
4. **S18'in sahne.md'ye göre düzelttiği noktalar bu belgede esastır:** (a) Renk katmanı (`ground_spec_no = -12565`) hücreleri **float değil, 4 baytlık little-endian paketli `u32`**'dir; kanal/üst bayt anlamı `[DOĞRULANAMADI]` (`SCO_BICIMI.md:145-146`). (b) Pozitif 0–10 doku katmanları `u8`, `-7793` yükseltme `f32`, `-12565` renk `u32`'dir (`SCO_BICIMI.md:132-146`). (c) `v0` salt-okurdur; `v2/v3/v4` sürümü korunarak yazılır; otomatik v4'e yükseltme yoktur (`SCO_BICIMI.md:173`). (d) `unk` alanına anlam yüklenmez, dosyanın kendi ham değeri korunur; yeni nesne o değeri taşır, sentetik `0x1337` asla uydurulmaz (`SCO_BICIMI.md:88,174`). (e) AI kenar komşuluğu (`face_count=-1` ve `has_more`) motor anlamı kanıtlanmadan yeniden üretilmez, ham korunur (`SCO_BICIMI.md:112-116,175`). (f) Bilinmeyen negatif `ground_spec_no` iki kaynakta çelişir (1 bayt vs float); tanınmayan indeksli terrain ham/opak kalır, düzenlenmez (`SCO_BICIMI.md:154,264`).
5. **Küçük ama gerçek düzeltmeler:** `list_files` üst sınırı `api.ts:75-76` ve `dto.rs:62-70` yorumlarında "4000 giriş / derinlik 6" yazsa da gerçek sabitler `MAX_LIST_ENTRIES = 100_000`, `MAX_LIST_DEPTH = 16`'dır (`studio/src-tauri/src/platform.rs:10-11`); panel bugün `truncated` bayrağını hiç kontrol etmez (`sceneprop/index.tsx:62-75`). Sahne listesi `list_files` tavanına **bel bağlamaz**; kendi dar taramasını kullanır ve kısaltmayı açıkça gösterir. `flora_kinds` için `kit-meta/records/` altında UW kayıt şeması **yoktur** (27 dosya listesi; `scenes.toml`, `scene_props.toml`, `items.toml` var); bitki kütüphanesi Native/atlas kaynağından çözülmeyi dener, olmazsa açık kimlik girişine düşer (§4.5).
6. **HTTP / oyun dışı önizleme taklidi (§5.7):** 3B görüntüleyici hem Tauri masaüstünde hem tarayıcı/HTTP geliştirme modunda (`inTauri=false`) çalışan saf bir `ScenePreviewModel` bileşenidir; HTTP modunda proje dosyalarına erişilemez → paket içi sentetik salt-okur demo sahnesi gösterilir, tüm yazma düğmeleri kapalıdır. Oyun açmadan önizleme, konum/dönüşüm/yükseklik verisini SCO'dan birebir alır; ışık, gölgelendirici, doku karışımı, su dalgası, çimen/parçacık, AI yol bulması **taklittir**, oyunla birebir eşitlik iddia edilmez; nihai kanıt "Oyunda Dene" ve `docs/CHECKUP.md`'dir (`AGENTS.md` Kural 5).

---

## 1. Kaynaklar, çelişkiler ve doğrulanamayanlar

### 1.1 Kaynaklar

| Kaynak | Ne veriyor | Bu belgedeki kullanımı |
|---|---|---|
| `docs/bilgi/studio_tasarim/SCO_BICIMI.md` (S18) | v0/v2/v3/v4 alan alan biçim; gerçek dosya ölçümleri; oracle repack sonuçları; risk tablosu; C karar önerisi | Biçim, sürüm sınırları, yazıcı modeli, testler, oyun deneyi listesi |
| `docs/bilgi/studio_denetim/sahne.md` | Edit Mode 6 sekmesi, ölçülen 11 yetenek, `Sahne / Prop` panelinin gerçek durumu, özellik matrisi, ilk tasarım önerisi | Edit Mode davranışı/kısayol ölçüsü, eksik listesi; **S18 ile çelişen hücrelerde S18 geçerli** (§1.2) |
| `docs/bilgi/studio_denetim/genel_yapi.md` | 27 panel envanteri, `sceneprop` (`:71`), Harita & Sahne birleşmesi (`:148`), Creation Kit taban↔referans dersi (`:122`), profiller (`:189`) | Panel/yerleşim gerekçesi |
| `docs/bilgi/studio_tasarim/YERLESIM.md` (S02) | Harita Atölyesi çatısı, `map` params `{tab:"sahneler"}`, sağ inspector, profil "Harita", kısayol çakışma kuralı, dalga 4 | Yerleşim bağlayıcı sözleşmesi |
| `docs/bilgi/studio_tasarim/BRF_BICIMI.md` (S20) | BRF bölümleri, okuyucu eksikleri, biçim sınırları | Prop/model önizlemesinin bugünkü sınırı (§5.3) |
| `docs/acikkaynakarastirma/ozet_studio_varlik.md:149-158` | Sahne için aşamalı öneri; `three 0.187`, `monaco`, `dockview` yığını; lisans özeti `:159-163` | Aşamalı yol, yığın, lisans |
| `docs/acikkaynakarastirma/repolar/mab-tools.md` | Unlicense, dosya envanteri, riskler, maliyet | Oracle/lisans sınırı |
| Depo kodu (salt okuma) | `studio/src/panels/sceneprop/index.tsx`, `lib/panels.ts`, `api.ts`, `components/BrfMeshScene.tsx`, `lib/brfThree.ts`, `panels/map/MapTerrain3D.tsx`, `panels/play/index.tsx`, `panels/tables/index.tsx`, `store.tsx`; `studio/src-tauri/src/{lib,commands,platform,dto,workspace_tools}.rs`; `crates/uw_studio/src/brf.rs`; `crates/uw_cli/src/{core_build_scenes,core_build}.rs`; `kit-meta/records/{scenes,scene_props}.toml`; `examples/scene_new_j5/*` | Bugünkü durum, komut sözleşmesi, güvenlik desenleri |
| Yerel `mab-tools` klonu / `SceneObj.html` / `ScoTools` | S18'de okundu; bu oturumda **yeniden açılmadı** | Yalnız S18'in aktardığı biçim bilgisi referansı |

### 1.2 Çelişki ve uyum kararları

| # | Çelişki / gerilim | Karar (gerekçe) |
|---|---|---|
| 1 | `sahne.md` §6 Sahne Atölyesi'ni kendi başlıklı, sol "Kaynaklar" + orta + sağ "Sahne Nesneleri" üç sütunuyla ayrı bir panel gibi çizer (`sahne.md:197-239`). `YERLESIM.md` ayrı üst düzey nav açmaz; "Sahneler & Proplar" Harita Atölyesi içindedir ve sağ inspector ortaktır (`YERLESIM.md:174,194,450,662`). | **YERLESIM esas.** Atölye çatısı Harita; "Sahneler & Proplar" kaynak listesi (Sahneler/Proplar/`.sco`) sol sütun/çalışma yüzeyi olur. Bir sahne açılınca merkezde **Sahne belgesi** sekmesi açılır: sol dar "Kaynaklar" (kapatılabilir), orta mod çubuğu + 3B tuval, sağdaki **ortak inspector** bağlama duyarlı sağlayıcı olarak `[Nesneler] [Ekle] [Özellikler] [Teşhis]` sekmelerini gösterir (`YERLESIM.md:109`). Böylece ayrı nav yok, sahne deneyimi tam ekran üç sütun olarak korunur. |
| 2 | `sahne.md:247-248` renk katmanını "boş hücre `-1`, dolu float", `-7793` yükseltme ve `-12565` rengi birlikte "RLE float blokları" diye anar (`sahne.md:145,248`). S18 gerçek baytlarda renk hücresini **u32 little-endian** ölçtü ve üst bayt/kanal sırasını doğrulanamadı saydı (`SCO_BICIMI.md:145-146,155`). | **S18 esas.** Hücre türleri `ground_spec_no`'ya göre: `0..10 → u8`, `-7793 → f32`, `-12565 → u32 LE`; tanınmayan negatif spec → ham/opak, düzenleme kapalı. Renk fırçası ve renk önizleme yorumu, S18 oyun deneyi #5 geçene dek "deneysel/kanıt bekliyor" kapısı arkasındadır. |
| 3 | `sahne.md:200` yeni sahne sihirbazında "boş v4 SCO oluşturulsun mu?" önerir; S18 "boş/şablon SCO ancak açık kullanıcı eylemi + uyarı + oyun testiyle" der (`SCO_BICIMI.md:173-174,251`) ve ilk aşamada hiç yazmaz. | **S18 esas.** Dalga A'da "boş v4 oluştur" yoktur; kayıt var/dosya yoksa "İçe Al" ya da Edit Mode'da üretme yönlendirmesi vardır. "Boş v4 şablon" ancak dalga B yazıcısı + altın testler + CHECKUP oyun kabulünden sonra, açık "deneysel" onayıyla açılır; `unk=0` gibi sentetik değer uydurulmaz (`SCO_BICIMI.md:174`). |
| 4 | `YERLESIM.md` eski `sceneprop` panelini Harita içine taşır (`:174,194,469-471`), fakat bugünkü kodda kind hâlâ `sceneprop` (`panels.ts:191-202`) ve `TitleBar`/palet eski adı gösterir. | **Geçiş köprüsü:** Dalga A'da `sceneprop` kind'ı `map` + `{tab:"sahneler"}` hedefine yönlendirilir; eski bileşen parite dumanı geçene kadar koddan silinmez, yalnız hedef bileşen `panels/map` altında "Sahneler & Proplar" yüzeyini açar (`YERLESIM.md:654-662` ilkesi). Eski arama adı "Sahne / Prop" takma ad olarak kalır. |
| 5 | `api.ts:75-76` / `dto.rs:62-70` `list_files` tavanını "4000 giriş / derinlik 6" diye yorumlar; gerçek sabitler `100_000` / `16` (`platform.rs:10-11`). Ayrıca `sceneprop` `truncated`'ı yok sayar (`sceneprop/index.tsx:62-75`). | **Kod sabiti esas**, yorumlar bayat (yapım dalgasında düzeltilecek küçük bulgu; bu belge başka dosyaya yazmaz). Buna ek olarak Sahne Atölyesi kendi `scene_index` komutuyla yalnız sahne klasörlerini/uzantılarını tarar ve `truncated` bayrağını görünür kılar (§6.7). |
| 6 | `sahne.md` "v2–v4 normal açılır" derken (`sahne.md:309`) v3'te AI mesh'in bulunmadığını, v2'de `scale`in olmadığını ayrıca not eder (`:72-73,94`); S18 v3'te terrain/ AI'ın hiç gözlenmediğini ve v2'de terrainin nesnelerden hemen sonra geldiğini kesinleştirir (`SCO_BICIMI.md:68-73,161`). | **Sürüme duyarlı UI:** v2'de ölçek alanı salt-okur `(1,1,1)`; v3'te AI modu kapalı; v0 tümüyle salt-okur; v3'te tanınan terrain sihri varsa yalnız inceleme, düzenleme kapalı (`[DOĞRULANAMADI]` v3+terrain). |
| 7 | `SCO_BICIMI.md` ilk aşamada hiç yazma demez mi? Aslında der ki: "ilk aşama salt-okur inceleme/teşhis + Edit Mode köprüsü (sıfır format riski), güvenli yazıcı ondan sonra" (`:26-29,247-251`). `sahne.md` §6.5 kayıt akışını ilk günden yazıcı varmış gibi anlatır (`sahne.md:307-327`). | **S18 sırası esas:** Bu belgede kaydetme akışı (§6.9) dalga B'nin sözleşmesidir; dalga A'da `Kaydet` düğmesi yoktur, yerine "Salt okur — düzenleme yazıcı dalgasıyla açılır" bandı ve "Oyunda Dene (Edit Mode)" vardır. Ama veri modeli ve komut sözleşmesi baştan dalga B'ye göre tasarlanır ki sonradan kırılma olmasın. |
| 8 | `KARARNAMELER.md:354-355` "klasör dayatması yok": UW projesi `.uw` dosyalarını herhangi bir derinlikte tutabilir; fakat compiler `.sco` kaynağı için `assets/scenes/<id>.sco` bağını sabitler (`core_build_scenes.rs:17-19,48-75`). | **Uyum:** Derleyicinin mevcut `.sco` sözleşmesi değişmez (`assets/scenes/<id>.sco` → `SceneObj/scn_<id>.sco`); kayıt dosyasının `.uw` konumu serbesttir (Kayıt Atölyesi kanonik yolu bulur), `.sco` yazma hedefi bu sözleşmedeki tek yoldur. Sahneler & Proplar kayıtları `table_project_records` üzerinden her derinlikte bulur. |

### 1.3 Bu tasarımda doğrulanamayanlar (kesin sayılmaz)

1. **Motor görselleri/oyun içi davranış:** Edit Mode'un gerçek pencerede davranışı, `Ctrl+E` sonrası görsel sonuç, hava/ışık/su/çimen/AI yol bulması bu oturumda oyunda denenmedi. Studio önizlemesi taklittir; nihai kanıt oyun ve CHECKUP'tır (`AGENTS.md` Kural 5; `sahne.md:170`).
2. **Dönüş matrisi geleneği:** SCO 3×3 matrisi satır-öncelikli saklanır (`SCO_BICIMI.md:89`), ancak `X/Y/Z` Euler açılarının işaret/yön/çarpım sırası ve matrisin vektöre nasıl uygulandığı oyunda bu incelemede doğrulanmadı. Seçilen Euler geleneği tek modülde kapsüllenir ve CHECKUP deneyiyle doğrulanır (§4.4).
3. **Negatif ölçek/aynalama:** Gerçek veride 2.705 nesnede negatif bileşen var (`SCO_BICIMI.md:102`); Edit Mode belgesinde ayrı ayna komutu yoktur (`sahne.md:83`). Studio'nun negatif ölçek yazması/aynalama düğmeleri oyun kanıtına kadar kapalıdır (§4.4).
4. **`unk`, `has_more`, `face_count=-1`, `has_more` yanındaki ikinci int:** Motor anlamı belirsiz; yalnız ham korunur/okunur; yeniden üretilmez (`SCO_BICIMI.md:174-175,261-262`).
5. **Renk katmanı kanal/üst bayt düzeni; boş hücre varsayılanı:** `0x00RRGGBB` görünümü ve "boş hücre beyaz `0xFFFFFF`" birer **hipotezdir**; `mab_sco_repack.py` bu katmanda hatalıdır (`SCO_BICIMI.md:146,155,176`). Renk boyama yazımı CHECKUP #5'e bağlıdır (§6.5, §9.2).
6. **Terrain RLE "boş" değeri:** Elevation/doku için 0, renk için beyaz `0xFFFFFF` tahmini `SCO_BICIMI.md:129`'dan gelir; ham bayt korunur. Çöz→kodla bayt-aynı testi tüm gerçek katmanlarda geçmeden kirli katman yazımı açılmaz (§6.5).
7. **Eski `.sco`'yu Edit Mode'da kaydetmenin sonucu:** v0/v2/v3 dosyanın oyunda hangi sürüme yükseldiği ve v0'da diğer nesne tiplerinin kayıt düzeni bilinmiyor (`SCO_BICIMI.md:257-260`). Köprü yalnız yönlendirir, otomatik dönüştürmez.
8. **`sf_generate`/`random_scene` sahnelerinin `.sco` gerektirip gerektirmediği:** Derleyici istisna tanımıyor (`core_build_scenes.rs:23-27`); J-3 oyun kanıtı bekleniyor.
9. **Edit Mode'un yazdığı fiziksel yol:** Denetim `[Current Module]/SceneObj` altını söyler (`sahne.md:84,185`); bizim kurulu modül yolumuz Play panelindeki `dirname(exe)/Modules/<mod>/SceneObj/` türetmesidir (`play/index.tsx:489-511`). Kurulu modülün gerçekten oraya kurulduğu ve Edit Mode'un oraya yazdığı oyunda doğrulanacak; köprü hem kaynak hem kurulu yolu izler, hangisi değişirse gösterir (§6.10).
10. **Tarayıcı/HTTP modu:** `inTauri=false` iken panelin bugünkü davranışı yalnız "masaüstünde çalışır" notudur (`sceneprop/index.tsx:199-200`). HTTP modunda WebGL/three'ın akıcılığı, Tauri WebView2'de çoklu örnekli (InstancedMesh) çizim başarımı bu belgede ölçülmedi; `[DOĞRULANAMADI]`.
11. **Terrain code bit tablosu:** 15 alan adı `sahne.md:154,251` ve `mab-tools.md:23`'ten aktarılmıştır; yapımda bit kaydırmaları `SceneObj.html` (Public Domain) ve `mab_tools/terrain.html` (Unlicense) karşılaştırılarak birebir doğrulanmalıdır. Offline terrain üreticisinin doğruluğu oyun içi arazisiyle karşılaştırılmadan kesinleşmez.
12. **`flora_kinds` çözümü:** `atlas_table_entries("flora_kinds")` komutunun bu tabloyu döndürüp döndürmediği bu oturumda sınanmadı; dönmezse bitki kimliği yalnız açık sayısal girişle verilir (§4.5).
13. **Başka ajanların çalışma ağacı:** İnceleme sırasında `studio/src/lib/panels.ts`, `store.tsx`, `App.tsx`, `lib.rs` gibi dosyalarda commit edilmemiş değişiklikler vardı (`git status`); bu belge yalnız okunan satırlara dayanır, S01/S02/S03/S04 yapımları birleşince satır numaraları kayabilir.

---

## 2. Bugünkü durum (kanıt)

### 2.1 `Sahne / Prop` paneli — gerçekte yalnız kayıt listesi + `.sco` ad listesi

- Panel kaydı: kind `sceneprop`, başlık "Sahne / Prop", kategori `modding`, `rail: "overflow"`, `centerRank: 21` (`studio/src/lib/panels.ts:191-202`). Bugünkü bileşen `ScenePropPanel(_props: IDockviewPanelProps)` **`props` parametresini hiç kullanmaz** (`studio/src/panels/sceneprop/index.tsx:43`) — yani `openPanel(..., {params})` ile bağlam taşınamaz.
- Yükleme: `api.tableProjectRecords(workspace, "scene_props")`, `("scenes")` ve `api.listFiles(workspace)` paralel (`index.tsx:55-81`); `.sco` dosyaları `listing.entries` içinden `kind === "file" && ext === "sco"` süzülür (`:70-75`). `listing.truncated` **kontrol edilmez**.
- Sekmeler: "Proplar (n)", "Sahneler (n)", ".sco (n)" (`:145-177`). Kayıtlarda filtre yalnız `id` ve `mesh_name` alanında (`:102-111`); liste `.slice(0, 500)` ile kesilir ve "+N kayıt daha" yazar (`:254,308-312`).
- `.sco` sekmesi (`:207-243`): iki sütunlu tablo ("Dosya", "Yol"); satırda **seçim, tıklama, sürüm, boyut, nesne sayısı, sahne kaydı eşlemesi, 3B önizleme veya düzenleme yoktur**. Boş durumda "Sahne yerleşimleri Warband'ın ikili .sco dosyalarında saklanır." yazar (`:209-213`).
- Kayıt detayı (`:316-404`): düz "Alan | Tip | Değer" tablosu; "Tabloda Düzenle" düğmesi `openPanel("tables", { title: "Tablo Editörü" })` çağırır — **seçili tablo/kayıt aktarılmaz** (`:344-350`); `TablesPanel(props)` da `props`'u kullanmaz (`studio/src/panels/tables/index.tsx:133-191`). "Kodu Aç" ilgili `.uw` satırını açar (`index.tsx:132-138,351-357`) ve bugün çalışan bağlantıdır.
- Kayıt listesi 500 satırda kesildiği gibi mevcut Studio her panelde `listFiles` sonucunu ham listeler; sahne dosyası tek tek seçilemediği için `.sco` ile `new scene` kaydı arasında **hiçbir bağ yoktur**.
- Bugünkü `openPanel` `params` taşıyabiliyor: `OpenPanelOpts.params?: Record<string, unknown>` (`store.tsx:30`), mevcut panelde parametre güncelleme `panel.api.updateParameters` (`store.tsx:646-648`), yeni panel oluşturma `params: opts?.params ?? {}` (`store.tsx:712,745`). Yani `map` + params altyapısı hazırdır; `sceneId`/`propId` taşınabilir.

### 2.2 Tauri komutları, yazma güvenliği ve paylaşılan desenler

- `generate_handler!` listesi 61 komut içerir (`studio/src-tauri/src/lib.rs:55-120`): dosya (`list_files`, `read_text_file`, `write_text_file`, `create_dir`, `delete_entry`, `rename_entry`, …), derleme (`run_check`, `run_job`), oyun (`launch_exe`, `read_log_tail`), kayıt (`table_project_records`, `table_save_record_fields`, `project_records`, `save_record_text`), harita (`read_map_terrain`, `read_map_terrain_mesh`, `map_zones_*`, `map_upsert_party_uw`, `map_delete_party_uw`, `map_scaffold_location_asset`), BRF (`parse_brf_summary`, `parse_brf_mesh`), imaj (`convert_image_to_png_data_url`, `write_image_file`, …). **Sahne/`.sco` adına hiçbir komut yoktur** (ne `scene_read`, ne `scene_save`, ne `sco_*`).
- `list_files`: `walk` özyinelemeli; `SKIP_DIRS = [".git", "target", "node_modules", ".evrim"]` (`platform.rs:9`); giriş/deko tavanı `MAX_LIST_ENTRIES=100_000`, `MAX_LIST_DEPTH=16` (`platform.rs:10-11`, kullanım `commands.rs:232-332`). `truncated` bayrağı döner (`dto.rs:62-70`) ama `sceneprop` bunu göstermez.
- Yazma koruması: `path_is_in_kit` (herhangi bir yol parçası `Module_system 1.171` ise reddeder; `platform.rs:133-138`) ve `ensure_write_allowed` (kanonikleştirilmiş yol üzerinden symlink/junction dahil; `platform.rs:139-172`). **Atomik yazım deseni:** `write_file_atomically` aynı klasörde `create_new` ile tekil geçici dosya açar, `write_all` + `sync_all`, `std::fs::rename` ile hedefin üzerine taşır; hata olursa geçici dosyayı siler (`platform.rs:192-235`). `package_zip` ayrıca "önceki dosyayı yan ada taşı, yeni dosyayı içeri al, hata olursa geri koy" desenini kullanır (`workspace_tools.rs:471-496`). Kayıt yazımı `table_save_record_fields_inner` (`table_records.rs:953`; komut `workspace_tools.rs:544-564`) aday metni yeniden ayrıştırıp doğrular, TOCTOU ve atomik yazımla kaydeder (`sahne.md:129,155`; `YERLESIM.md:216`).
- Kayıt okuma: `table_project_records(root, table?)` → `table_records::table_project_records_inner` (`workspace_tools.rs:511-524`); şema alanları + etkin değer + kayıt doğrulaması döner. Yani `scenes`/`scene_props`/`items` kayıtları için tipli okuma zaten vardır.
- Atlas tablo erişimi: `api.atlasTableEntries(table, root?)` → Tauri `atlas_table_entries` (`studio/src/api.ts:399-400`; `workspace_tools.rs:1218,1362-1368`) Native/atlas tablosu girişlerini verir; `scene_props`/`items` için ek kaynak, `flora_kinds` için tek umut (sınanacak, §1.3-12).
- Oyun başlatma köprüsü: `api.launchExe(path, args, cwd)` → `launch_exe` yalnız mevcut bir çalıştırılabilir dosyayı (Windows'ta `.exe`) ayrık başlatır (`commands.rs:2211-2246`; `api.ts:351-354`). Play paneli exe yolunu `localStorage` anahtarı `"uw-play-exe"` ile saklar (`play/index.tsx:29,355,432-440`), modül adı varsayılanı `baseName(workspace)` (`:356`), otomatik `-mod <ad>` argümanı (`:450-454`), ön uçuşta `Modules/<mod>/module.ini` kontrolü (`:462-534`, özellikle `:498-511`), başlatma `:654-703` (`launchExe` çağrısı `:684`) ve alt ipucu "oyun içi Edit Mode (Ctrl+E) sahne düzenlemek içindir" (`:1523`). Play paneli **belirli bir sahneye doğrudan atlama** sunmaz; böyle bir argüman/akış bu incelemede doğrulanmadı.
- Kirli belge koruması: `registerGuard(guard)` (`store.tsx:195,403-406`); `tables` paneli `registerGuard`'ı içe alır (`tables/index.tsx:134`). Tab/ pencere kapanışı guard'ları store'da toplanır (`store.tsx:411,559`). Sahne belgesi aynı deseni kullanır.
- Çalışma alanı kipi: `store.workspaceMode` (`store.tsx:233,340,1020`) UW projesi / decompile / vb. ayrımı için mevcut; yazma yetkisi yalnız UW projesinde açılır.

### 2.3 Derleyici, kayıtlar ve örnek

- **Kayıt şeması:** `scenes.toml:5-74` (`table="scenes"`, `kind="scene"`, `id_prefix="scn_"`; alanlar sırasıyla `id`, `scene_flags` `flags:sf_` [indoors/force_skybox/generate/randomize/auto_entry_points/no_horses/muddy_water], `mesh_name` [asset mesh], `body_name`, `min_position`, `max_position`, `water_level` [`number_milli`], `terrain_code`, `passages` [`list:text`], `chest_troops` [`list:text`], opsiyonel `field_11` yalnız `random_scene` ailesi dış terrain için `process_scenes.py:20`). `scene_props.toml:5-38` (`scene_prop_flags` `flags:sokf_` + düşük bayrak `sokf_type_mask`, `mesh_name` asset, `physics_object_name`, `triggers` raw). `items.toml:7-9` (`table="items"`, `kind="item"`, `id_prefix="itm_"`). `kit-meta/records/` 27 dosyadır; **`flora_kinds.toml` yoktur** (dizin listesi, §1.2-5).
- **Derleyici `.sco`'yu ayrıştırmaz/yazmaz:** `core_build_scenes.rs:36-38` "compiler only copies the file (J-K2): it never parses a `.sco`, never writes one". Her `new scene <id> like <native>` kaydı için proje kaynağı `assets/scenes/<id>.sco`, hedef `SceneObj/scn_<id>.sco` (`:17-19,48-75`); id yalnız `a-z0-9_` ve `scn_` öneki yazılmaz (`:81-106`); aynı id iki kez olamaz (`:112-127`); kaynak yoksa hata + hiçbir şey kopyalanmaz (`:20-23`); hedefte aynı bayt `unchanged`, farklı bayt **hata** (üzerine yazmaz, `:170-240,199-212`); yazma `create_new` + `sync_all`, hata olursa sil (`:266-278`); hiçbir `new scene`'in adlandırmadığı `.sco`'lar kopyalanmaz, `unused` olarak raporlanır (`:28-30,245-260`); `sf_generate` istisnası henüz yok (`:23-27`). Çağrı `core_build.rs:2920-2931` (`apply_scenes`, `unused` uyarısı).
- **Kayıt yazımı:** `new/override scene` kayıtları `patch_record_entry` ile (`core_build.rs:2036`), `on scene_prop.*` tetikleyicileri `SCENE_PROP_TRIGGERS_FIELD = 4` alanına `AppendTriggers` ile (`core_build.rs:37-38,2154-2163`) kit çıktısına gider. Yani **kayıt yarısı (`.uw`) dilde/derleyicide vardır; dosya yarısı (`.sco`) yalnız bayt kopyasıdır**.
- **Örnek:** `examples/scene_new_j5/features/yard.uw:5-7` `new scene j5_yard like camp_scene { terrain_code = "0x0000000030015f2b000350d4000011a4000017ee000054af" }`; `examples/scene_new_j5/assets/scenes/j5_yard.sco` **gerçek SCO değildir**, düz metin test verisidir (`README.md:11-14`); J-3 oyun denemesi öncesi gerçek Edit Mode çıktısıyla değiştirilmelidir.

### 2.4 3B altyapısı ve BRF gerçekleri

- **Three.js** `^0.187.0` bağımlılığı vardır (`studio/package.json:25`), türler `@types/three` (`:32`). Ortak yükleyici `studio/src/lib/brfThree.ts:16-35`: `three` ve `OrbitControls` dinamik `import` ile tek uçuşta yüklenir; yalnız 3B açan panel indirir. `buildMesh(THREE, detail, flipUvV)` BRF mesh ayrıntısını `BufferGeometry`'ye çevirir: konum, normal, UV, köşe rengi (u32→RGBA), teğet (`brfThree.ts:66-120`).
- **`BrfMeshScene`** (Character paneli kullanır) statik çoklu mesh görüntüleyicisidir; iskelet/animasyon yoktur (`BrfMeshScene.tsx:1-9`), BRF Z-yukarı koordinatını `group.rotation.x = -Math.PI/2` ile three Y-yukarıya çevirir (`:80-83`). Işıklar: Hemisphere + Directional (`:75-78`), OrbitControls (`:71-73`).
- **`MapTerrain3D`** (Harita paneli) `loadThree` + `WebGLRenderer` + `OrbitControls` ile `map.txt` arazisini gösterir (`MapTerrain3D.tsx:16,125-163`); bu kampanya haritasıdır, `.sco` değildir.
- **Rust BRF okuyucu** `crates/uw_studio/src/brf.rs` saf, salt-okurdur (`:1-21`); `MAX_BRF_BYTES = 256 MB` (`:27`). Tauri DTO'su `parse_brf_summary` / `parse_brf_mesh` (`lib.rs:118-119`; `api.ts:535-541`) özet ve **tek mesh'in taban karesini** döndürür (`lib.rs:516-653` test tanığı: konum/UV/indeks/renk/teğet, `texture_path` `Textures/…` altında çözülür `:638-643`). BRF'nin tam fotoğrafı: `BRF_BICIMI.md` §12.1 (`:398-419`): deri grupları ve ek kareler yalnız sayılır, `body` yalnız adları, `skeleton`/`skeleton_anim` yalnız adları, `shader` yalnız ad+bayrak; `from_utf8_lossy`; **yazıcı yoktur**. Tam veri modeli/yazıcı S21/S22 işidir.
- **Sahneyle ilgisi olan sonuç:** Bugün BRF prop'ları temel kare (statik) olarak çizilebilir; iskeletli/animasyonlu prop, ek kareli (morph) prop, çarpışma gövdesi teşhisi ve tam malzeme/gölgelendirici önizlemesi BRF işleri tamamlanana kadar sınırlıdır/gösterilemez (§5.3).

### 2.5 Boşluk özeti

S18 §4 tablosu (`SCO_BICIMI.md:206-222`) ve `sahne.md` §4 matrisi (`sahne.md:137-157`): 11 Edit Mode yeteneğinin 10'u **Yok**, 11.'si (filtreli nesne listesi) yalnız **kayıt tanımı** düzeyinde **Yarım**; ek E1 (terrain code) yalnız metin alanı olarak **Yarım**; E2 (güvenli kayıt/yedek/undo/doğrulama) **Yok**. `.sco` okuyucu ve yazıcı yoktur; Studio'da sahne nesnesi kavramı, 3B sahne görünümü, seçim/tutama taşıma ve özellik paneli yoktur.

---

## 3. Bilgi mimarisi, panel(ler), akış

### 3.1 Atölye çatısı ve belge modeli

| Yüzey | Kimlik / tür | İçerik | Kaynak / geçiş |
|---|---|---|---|
| **Harita Atölyesi** | `map` (mevcut kind) | Üstte iki sekme: `[Arazi & Yerleşim]` (mevcut `map`) ve `[Sahneler & Proplar]` (eski `sceneprop`) | `YERLESIM.md:174,194,449,662` |
| **Sahneler & Proplar** çalışma yüzeyi | `map` params `{tab:"sahneler", sceneId?, propId?}` | Sol **Kaynaklar** (Sahneler / Proplar / `.sco` Dosyaları + sahipsiz grup); orta: seçili sahne/prop **Kayıt Özeti** + `[Sahneyi Aç] [Oyunda Dene] [Kayıt Atölyesinde Aç] [Kodu Aç]`; sağ inspector: **Kayıt Özeti** | `YERLESIM.md:433-451`; `sahne.md:200-204` |
| **Sahne belgesi** | Aynı atölye içinde merkez sekme; dockview panel params `{sceneId, docId?}` (öneri) | Sol dar **Kaynaklar** (katlanabilir) + orta **mod çubuğu + 3B tuval** + sağ ortak **Inspector** (`[Nesneler] [Ekle] [Özellikler] [Teşhis]`) + alt **sahne durum şeridi** | `sahne.md` §6'nın YERLESIM'e uyarlanmış hali |
| **Eski `sceneprop`** | `kind: "sceneprop"` (geçiş) | Açılışta `map` + `{tab:"sahneler"}` hedefine yönlendirilir; eski arama adı "Sahne / Prop" takma ad kalır | `YERLESIM.md:174,469-471`; `panels.ts:191-202` |
| **Ortak sağ Inspector** | `YERLESIM.md:109` bağlama duyarlı bölge | Sahne bağlamı seçiliyken dört sağlayıcı sekmesi: **Nesneler** (filtreli sahne nesneleri) · **Ekle** (kütüphane) · **Özellikler** (seçili nesne/çoklu seçim) · **Teşhis** (doğrulayıcı + AI/zemin bulguları). Kayıt özeti açıkken **Kayıt Özeti** | `YERLESIM.md:109,450` |
| **Durum çubuğu** | Global `StatusBar` + sahne belgesinin kendi ince alt şeridi | Sahne id + `.sco` yolu + sürüm; dünya boyutu `size_x × size_y`, katman sayısı; AI mesh sayaçları; seçim sayısı; imleç dünyası `(X,Y,Z)` ve zemin yüksekliği; kirli göstergesi `●`; doğrulama sonucu; `Kaydet`/`Derle`/`Oyunda Dene` düğmeleri (durum şeridinin sağ ucunda) | `sahne.md:204` |

**Belge modeli ve sınırlar:**

- Aynı anda birden çok sahne belgesi açılabilir (diğer dockview panelleri gibi). **Tek yazıcı kilidi:** aynı kanonik `.sco` yolu (küçük/büyük harf duyarsız, `\`/`/` normalize) için ikinci kez açma isteği gelirse mevcut belge öne getirilir; ikinci eşzamanlı düzenleme oturumu açılmaz (çakışma kaynağı CLI'da tek yerdir). Farklı sahneler paralel açık olabilir; bellek sınırı için oturum başına en büyük dosya boyutu sınırı ve toplam oturum bütçesi (§6.6).
- **UW projesi vs diğer çalışma alanları:** `workspaceMode` UW projesi ise tam düzenleme (dalga B sonrası) açılır. Decompile/compiled veya salt-okur klasörde panel yalnız **inceleme + 3B önizleme** sunar; `Kaydet`/düzenleme düğmeleri kapalıdır ve üstte "Salt okur çalışma alanı" bandı görünür. `.sco` dosyası `assets/scenes/` dışında ise ("sahipsiz") açılabilir ama yazma kapalıdır; açık "Projeye Al" eylemiyle `assets/scenes/<id>.sco` kopyası alınır (§6.9).
- **Kayıt ↔ dosya eşlemesi:** Kayıt listesi `table_project_records(workspace, "scenes")`'ten gelir (tüm `.uw` derinliklerinde); dosya yolu kuralı `assets/scenes/<id>.sco` (`core_build_scenes.rs:68-70`). Her satır için durum: `kayıt var / dosya var` (sürüm + nesne + AI/terrain özeti), `kayıt var / dosya yok` ("kayıt var, dosya yok — derleme hata verir; İçe Al / Edit Mode'da oluştur"), `dosya var / kayıt yok` ("sahipsiz — derleme bu dosyayı kopyalamaz, `unused` uyarısı verir"), `override scene` kaydı varsa "override (dosya projede yoksa Native'den okunur; proje kaynağı eklenene kadar düzenlenemez)".
- **`override scene` inceltmesi:** `override scene` yalnız kayıt alanlarını değiştirir; `.sco` gerektirmez ve projede `assets/scenes/<id>.sco` yoksa derleyici kopyalama yapmaz (`core_build_scenes.rs` yalnız `new_records`'taki `new scene` id'lerine bakar `:112-115`). Bu yüzden `override scene` satırında `[.sco İçe Al]` isteğe bağlıdır; düzenleme dosya yokken kapalıdır.

### 3.2 ASCII ekran krokileri

**Kroki 1 — Masaüstü geniş düzen (Sahne belgesi açık, "Nesneler" modu):**

```text
+----------------------------------------------------------------------------------------------------------+
| TitleBar: [Logo] Dosya Kod Mod Gorunum Calistir Ayarlar Yardim      [Kontrol][Derle][Decompile]          |
+----+---------------+-------------------------------------------------------------------------------------+---------------+
| A  | BIRINCIL KENAR| MERKEZ: Harita Atolyesi   [Arazi & Yerlesim] [* Sahneler & Proplar]              | INSPECTOR     |
| K  | CUBUGU        | +---------------------------------------------------------------------------------+ | [Nesneler][Ekle]|
| T  | [Dosyalar]    | | Sahneler (3) | Proplar (41) | .sco (5)   [Ara: ........]     [Yenile]   [!] kisa | | [Ozellikler][Teshis] |
| I  |               | +-------------------------+-------------------------------------------------------+ | +-----------+ |
| V  | v features    | | KAYNAKLAR               |  [Nesneler][Zemin Dokusu][Zemin Rengi][Zemin Yuks.]  | | | SAHNE     | |
| I  | v assets      | | [Sahneler][Proplar]     |  [AI Mesh][Hava]                 [Sahne Ayarlari]     | | | NESNELERI | |
| T  |   scenes/     | | [.sco]                  |  Arac: [Sec][Tasi G][Dondur X/Y/Z][Olcek B][Ekle Spc] | | | [Ara:....]| |
| E  |               | | +---------------------+ |  [Gizmo: Tasi|Dondur|Olcek]  [Persp][+X][-X][+Y][-Y][+Z] | | | [Tumu][Prop]| |
| 44 |               | | | Ara: j5             | |                                                       | | | [Entry][Item]| |
| px |               | | | > j5_yard   new     | |        3B VIEWPORT (Three.js / WebGL)                 | | | [Flora][Pass]| |
|    |               | | |   .sco v4 · 12 nesne| |                                                       | | | +---------+ | |
|    |               | | |   AI 4/4/1 · 3 kat. | |   * secili prop (turuncu kontur + XYZ gizmo)          | | | | ad      | | |
|    |               | | |   o ev_scene  overr.| |   ~~ zemin: yukseklik + doku + renk katmanlari         | | | | tur var1| | |
|    |               | | |   ! test_saha yok   | |   --- AI mesh (yesil yuz / beyaz kenar / mavi kose)   | | | | Pos XYZ | | |
|    |               | | |                     | |                                                       | | | +---------+ | |
|    |               | | | (sanal liste,       | |   kamera: WASD + C/E, LMB don, MMB kaydir, teker      | | | [Kopyala]   | |
|    |               | | |  filtreli)          | |   imlec: (12.4, -8.0, 1.2) · zemin z=1.18 · 60 FPS    | | | [Sil]       | |
|    |               | | +---------------------+ |                                                       | | | [Kopya]     | |
|    |               | | PROPLAR / KISA       | +-------------------------------------------------------+ | | [Kaynaga Git]| |
|    |               | | > spr_camp_tent      |  [<] [>] j5_yard · assets/scenes/j5_yard.sco (v4)  ●  [Kaydet] | | | [Sifirla]   | |
|    |               | |   mesh: tent_a       |  [Derle] [Oyunda Dene (Edit Mode)]  [Geri Al] [Yinele]  | | | Secili: 1   | |
|    |               | +----------------------+------------------------------------------------------------+ | +-----------+ |
|    |               |                                                                                     | | [> Ekle]  | |
+----+---------------+-------------------------------------------------------------------------------------+---------------+
| StatusBar: proje | Kontrol: temiz | Build | ...                                     | Harita profili | TR  |
+----------------------------------------------------------------------------------------------------------+
```

Not: Sağdaki `[Nesneler]/[Ekle]/[Özellikler]/[Teşhis]` ortak inspector'ın sahne bağlamı sağlayıcılarıdır (`YERLESIM.md:109`). Sol "Kaynaklar" birincil kenar çubuğundaki Dosyalar'ın kopyası değildir; yalnız sahne/prop/`.sco` kaynaklarını listeler ve daraltılabilir.

**Kroki 2 — Dar / ikinci ekran (≤1100 px):**

```text
+----------------------------------------------------------------------+
| [Sahne: j5_yard  ●]  [Kaynaklar ▸]  [Nesneler|Zemin|AI|Hava ▾]      |
+----------------------------------------------------------------------+
|                                                                      |
|                  3B VIEWPORT (tam genişlik)                          |
|         * secili prop + gizmo     --- AI mesh      ~~ zemin          |
|                                                                      |
|  [Gizmo: Tasi|Dondur|Olcek]  [Persp][+X][-X][+Y][-Y]   [Inspector ▸] |
+----------------------------------------------------------------------+
| j5_yard · v4 · 100x100 · 3 kat. · AI 4/4/1 · (12.4,-8.0,1.2) · ● [Kaydet] |
+----------------------------------------------------------------------+
```

- Sol "Kaynaklar" 30 px raya iner (dokununca çekmece); sağ inspector tek çekmece olur (sekme başlıkları çekmecede); mod çubuğu yatay kaydırılır (ok düğmeleri); durum şeridi tek satıra kısalır. Kısayollar aynıdır.

**Kroki 3 — v0 / bozuk / desteklenmeyen dosya (salt-okur inceleme):**

```text
+----------------------------------------------------------------------------------------------------------+
| Sahne: scn_conversation_scene  ·  SceneObj/scn_conversation_scene.sco  (v0 — eski, sihirsiz)              |
+----------------------------------------------------------------------------------------------------------+
| [!] Bu eski biçimde (magic yok, 68 baytlık kayıt, ölçek/etiket/AI yok) düzenleme kapalıdır.              |
|     Doğru biçime geçmek için: [Oyunda Dene (Edit Mode)] → launcher'da "Allow Edit mode" → sahneye gir →   |
|     Ctrl+E → değiştir → çıkarken kaydet. Studio yeni dosyayı içe alırken eskiyi yedekler. [Kılavuzu Aç]    |
+----------------------+-----------------------------------------------------------------------------------+|
| KAYNAKLAR            |  [Nesneler][Zemin][AI][Hava]  (tumu pasif)     |  INSPECTOR: [Nesneler][Teshis]     ||
| > conversation_scene |  +-------------------------------------------+  |  v0 · 32 nesne (hepsi Entry)       ||
|   .sco v0 · 32 nesne |  | 3B onizleme (isaretci glifleri; zemin yok)|  |  [ ] Duzenlemeye izin ver (kapali) ||
|                      |  | Entry 1..32 isaretleri                    |  |  Teshis: "SCO v0: prop/item/flora/  ||
|                      |  +-------------------------------------------+  |  passage ornegi yok: [DOGRULANAMADI]"||
+----------------------+-----------------------------------------------------------------------------------+|
```

**Kroki 4 — Kaydetme çakışması / doğrulama diyaloğu (dalga B):**

```text
+---------------------------- Kaydet: assets/scenes/j5_yard.sco ----------------------------+
| Disk değişti: açılışta sha256 3f2a…, şimdi 9c11… (başka editör / Edit Mode / başka araç). |
| Seçenekler: [İçe Al (diskteki kopyayı aç)] [Benimkini yedekleyip üzerine yaz] [İptal]     |
|                              (varsayılan: İptal)                                          |
+-------------------------------------------------------------------------------------------+
| Doğrulama: 0 hata · 2 uyarı (uyarılar: spr_x id=0; bilinmeyen negatif katman -999)        |
| [Uyarılara Git] [Yine de Kaydet (yedekli)] [Vazgeç]                                       |
+-------------------------------------------------------------------------------------------+
```

### 3.3 Durum çubuğu ve gösterge dili

- **Belge başlığı:** `Sahne: <id>` + kirli `●` (kaydedilmemiş) / `✓` (kaydedildi) / `salt okur`.
- **Üst şerit (durum):** sahne id, göreli `.sco` yolu, sürüm (`v0/v2/v3/v4/SCO değil/bozuk`), dosya boyutu. Sağ uçta birincil eylemler: `Kaydet` (dalga B'den itibaren; dalga A'da yok), `Derle` (mevcut `runBuild` / `Ctrl+Shift+B` ile aynı iş; `store.tsx`), `Oyunda Dene (Edit Mode)` (köprü, §6.10).
- **Alt şerit:** seçim sayısı/tür dağılımı, imlecin dünya koordinatı `(x,y,z)` ve altındaki zemin yüksekliği, AI mesh `köşe/kenar/yüz`, doğrulama `hata/uyarı` rozeti (tıkla → Teşhis), FPS (yalnız geliştirici bayrağı), mod etkinse fırça değerleri. **Dil sade Türkçe**, sayılar `tr-TR` biçimli; teknik adlar (SCO, v4, AI mesh, `.sco` yolu) mono yazıda kalır.
- **Salt okur / kapalı gerekçesi:** Her kapalı düğme/düzen alanı yanında bir cümlelik nedeni gösterir ("v2'de ölçek alanı yok", "AI mesh bu dosyada yok (v3)", "zemin rengi yazımı oyun kanıtı bekliyor", "salt okur çalışma alanı", "bilinmeyen negatif katman ham/opak"). Sessizce pasif bırakma yoktur.

### 3.4 Açma, kapama, koruyucu, otomatik taslak

- **Açma:** Kaynaklar listesinde satıra tık/Enter → `scene_open` çağrısı (mevcut oturum varsa öne getir); dosya yoksa "İçe Al" eylemi; okunamayan/bozuk dosyada `scene_open` yine de teşhis DTO'su döndürür (düzenleme kapalı). Panel kapanınca/çalışma alanı değişince oturumlar `scene_close` ile bırakılır; kaydedilmemiş değişiklik varsa `registerGuard` devreye girer (`store.tsx:195,403-406`; `tables/index.tsx:134` deseni).
- **Koruyucu:** `ExitGuard` üç yerde çalışır: sekme kapatma, çalışma alanı/klasör değiştirme, pencere/`Alt+F4` kapanışı (store mevcut davranışı `store.tsx:559-568`). Mesaj: "`j5_yard` sahnesinde 4 kaydedilmemiş değişiklik var — [Kaydet] [Taslağı At] [İptal]". Kaydet başarısızsa kapatma engellenir; kullanıcı açıkça "Taslağı At" derse uyarı bir kez daha sorulur.
- **Otomatik taslak (çöküş kurtarma):** Dalga B'de, son değişiklikten itibaren belirli aralıkta (ör. 20 sn veya 25 komut) oturumun **geçerli yazıcı çıktısı** (ham bölüm korumalı, aynı güvenli yazıcı) uygulama verisi klasöründeki (çalışma alanı dışı; ör. Tauri uygulama veri dizininde `scene-drafts/<çalışma-alanı-özeti>/<id>.sco` + `.json` üst veri: kaynak sha256, taban sürüm, zaman) bir taslak dosyasına atomik yazılır. Kaynak `.sco`'ya asla otomatik yazılmaz. Açılışta kaynak sha256'dan farklı ve taslak daha yeni ise "Kaydedilmemiş taslak bulundu — [Geri Yükle] [At]"; taslak bozuksa/ayrıştırılamazsa kullanıcıya söylenir ve yok sayılır. Dalga A'da taslak yoktur (değişiklik de yoktur).

---

## 4. Modlar, araç çubuğu, kısayollar, seçim ve düzenleme kuralları

### 4.1 Modlar ve yazma kapıları

Edit Mode'un altı sekmesi birebir mod olur (`sahne.md:64-73`); her modun "ne yazar" sütunu S18 sürüm/risk kurallarıyla kapılıdır.

| Mod | Alt araçlar / ayarlar | Ne yazar (hedef) | Sürüm / kapı durumu | Edit Mode dayanağı |
|---|---|---|---|---|
| **Nesneler** (varsayılan) | Seçim (sağ tık / `Ctrl`+sağ tık / kutu seçimi), taşıma `G` (X/Y) + `T` (Z) / gizmo, döndürme `X/Y/Z`, `U`, `R`, ölçek `B`, `B+X/Y/Z`, `Alt+B`, `Ctrl+D` kopyala, `Delete`; Ekle modu (`Space`), sağ tıkla yerleştir; **Randomize Rotation / Randomize Scale** aralık + tohum; "Yüzeye oturt"; "Aynala X/Y/Z" *(kapılı)*; Varyasyon 1/2 | `mission_objects`: `type`, `id`, `unk` (korunur), matris, `pos`, `tag`, `variation_1/2`, `scale` | **Dalga A:** salt okur. **Dalga B:** v2/v3/v4'te düzenleme; v2'de `scale` alanı yok, `variation_2` var; v3'te `scale` var; v0 salt okur. Aynala/negatif ölçek CHECKUP'a bağlı | `sahne.md:75-79`; `SCO_BICIMI.md:84-102` |
| **Zemin Dokusu** | Katman seçici (SCO'daki mevcut katmanlar: ham ad + `ground_spec_no`), fırça `Yarıçap`, `Ağırlık` (opaklık), `Sertlik`; önizleme halkası; sol/sağ tık boya *(şemaya göre)*; katman görünürlüğü; "yalnız bu katman"; yeni katman ekleme *(kapılı)* | Pozitif spec (0..10) katmanının `u8` hücreleri; RLE yeniden kodlanır | **Dalga A:** salt okur. **Dalga C (P1):** yalnız mevcut katmanlar; yeni katman HAYIR (oyun kanıtı + ground listesi gerekir). Bilinmeyen negatif spec olan dosyada katman düzenlemesi kapalı | Edit Mode `Ground Texture Paint` (`sahne.md:68,143`) |
| **Zemin Rengi** | Renk seçici, `Yarıçap`, `Ağırlık`, `Sertlik`; boya; "düz renk doldur (tüm zemin)" *(kapılı)* | `ground_spec_no = -12565` katmanı; hücreler 4 baytlık LE `u32` (ham bit korunur; yeni değer paketleme hipotezi) | **Dalga A:** salt okur. **Dalga C (P1) — kapılı:** renk hücresi paketleme/kanal sırası `[DOĞRULANAMADI]`; yazım ancak CHECKUP #5 (kendi yazıcımızın yeniden paketlediği renkler oyunda aynı) sonrası açılır. O zamana kadar katman hex/istatistik olarak incelenir, 3B'de varsayımsal tint ile soluk gösterilir | Edit Mode `Ground Color Paint` (`sahne.md:69,145`); düzeltme: `SCO_BICIMI.md:145-146,155` |
| **Zemin Yükselt** | Alt mod: `Yukarı` / `Aşağı` / `Düzle (Smooth)` / `Seviye (Level)`; `Yarıçap`, `Ağırlık`, `Sertlik`; hedef seviye; "tüm nesneleri zemine oturt" (nesne konumlarını günceller, ayrı komut); heightmap içe/dışa (P2, kapılı) | `ground_spec_no = -7793` `f32` hücreleri; RLE yeniden kodlanır; "nesneleri oturt" `mission_objects.pos[z]` | **Dalga A:** salt okur. **Dalga C (P1):** katman varsa; yoksa düğme kapalı ("bu sahnede yükseklik katmanı yok; Edit Mode'da dış mekânda yükseltme oluşturup kaydedin"). Oyun içi arazi üreticisiyle eşleşme `[DOĞRULANAMADI]` | Edit Mode `Ground Elevate` (`sahne.md:71,144`) |
| **AI Mesh** | Alt mod `1 Vertex` / `2 Edge` / `3 Face`; seçim (tık / `Ctrl` / kutu), taşıma `G`/`T`/sayısal; `Create Face`, `Create AI Mesh` (yalnız dış mekân), `Weld`, `Connect`, `Fill`, `Subdivide`, `Remove`, `Delete`; teşhis katmanları; OBJ içe/dışa (P2, kapılı) | v4 `ai_mesh` bölümü: köşe konumları; topoloji değişince kenar/yüz kodlaması | **Dalga A:** salt okur + teşhis. **Dalga C:** (a) P1 önce **yalnız köşe koordinatı taşıma**: kenar/yüz/komşuluk/`has_more` baytları ham kalır, yalnız köşe float'ları değişir; (b) topoloji işlemleri **kapılı** — iki kenar kodlaması ve `has_more`/`fc=-1` motor anlamı `[DOĞRULANAMADI]`; kanonik kodlayıcı + altın + CHECKUP oyun testi sonrası açılır. İç mekânda `Create AI Mesh` kapalı | Edit Mode `Edit AI Mesh` (`sahne.md:70,150`); `SCO_BICIMI.md:104-116,175` |
| **Hava** | Ön ayar (açık/yağmur/kar/sis/fırtına…), yoğunluk, rüzgâr, gün saati/ışık, "sıfırla"; **kalıcılık notu**: "Hava `.sco`'ya yazılmaz; kalıcı olması için mission template kodu gerekir." İsteğe bağlı "mission template kaydına hava kodu ekle" sihirbazı (yalnız açık kullanıcı eylemiyle; Kayıt Atölyesi kanonik yazımı) | **SCO'ya hiçbir şey yazmaz** (yalnız görsel önizleme); sihirbaz seçilirse `.uw` mission_template kaydına yazar | Dalga A'da önizleme (görsel) açılabilir; sihirbaz P2 | Edit Mode `Edit Weather` (`sahne.md:73,151`) |
| **Sahne Ayarları / Terrain Code** *(modal, mod değil)* | 48 hex terrain code çözümleme/üretme formu (`seed_1`, `seed_2`, `deep_water`, `seed_3`, `size_x`, `size_y`, `shade_occluded`, `place_river`, `valley`, `hill_height`, `ruggedness`, `vegetation`, `region_type`, `region_detail`, `disable_grass` — bit kaydırmaları yapımda `SceneObj.html` ile birebir doğrulanacak `[DOĞRULANAMADI]`); hex alanı çift yönlü; "temel araziyi yenile" önizlemesi (offline üretici, P2); `scene_flags`, `mesh_name`, `body_name`, `min_position`, `max_position`, `water_level`, `passages`, `chest_troops`, ileri düzey `field_11` | **SCO değil**, `new/override scene` kayıt dosyası (`.uw`) — Kayıt Atölyesi kanonik alan kaydı (`table_save_record_fields`) | Dalga A: bit çözümleyici + okuma; yazma Kayıt Atölyesi'nin kanonik yoluyla (P1); offline arazi üretimi P2 | `sahne.md:154,251`; `scenes.toml:9-74` |

**Düzenleme kuralları (tüm modlar):**

1. Her mod yalnız kendi bölümünü kirletir: Nesneler → `mission_objects`; Zemin fırçaları → terrain'in ilgili katmanı; AI → `ai_mesh`; Hava → hiçbiri. Dokunulmayan bölüm/katman **orijinal baytıyla** taşınır (§6.4).
2. Bir işlem undo yığınına tek komut girer: sürükleme/gizmo oturumu bırakılınca bir komut; fırça darbesi (bas-bırak) bir komut; çoklu seçimde taşı/döndür/ölçek/sil tek komut; rastgele üretim tek komut (tohum ve aralıklar komut kaydında saklanır, SCO'ya yazılmaz).
3. Sayısal alanlar anında değil `Enter`/odak kaybında uygulanır; geçersiz sayı (NaN/sonsuz/ayrıştırılamaz) kırmızı sınırla reddedilir, model değişmez. Ayrıntılı alan/aralık denetimi §4.4, §6.11.
4. `Esc`: sürüklemeyi iptal et (değişikliği geri al), fırçayı bırak, seçimi temizle (sırasıyla bağlama göre: önce etkin işlem, sonra seçim), modalı kapat. Metin girişindeyken `Esc` yalnız odağı bırakır.
5. Kullanıcı dosya sürümünde olmayan alanı görmez/düzenleyemez: v2'de Scale satırları `1.0000` salt-okur; v3'te AI sekmesi "v3'te AI mesh bölümü yoktur" der; v0'da tüm modlar salt-okur bilgi amaçlıdır.

### 4.2 Araç çubuğu ve bağlamsal seçenekler

```text
+--------------------------------------------------------------------------------------------------------+
| [Nesneler] [Zemin Dokusu] [Zemin Rengi] [Zemin Yuk.] [AI Mesh] [Hava]           [Sahne Ayarlari]      |
+--------------------------------------------------------------------------------------------------------+
| Baslamis arac: [Sec v] [Tasi G] [Dondur X/Y/Z] [Olcek B] [Ekle: Space]    [Gizmo: Tasi|Dondur|Olcek]  |
| Izgara: [x]  Yapistir: [ ] 0.25   [ ] Rastgele buyuk harf?   Kamera: [Persp][+X][-X][+Y][-Y][+Z][F]   |
+--------------------------------------------------------------------------------------------------------+
```

- **Üst mod çubuğu** her zaman görünür; etkin mod vurgulu (Studio `uw-pill active` dili). Sağ uçta `Sahne Ayarları` modal düğmesi.
- **İkincil bağlamsal çubuk** moda göre değişir: Nesneler'de araç/gizmo/ızgara; Zemin modlarında `Yarıçap [----o---]`, `Ağırlık [--o-----]`, `Sertlik [-----o--]`, katman seçici (doku), renk seçici (renk), alt mod (yükselt), "yalnız bu katmanı göster"; AI'da `1/2/3` alt mod düğmeleri ve topoloji düğmeleri (kapalıysa neden ipucuyla).
- **Tuval üstü kısa düğmeler:** sol üstte etkin aracın küçük ipucu (ör. "Sağ tık: seç · Ctrl+sağ tık: çoklu · Boş zemin: bırak"); sağ üstte kamera açıları `Persp`, `+X`, `-X`, `+Y`, `-Y`, `+Z` (üstten), `-Z` (alttan), `H` gizle, `Oyunda Dene`. Alt sağda 3B ölçek çubuğu/ızgara anahtarı `Tab`.
- **Durum şeridi düğmeleri** (sahne belgesi): `Kaydet` (dalga B+; `Ctrl+S`; kirliyken birincil renk), `Derle` (mevcut derleme işini çağırır; `Ctrl+Shift+B` ile aynı), `Oyunda Dene` (köprü; `Ctrl+E` değil! `Ctrl+E` oyun içi Edit Mode'dur; Studio'da `Ctrl+Alt+O` gibi çakışmasız bir kısayol önerilir, §4.3), `Geri Al` / `Yinele` düğmeleri + adlar (`tooltip`: "Taşımayı geri al (3 nesne)").

### 4.3 Kısayollar (Edit Mode uyumlu varsayılan + Studio eklemeleri)

"Kaynak": **EM** = Edit Mode belgeleri (`sahne.md:68-84,255-294`), **S** = Studio eklemesi/kararı. Varsayılan şema **"Edit Mode uyumlu"**; ayarlardan "Modern" şemaya geçilebilir (yalnız fare atamaları değişir: sol tık seçer, sağ tık sürükleme yörünge döndürür; klavye aynı). Kısayollar S04 `keybindings.ts`/komut kaydı altyapısıyla kullanıcıya açılabilir olacak şekilde komut kimlikleriyle (`scene.mode.objects`, `scene.tool.move` …) tasarlanır (`YERLESIM.md:633-638`).

| Kısayol | Mod / bağlam | İşlev | Kaynak |
|---|---|---|---|
| Sol tık basılı + sürükle | Tuval (EM şeması) | Kamerayı döndür (yörünge) | EM |
| Orta tuş sürükle | Tuval | Kamerayı kaydır (pan) | S |
| Tekerlek | Tuval | Kamera yakınlaştır/uzaklaştır (mesafeye göre hızlı) | S |
| `W,A,S,D` | Tuval (odakta) | Kamerayı yatay gezdir | EM |
| `C` / `E` | Tuval | Kamera alçal / yüksel | EM |
| `Ctrl` + hareket tuşu | Tuval | Hızlı hareket | EM |
| `H` | Tuval | Arayüz/parlamaları gizle (temiz ekran görüntüsü); tekrar `H` geri getir | EM |
| Sağ tık | Nesneler | Nesne seç (boş zemine: seçimi bırak) | EM |
| `Ctrl` + sağ tık | Nesneler | Çoklu seçime ekle/çıkar | EM |
| `Shift` + sol tık basılı sürükle | Nesneler (S) | Kutuyla seçim (görünür nesneler) | S |
| Sağ tık / sağ tık basılı + sürükle | Zemin Dokusu/Rengi/Yükselt | Fırçayı uygula (boya / yükselt); sürükleme tek komut | EM |
| `Alt` + orta tık | Zemin modları (S) | Fırça etkisini sıfırla / bu darbeyi iptal (Edit Mode'un "orta tuş temizle" anlamı belirsizdir; §çakışma) | S (EM belirsiz) |
| Sağ tık | Ekle modu | Seçili kütüphane nesnesini imleçteki yüzeye/zemine koy | EM |
| `Space` | Nesneler | Ekle modunu aç/kapa | EM |
| Listede çift tık / `F` | Nesneler | Seçili nesneye kamerayı odakla (`F` imleç altındaki zemine/seçime) | EM / S |
| `G` | Nesneler | Yatay düzlemde (X/Y) taşıma kipini aç (gizmo + sayısal) | EM |
| `T` | Nesneler | Yukarı/aşağı (Z) taşıma | EM |
| `X` / `Y` / `Z` | Nesneler | İlgili eksen etrafında döndürme | EM |
| `U` | Nesneler | Dünya "yukarı" ekseni etrafında döndürme | EM |
| `R` | Nesneler | Dönüşü sıfırla (matris = birim) | EM |
| `B`, `B`+`X/Y/Z` | Nesneler | Ölçekle / eksenel ölçekle | EM |
| `Alt+B` | Nesneler | Ölçeği sıfırla `(1,1,1)` | EM |
| `Delete` | Nesneler / AI Mesh | Seçili nesneleri/öğeleri sil (onay diyaloğu veya `Shift` ile atla; P0: onaylı) | EM |
| `1` / `2` / `3` | AI Mesh | Vertex / Edge / Face alt modu | EM |
| `Ctrl+Z` / `Ctrl+Y` veya `Ctrl+Shift+Z` | Sahne belgesi | Geri al / yinele (metin alanında yerel geri al önceliklidir) | S |
| `Ctrl+S` | Sahne belgesi | Kaydet (doğrula → yedek → atomik yaz) | S |
| `Ctrl+D` | Nesneler | Seçiliyi yerinde klonla + taşıma kipine geç | S |
| `Tab` | Tuval | Izgara / yardımcı katmanlar (sınır, su, AI) aç-kapa | S |
| `Esc` | Tuval / modal | Etkin işlemi iptal → seçimi bırak → modal kapat | S |
| `Ctrl+F` | Sahne belgesi | Inspector "Nesneler" filtresine odaklan | S |
| `Ctrl+Alt+O` *(öneri)* | Sahne belgesi | "Oyunda Dene (Edit Mode)" köprüsünü çalıştır | S |

**Çakışma çözümleri (bilinçli kararlar):**

1. **Orta tuş:** `sahne.md:262` orta tuş sürüklemeyi Studio'nun kamera kaydırması olarak, `:272` ise Zemin modlarında "orta tuş fırça etkisini temizle" (EM) olarak listeler — aynı tuş aynı modda iki iş yapamaz. **Karar:** orta tuş her modda kamerayı kaydırır (sürükleme); fırça etkisini sıfırlama/iptal `Alt+orta tık` + araç çubuğu düğmesidir. Edit Mode'a alışkın kullanıcı için kısayol yardımında not düşülür. EM'deki "orta tuş yükseltmeyi temizler" davranışının motor karşılığı zaten Studio'da taklit edilmez (oyun içi farklı bir kamera/komut olabilir, `[DOĞRULANAMADI]`).
2. **Metin girdisi önceliği:** Sayısal alan, filtre, modal açıkken hiçbir tek-harf kısayolu (`G,T,X,Y,Z,U,R,B,C,E,W,A,S,D,H,F,1,2,3,Space,Tab,Delete`) tetiklenmez; `Ctrl+S`/`Ctrl+Z` gibi kombinasyonlar da metin alanında tarayıcı/Monaco yerel davranışına bırakılır (global kısayol katmanı `YERLESIM.md:627-631` "bağlam önceliği" ile uyumlu).
3. **Kabuk kısayolları korunur:** `Ctrl+P`/`Ctrl+Shift+P` palet, `Ctrl+B` kenar çubuğu, `Ctrl+Shift+F` arama, `Ctrl+Shift+B` derle, `Alt+F4` çıkış; sahne belgesi bunları ezmez. `F5` yenileme yoktur (veri kaybı riski); `F` odak tuval içindedir.
4. **`R` çakışması yok:** Studio sahnesinde `R` yalnız dönüş sıfırlamadır (Harita'daki rota aracı ayrı atölye yüzeyidir).
5. **Tarayıcı/HTTP modu:** Tarayıcı varsayılan bağlam menüsü/basit hareketleri engellenir (`contextmenu` önlenir) yalnız demo sahnesinde; gerçek proje masaüstündedir.

### 4.4 Seçim, tanıtma (hover), gizmo, taşıma ve dönüşüm kuralları

**Seçim/raycast:**

- Tuvalde imleç altındaki hedef iki katmandan seçilir: (a) nesne işaretçileri/mesh'leri (prop, item, flora, entry glyf, passage glyf), (b) zemin yüzeyi (yükseklik ızgarası). Seçim önceliği nesnelerdir; tıklama ışını (raycast) nesne sınır kutusuna/mesh'ine değerse o nesne seçilir; boş zemin ışınla kesişirse zemin noktası döner (imleç koordinatı).
- Seçili nesne viewport'ta turuncu kontur/emissive + XYZ gizmo'su ile, hover'daki soluk vurgu ile görünür. Çoklu seçim: `Ctrl`+sağ tık tek tek ekle/çıkar; `Shift`+sol sürükle kutu seçimi (kamera dönmez; bu sırada sol tık kutu çizer). Seçim listesi ↔ tuval ↔ özellik paneli tek `selection: Set<ObjectId>` kaynağından beslenir; listede tıklama seçer, çift tıklama kamerayı odaklar (`sahne.md:77,275`).
- Seçim geçerli değilse (nesne silindiyse/geri alındıysa) otomatik temizlenir; geri al bir silmeyi geri getirirse seçim eski kimlikle geri yüklenir (kararlı `ObjectId`: dosya sırası + kalıcı sıra numarası, silinen kimlikler yeniden kullanılmaz; dosyaya yazılmaz, oturum içidir).
- **Gizmo:** taşıma (X/Y/Z okları), döndürme (halkalar), ölçek (küpler). `G`/`T`/`X/Y/Z`/`U`/`B` tuşları gizmo eksenini kilitler; sayısal alanlar ve sürükleme aynı komutu üretir. Izgara yakalama (`Tab` ızgarası + "Yapıştır" onay kutusu; varsayılan 0.25 dünya birimi; `Ctrl` basılı tutunca geçici kapat) Studio eklemesidir (S).
- Three.js tarafında `three/addons/controls/TransformControls.js` (three paketinin MIT eklentisi, mevcut `three ^0.187` bağımlılığının parçası; yeni paket değil) kullanılması önerilir; yeni bir gizmo kütüphanesi eklenmez. Gizmo dünya eksenleri ile SCO'nun Z-yukarı eksenleri eşlenirken tek dönüşüm katmanı kullanılır (§5.1).

**Dönüşüm kuralları (tek `transform` modülünde kapsüllenir):**

| Alan | SCO'daki saklama | Studio'da gösterim / düzenleme | Yuvarlama/koruma kuralı | Doğrulama durumu |
|---|---|---|---|---|
| **Konum** | `pos[3]` `f32` x,y,z; z yukarı (`SCO_BICIMI.md:90`) | X/Y/Z sayısal (3 ondalık gösterim, tam f32 hassasiyetinde saklanır) + gizmo/`G`,`T` | Yalnız değişen eksen yeniden yazılır; değişmeyen eksenlerin orijinal `f32` bitleri korunur. Metin girişi `f64` ayrıştırılıp `f32`'ye çevrilir; NaN/sonsuz reddedilir | Kesin (biçim) |
| **Dönüş (matris)** | `f32[9]` satır-öncelikli 3×3, ölçek ayrı (`SCO_BICIMI.md:89`) | Gizmo halkaları + `X/Y/Z/U/R` + sayısal `Rot X/Y/Z (°)` alanları (matristen çıkarılmış görüntü) | **Dokunulmayan matrisin 9 float biti aynen korunur** (yalnız konum değişince matrise hiç dokunulmaz). Kullanıcı döndürünce: Euler → birim dikgen matris (standart formül, çift duyarlıkla hesaplanıp `f32`'ye) ya da artımlı dönüşte `R_yeni = R_artım · R_eski`; satırlar birim uzunluğa normalize edilir. `R` = birim matris. Görüntüde matristen Euler çıkarımı gimbal tekilinde "belirsiz" uyarır, matrise dokunmaz | **Euler işaret/sıra ve matris uygulama yönü `[DOĞRULANAMADI]`**; tek modül + CHECKUP: "X ekseninde +45° döndürülen prop oyunda hangi yöne dönüyor; matris satır mı sütun mu vektöre uygulanıyor" |
| **Ölçek** | `f32[3]` yalnız `version > 2` (v3/v4); v2'de yok → `(1,1,1)` (`SCO_BICIMI.md:94`) | `Scale X/Y/Z` (varsayılan `1.0000`); `B`, `B+X/Y/Z`, `Alt+B`; "Aynala X/Y/Z" düğmeleri | v2'de alan salt-okur; v0'da yok. Bileşen `0` veya `|bileşen| < 1e-4` ise **hata** (kaydetme engellenir; gerçek veride sıfır bileşen hiç görülmedi `SCO_BICIMI.md:102`, çökme raporları `[DOĞRULANAMADI]`, `sahne.md:148`). Negatif bileşen okuma/ koruma serbest; **kullanıcı yeni negatif değer/aynalama yazması yalnız CHECKUP sonrası açılır**; o zamana kadar "Aynala" düğmeleri kapalı + ipucu ("negatif ölçeğin oyunda aynalama davranışı doğrulanmadı; `scn_castle_10_exterior` gibi mevcut negatif ölçekler korunur"). Mevcut negatif ölçekli nesne düzenlenirken ölçek alanları gösterilir, sıfırlanırsa `[DOĞRULANAMADI]` uyarısı verilir | Negatif ölçek yazımı `[DOĞRULANAMADI]` |
| **Tür / id / tag / varyasyonlar / `unk`** | `type`, `id`, `unk`, `tag` (uzunluk + bayt; v2+; v0'da yok), `variation_1` (`entry_no`), v2+ `variation_2` (`menu_item_no`) (`SCO_BICIMI.md:84-100`) | Özellik paneli (§4.6) | `unk` salt-okur hex; yeni nesne dosyanın kendi `unk` değerini alır (§6.4). Tag ham bayt; yeni nesnede kaynak kaydın id'si önerilir; büyük/küçük harf uyarısı (karşılaştırma harf duyarlı `SCO_BICIMI.md:98`). Tür değiştirmek ikincil varyasyon alanlarının anlamını değiştirebilir → onay + uyarı. Varyasyon alanları tip ne olursa olsun korunur; yeni nesnede 0 varsayılan | Tip anlamları `[DOĞRULANAMADI]` (oyun içi varyasyon no davranışı) |

**"Yüzeye oturt" (zemine yapıştır):** Nesnenin `pos.z`'si altındaki zemin hücrelerinin yükseklik katmanından iki doğrusal (bilinear) örnekle hesaplanır; hedef yükseklik = zemin + nesnenin bbox alt ofseti (BRF mesh'i yüklüyse bbox min z × ölçek; yüklenemediyse zemin yüksekliği). Yükseklik katmanı yoksa düğme kapalıdır ("bu sahnede yükseklik katmanı yok; 0 düzlemine oturtma yapılmaz"). Yerleştirme/taşıma sırasında `Ctrl` basılı tutmak yüzeye yapıştırmayı geçici açar (S). Oturtma yalnız nesne bölümünü kirletir.

**Rastgele dönüş / ölçek (Randomize Rotation/Scale):** Ekleme modunda ve çoklu seçimde onay kutuları + aralık alanları (`Rotasyon: min°–max°`, `Ölçek: min–max`, istenirse X/Y/Z ayrı) + `Tohum` (`seed`, tam sayı; boşsa zaman). Aynı tohum + aynı seçim sırası + aynı aralıklar **aynı sonucu** verir: küçük, kendinden yazılmış deterministik üreteç (ek bağımlılık yok; üretim yöntemi ve testi yazıcı testlerinde belgelenir). Rastgelelik SCO'ya yazılmaz; somut matris/ölçek değerleri yazılır (`sahne.md:152`). Rastgele dönüş mevcut matrisin üzerine çarpılarak uygulanır; rastgele ölçek mevcut ölçekle çarpılır (veya "mutlak" seçeneği). Tohum ve aralıklar oturum/komut geçmişinde saklanır; çoklu seçimde tek undo adımıdır.

**Taşıma sürükleme sırası:** Gizmo sürüklemesi pahalı doğrulama/tam DTO üretmez; arka uç oturumdaki modeli her `apply` çağrısında günceller, ilgili nesnelerin yeni dönüşümünü ve sahnenin küçük özetini döndürür; bırakışta tek tarihçe kaydı oluşur. 60 FPS hedefi: önizleme dönüşümü istemcide anlık uygulanır, bırakışta backend'e raporlanır (iyimser) ve backend doğrulaması gelince düzeltilir; hata olursa geri çekilir.

### 4.5 Ekleme kütüphanesi ve kaynak çözümleme

Inspector'ın **Ekle** sekmesi (Edit Mode'daki "Add Object" listenin filtrelenmiş, sanallaştırılmış karşılığı; `sahne.md:82,153`):

- **Kategoriler:** `Scene Props` · `Entry Point` · `Item Kinds` · `Plants` · `Passage` (`sahne.md:76`).
- **Kaynak çözümleyici (`SceneCatalog`):** her kategori için `(type, id, ad, mesh_name, kaynak)` listesi kurar:
  - **Scene Props (tür 0):** proje `scene_props` kayıtları (`table_project_records`, `kit-meta/records/scene_props.toml:5-38`) + Native/atlas `scene_props` tablo girişleri (`atlasTableEntries("scene_props")`); proje kaydı aynı id'yi override ediyorsa etkin ad/mesh proje kaydından gelir. `id` = modül tablosu sırasındaki sayısal dizin; bu eşleme ancak derlenmiş/kurulu modül tablosu veya atlas sırası üzerinden kesinleşir; temiz proje derlemesi olmadan "proje + Native" birleşik sıra **tahminidir** → kütüphane öğesi seçilince id kaynak etiketini ("atlas sırası") gösterir ve eklenen nesnenin `tag`ı kayıt id'sinden gelir; `id` kullanıcı tarafından özellik panelinden düzeltilebilir (uyarılı). `[DOĞRULANAMADI]` proje `new scene_prop` kaydının `scene_props.txt` içindeki nihai indeksi, derleyici çıktısı olmadan Studio'da bilinemez; P0 implementasyonda önce `uw build` sonrası kurulu tablo okunur ya da Kayıt Atölyesi'nin derlenmiş ID çözümü kullanılır.
  - **Item Kinds (tür 2):** proje `items` kayıtları (`kit-meta/records/items.toml:7-9`) + atlas `items`; `id = item_kinds1.txt` sırası.
  - **Plants (tür 4):** `kit-meta/records/` altında `flora_kinds.toml` yoktur; `atlasTableEntries("flora_kinds")` denenir (bu oturumda sınanmadı `[DOĞRULANAMADI]`); dönmezse kütüphane "Bitki kimliği elle gir (id)" alanı gösterir; SCO'daki mevcut bitkilerin `tag`/`id`'si her durumda listelenir ve korunur.
  - **Entry Point (tür 1):** modül tablosu yoktur; `id = 0`, `tag = ""`, `variation_1` = giriş numarası (Edit Mode'da "entry no"; `mab_sco_file.bt:104-106` `[S18]`), `variation_2` varsayılan 0. Yeni entry için önerilen numara = mevcut entry'lerin en büyük `variation_1` değeri + 1'dir (Studio önerisi; motorun numarayı nasıl kullandığı `[DOĞRULANAMADI]`). `sf_auto_entry_points` bayrağı varsa panel ipucu verir.
  - **Passage (tür 5):** `id = 0`, `tag = ""`; `variation_1` / `variation_2` anlamları tip başına `[DOĞRULANAMADI]`; yardımcı ipucu olarak sahne kaydındaki `passages`/`chest_troops` listeleri (`scenes.toml:55-65`) inspector'da gösterilir (değiştirmez, yalnız hatırlatır; eşleme oyun deneyiyle doğrulanmalı).
- **Arayüz:** kategori sekmeleri + arama (id/ad/mesh; Türkçe `İ/ı` için normalize filtre) + sanal liste (tüm kayıtlar; 500 satır kesmesi yok). Seçili kart üstte sabit; `Space` ekleme modunu açar/kapar; tuvalde sağ tık her tıklamada seçili nesneyi koyar (Edit Mode davranışı); `Esc` ekleme modunu kapatır. Ekleme modunda sol üst ipucu: "Sağ tık: yerleştir · Space/Esc: çık". Modele eklenen nesne önizlemede anında görünür (taslak); terrainsiz sahnede `z = 0` düzlemine, terrainli sahnede zemin yüksekliğine oturtulur ("Yüzeye oturt" varsayılanı; kapatılabilir).
- **Yeni nesne alanları (SCO):** `type` = kategori; `id` = seçilen kayıt; `unk` = dosyanın kendi değeri (dosyada hiç nesne yoksa §6.4 istisnası); `tag` = kayıt id'si (boş bytes değilse UTF-8; tag uzunluğu ≤ 55 bayt gözlenen; daha uzunsa uyarı); `variation_1/2` = 0 (veya tip yardımcısı); `matris` = birim; `scale` = (1,1,1) (v3+); `pos` = yerleştirme noktası. Yeni nesne bölüm sonuna eklenir (mevcut nesnelerin sırası korunur; motor `id` ile bulur, sıra birebir önemli değildir ama bayt stabilitesi için sona eklenir).

### 4.6 Özellik paneli (Inspector "Özellikler" sekmesi)

Seçili tek nesne için düzen:

```text
+--------------------------------------------------+
| SECILI NESNE #42                                 |
| Tur      [Prop (0) v]     (tur degisimi uyarili) |
| Kaynak   spr_camp_tent_a   [Kaynaga Git]         |
| Tablo ID [17]             (cozumlendi: tent_a)   |
| Etiket   spr_camp_tent_a   (ham UTF-8)           |
| Opak     unk = 0x0930F6C4   [salt okur]          |
|--------------------------------------------------|
| Varyasyon 1 [0]   Varyasyon 2 [0]                |
|   (ipucu: passage -> menu; chest -> chest_troops)|
|--------------------------------------------------|
| Konum    X [ 3.250] Y [-1.500] Z [ 0.750]        |
| Donus    X [ 0.0 ] Y [ 0.0 ] Z [ 45.0] °         |
|          [R sifirla]  [matris 3x3 salt okur >]   |
| Olcek    X [ 1.000] Y [ 1.000] Z [ 1.000]        |
|          [Alt+B]  [Aynala X][Aynala Y][Aynala Z] |
|          (v2: olcek yok -> 1.000 salt okur)      |
|--------------------------------------------------|
| [Konumu Kopyala] [Donusumu Kopyala]              |
| [Secililere Uygula: Konum | Rotasyon | Olcek]    |
| [Sifirla: R | Alt+B]                             |
+--------------------------------------------------+
```

- **Çoklu seçim:** Başlık "3 nesne seçili"; ortak alanlar gösterilir; farklı değerler `—` (karışık) görünür. "Taşı (delta)" ve "Konum ata (mutlak)" ayrı düğmelerdir (mutlak atama tüm seçiliyi aynı noktaya yığar → onay ister); döndürme/ölçek için "ekle (delta)" ve "ata (mutlak)" ayrı; "tümüne uygula" işlemleri tek undo adımıdır.
- **Varyasyon yardımı:** `scene_props` kaydında `chest_troops`/`passages` listeleri varsa ipucu satırı bu listeyi ve varsa seçili indeksi gösterir; değer yine serbest `u32`'dir (gerçek veride alanlar prop/item/plant/entry/passage'da sıfır dışı gözlendi `SCO_BICIMI.md:100`). Tip değiştirme onayı: "Tür değişince Varyasyon 1/2'nin anlamı değişebilir; değerler korunacak."
- **Kaynağa Git:** Prop/item ise kayıt `.uw` dosyasında `openEditor(file, line)` ile açılır (mevcut desen `sceneprop/index.tsx:132-138`); Native taban kaydıysa "Native kayıt — proje kaynağı yok; [Atlas'ta Gör]" (mevcut `viewNativeRecord`/Atlas paneli, `YERLESIM.md:156`); `scene_prop` için `on scene_prop.*` tetikleyicileri varsa `Kodu Aç`.
- **Hazır ölçek görüntüleri:** Matris 3×3 gelişmiş bölümde salt-okur 9 f32 ondalık gösterim (ham bitler tooltip'te hex); nadir matrisler için "dönüş matrisi birim dikgen değil" uyarısı.

### 4.7 Nesne listesi, bağlam menüsü, sıralama ve odak

- **Inspector "Nesneler" sekmesi:** Üstte sayaç `Sahne Nesneleri: 12 (Prop 7 · Entry 2 · Flora 3)`; filtre kutusu (`Ctrl+F`): ad/tag, çözümlenmiş ad, tür, id, varyasyon, konum; tür sekmeleri `Tümü / Prop / Entry / Item / Flora / Passage`; sıralama başlıkları: dosya sırası (varsayılan), ad, tür, X/Y/Z. **Sanal liste** (binlerce nesne için DOM'a yalnız görünen satırlar; `.slice(0, 500)` yok). Satır: seçim noktası, ad (çözümlenmişse `spr_camp_tent_a`, yoksa `#id`), tür rozeti, `v1/v2` kısaltması (sıfır dışıysa), `Pos X/Y/Z` kısa. Çözümlenemeyen id sarı üçgen + "tanımsız prop id 999"; harf farkı/case uyuşmazlığı bilgi ikonu.
- **Bağlam menüsü (sağ tık):** `Sil (Del)`, `Kopyala (Ctrl+D)`, `Panoya Kopyala`, `Konumu Kopyala`, `Yere Oturt`, `Kaynağa Git`, `Bu Türü Listele`, `Görünürlüğü Gizle (yerel filtre)` (son madde yalnız görünümü etkiler; `report`/kayıt değiştirmez). Menü aynı komut kimliklerini çağırır (`YERLESIM.md:580-581`).
- **Kamera odağı:** Listede tek tık seçer, çift tık seçer + kamerayı nesneye odaklar (Edit Mode `sahne.md:77,275`); `F` tuşu seçili varsa seçime, yoksa imleç altındaki zemin noktasına odaklanır. Odak animasyonu 150-250 ms yumuşak geçiş (kapatılabilir).

---

## 5. 3B görünüm, önizleme, BRF/model entegrasyonu, HTTP/oyun dışı taklit

### 5.1 Mimari ilke ve koordinat dönüşümü

- **Saf bileşen:** `SceneViewport` yalnız bir `ScenePreviewModel` (serializable DTO) + `SceneViewState` (seçim, mod, araç, fırça, kamera, gizmo kipi) + olay geri çağrıları alır; Tauri API'sine veya `/` erişimine doğrudan bağlanmaz. Böylece (a) masaüstünde gerçek `doc_id` verisiyle, (b) tarayıcı/HTTP modunda sentetik demo verisiyle, (c) test/hikâye anlık görüntüsüyle aynı bileşen çalışır (§5.7).
- **Teknoloji:** Mevcut `three ^0.187` (`studio/package.json:25`) ve `loadThree()` dinamik yükleyici (`brfThree.ts:16-35`) yeniden kullanılır; yeni 3B kütüphanesi eklenmez. `OrbitControls` yerine sahne için özel kamera denetleyicisi (WASD/C/E + fare: EM şeması) yazılır; döngü `requestAnimationFrame`, `ResizeObserver`, `setPixelRatio(min(dpr,2))`, kaynak temizliği `BrfMeshScene.tsx:50-120` desenine uygun (`dispose`, `cancelAnimationFrame`, `OrbitControls.dispose`).
- **Koordinat sistemi:** **Veri ve UI dünya koordinatları SCO'daki gibidir: X sağ, Y ileri, Z yukarı** (`SCO_BICIMI.md:90`: yükseklik `pos[2]`). Three.js içinde tek bir kök `scoRoot` `rotation.x = -Math.PI/2` ile Z-yukarı→Y-yukarı dönüşümü yapar (mevcut `BrfMeshScene.tsx:80-83` deseni); gizmo ve seçim ışınları bu kökün yerel uzayında çalışır, ekrana/durum çubuğuna yazılan koordinatlar her zaman SCO koordinatıdır (ters dönüşüm tek yardımcıda). Kamera/klavye yönleri dünya X/Y/Z'sine göre tanımlanır (W = +Y ileri gibi; kullanıcıya alt durumda eksen göstergesi).
- **Renk/ışık:** Studio temasıyla uyumlu nötr gökyüzü/zemin arka planı (mevcut `BrfMeshScene` `0x23262d` arka planı gibi); sahne ışığı en az bir Hemisphere + Directional + ortam; gerçek oyun ışığı/gölgesi taklit edilmez.

### 5.2 Zemin (terrain) katmanlarının çizimi

**Önizleme yükseklikleri:** Kaynak öncelik sırası:

1. **SCO yükseklik katmanı (`ground_spec_no = -7793`)** varsa: `size_x × size_y` `f32` ızgarası (RLE çözülmüş) doğrudan yükseklik olarak kullanılır; örgü (grid) üçgenlenir (her hücre 2 üçgen; satır/ sütun yönü yapımda gerçek dosya ve oyunla karşılaştırılır `[DOĞRULANAMADI]`; RLE satır sırası `unpack` PFM dönüşümüyle ters olabilir, `SCO_BICIMI.md:178`). Normaller komşu yüksekliklerden hesaplanır; tel kafes `Tab` ile açılabilir. Vertex sayısı küçüktür (ör. 97×96 `SCO_BICIMI.md:193`; 109×109 `:152`), ancak sınır `w*h` güvenlik denetimine tabidir (§6.6).
2. **Yükseklik katmanı yoksa:**
   - İç mekân veya 0 katmanlı terrain (`num_layers=0`, `SCO_BICIMI.md:152`): düz `z = 0` referans ızgarası + "Bu sahnede yükseklik katmanı yok; zemin düzlem referansıdır" etiketi. İç mekân sahne kaydı `mesh_name` (odyum/oda mesh'i) BRF'de bulunabilirse onun statik taban karesi arka plan olarak çizilir (§5.3); bulunamazsa yalnız ızgara + nesneler.
   - Dış mekân `terrain_code` var ama dosyada hiç terrain yok: P0'da düz referans + "temel arazi henüz üretilmedi (terrain_code: 0x…)"; P1'de terrain code çözümleyici, P2'de kendi offline arazi üreticimizle temel yükseklik (S17 prosedürel fikirlerinden bağımsız; `warband-terraingen` lisansı belirsiz → kod alınmaz, yalnız fikir).
3. **Ölçek/eksen:** SCO yükseklik `f32` birimleri dünya birimiyledir (x,y de metre benzeri birimler); `size_x`, `size_y` hücre sayısıdır. Orijin/örgü hücre merkez köşe eşlemesi (hücre merkezi mi köşe mi) oyunla/dosyayla doğrulanır; ilk uygulamada ızgara, konumları kaydırmadan `[0..size_x-1]` aralığına oturtulur ve `[min_position,max_position]` çerçevesiyle birlikte gösterilir; oyun içi hizalama CHECKUP notu olur (`[DOĞRULANAMADI]`).

**Doku katmanları (`ground_spec_no 0..10`):**

- Katman listesi ham sırayla korunur (`SCO_BICIMI.md:148-153`); her katman için `spec_no`, ham ad, `enabled`, `u8` hücre matrisi (0..255). Gösterim: etkin katmanlar üzerine ağırlıklı karışım; katman sırası dosyadaki sıradır; **motorun gerçek karışım formülü ve doku dosyası eşlemesi doğrulanamadı** — Studio'nun önizlemesi kendi açık formülünü kullanır (ör. her katman `w = hücre/255` ağırlığıyla üst üste `lerp`, ilk katman taban). Doku resmi modül `Textures/` altında adla çözülebiliyorsa (DDS hattı/mevcut `convert_image_to_png_data_url`) yüklenir; çözülemezse `spec_no`'ya göre sabit palet rengi (gray_stone, turf, steppe, snow, earth, desert, forest, pebbles, village, path, brown_stone sırasıyla `SCO_BICIMI.md:132-144`) kullanılır ve "doku dosyası bulunamadı — renk temsili" notu düşülür. Gerçek doku adları/karışımı S24/Varlık + CHECKUP işidir.
- `enabled = 0` katman çizilmez; yine de listede görünür ve ham baytı korunur. Bilinmeyen pozitif `spec_no` (0..10 dışı) ham gösterilir, çizilmez.

**Renk katmanı (`-12565`):**

- Hücreler 4 baytlık LE `u32` olarak tutulur; önizlemede varsayımsal yorum `0x00RRGGBB` (çıkarım: `R=(v>>16)&0xFF, G=(v>>8)&0xFF, B=v&0xFF`; üst bayt sıfırdan farklıysa alfa/başka anlam bilinmiyor) ile zemin tint'i olarak uygulanır; bu yorum **varsayım** etiketiyle araç ipucunda ve Teşhis'te yazılır. Ham hex değerleri (ör. seçili hücre) durum çubuğunda/inceleme panelinde görülebilir. Kanal sırası CHECKUP #5 ile doğrulanana kadar "kesin renk" denmez. `mab_sco_repack.py`'nin `>` yazımı yüzünden o araç bu katmanda referans/örnek alınmaz (`SCO_BICIMI.md:176`).

**Su seviyesi, sınırlar, yardımcılar:**

- Sahne kaydındaki `water_level` (`scenes.toml:45-48`, `number_milli`) yarı saydam düzlem olarak `z = water_level` (dönüşüm/biçimleme Kayıt Atölyesi'nin `number_milli` biçimleyicisiyle; birimin oyunla birebir eşleşmesi `[DOĞRULANAMADI]`) çizilir; `Tab` yardımcılarıyla aç/kapa. `min_position`/`max_position` sınır çerçevesi çizgi kutu olarak gösterilir. Izgara (ör. 1 birim/10 birim seçilebilir) yalnız yardımcıdır, kayda yazılmaz.
- Fırça önizleme halkası zemin yüzeyine yapışır (yükseklik örnekleme, düz zeminde düzlem); yarıçap dünya birimi, iki dairesel halka (iç = sertlik, dış = yarıçap) çizilir.

### 5.3 Nesneler ve BRF/model önizleme entegrasyonu

**Nesne türüne göre görsel:**

| Tür | Görsel | Çözümleme | Not / bugünkü sınır |
|---|---|---|---|
| **Prop (0)** | BRF mesh (statik taban kare) + varsa doku; yoksa gri kutu + ad etiketi | `type=0, id` → `SceneCatalog` prop kaydı → `mesh_name` → BRF dosyası + mesh adı | BRF okuyucu ek kare/deri/animasyon/gövde geometrisi vermez (`BRF_BICIMI.md:398-419`); yalnız taban kare ve varsa doku |
| **Item (2)** | Item mesh'i (`items` kaydındaki mesh adıyla) ya da küçük kutu işaretçi | `items` kaydı `mesh_name` alanı (`items.toml:22-29` alanı asset mesh) → BRF | Item'ın çoklu mesh kombinasyonu/deri giydirmesi kapsam dışı; bulunamazsa işaretçi |
| **Flora (4)** | Bitki BRF mesh'i (instancing ile çok örnek); yoksa yeşil koni işaretçi | `flora_kinds` (atlas; sınanacak) → mesh adı → BRF | Binlerce bitki (gerçek dosyalarda toplam 193.800 flora nesnesi `SCO_BICIMI.md:86`) → `InstancedMesh` şart |
| **Entry (1)** | Görünmez nesne; tuvalde renkli elmas/pin glif + numara etiketi (`v1`), seçilebilir | Modül tablosu yok; `variation_1` numarası | Oyun içi görünmez; yalnız editör katmanı (ayrı `helpers` grubu; `H` ile gizlenir) |
| **Passage (5)** | Kapı/ok glif + varyasyon etiketi; seçilebilir | `variation_1/2` | Motor anlamı `[DOĞRULANAMADI]`; yalnız editör glifi |

**Mesh çözümleyici ve önbellek (`SceneAssetResolver`):**

- Girdi: çalışma alanı + proje kayıtları/atlas + BRF dosya listesi. Mevcut `parse_brf_summary(path)` (tüm mesh/malzeme/doku adları, `api.ts:535-537`) ile çalışma alanındaki `.brf` dosyalarının özeti bir kez taranır (dosya. başına özet önbelleği; çalışma alanı değişince tazelenir; `MAX_BRF_BYTES=256 MB` sınırına uyulur). `meshName` → `{brfPath, meshName}` eşlemesi kurulur (aynı ad birden çok BRF'de ise ilk/tercih edilen `module.ini` sırası; çakışma Teşhis'te bilgi).
- Yalnız sahnede **kullanılan benzersiz mesh adları** için `parse_brf_mesh(path, meshName)` çağrılır (`api.ts:539-541`); dönen DTO `BrfMeshDetail` (konum, normal, UV, renk, teğet, `texture_name`, `texture_path` — `lib.rs:621-644` testi) mevcut `buildMesh` (`brfThree.ts:67-120`) ile `BufferGeometry`'ye çevrilir. Her benzersiz mesh için bir geometri; aynı meshin tüm örnekleri `THREE.InstancedMesh` ile çizilir (dönüşüm matrisi = `T(pos) · R(3×3) · S(scale)`; SCO matrisi + ölçek + konum; `scoRoot` Z→Y dönüşümü).
- **Doku:** `texture_path` çözülmüşse mevcut doku yükleme yolundan (Model3d/`BrfMeshScene` deseni) yüklenir; `convert_image_to_png_data_url` / `image_dds` mevcut yeteneklerle sınırlıdır; DDS tam hattı gelene dek desteklenmeyen biçimde düz renk + uyarı. Doku yükleme başarısızsa mesh yine çizilir.
- **`BrfMeshScene` yeniden kullanımı:** Bileşen tek seferlik statik kompozisyon için tasarlanmıştır (`BrfMeshScene.tsx:1-9`); Sahne tuvalinde yüzlerce örnek, gizmo, seçim ve fırça gerektiğinden `SceneViewport` kendi render döngüsünü kurar, ancak **geometri kurma (`buildMesh`) ve yükleme (`loadThree`) ortak `brfThree.ts`'ten** alınır; `BrfMeshScene`'in kamera/ışık kurulumu referanstır.
- **Önbellek/sınır:** Aynı `meshName` için tek `parse_brf_mesh` isteği (uçuşta birleştirme); çözülemeyen mesh için negatif önbellek (çalışma alanı yenilenene kadar tekrar denemez); sahne başına en fazla N (ör. 512) benzersiz BRF mesh yüklenir, aşanlar işaretçiyle gösterilir ve Teşhis'e "N mesh önizlemede yüklenmedi (sınır)" yazılır. Büyük dosya/mesh yüklemeleri Tauri'de `spawn_blocking` içindedir (mevcut komutlar gibi).
- **Sahne kaydı iç mekân mesh'i:** `mesh_name`/`body_name` (`scenes.toml:22-32`) iç mekân BRF sahnesini adlandırır; çözülürse `parse_brf_mesh(mesh_name)` taban karesi zemin/oda kabuğu olarak çizilir; `body_name` çarpışma gövdesi BRF okuyucuda yalnız ad düzeyinde olduğundan çizilmez/gösterilmez (`[DOĞRULANAMADI]` görsel eşleşme; iç mekân önizlemesi yaklaşıktır). Dış mekân `mesh_name` alanı (varsa) benzer şekilde arka plan mesh'i olarak denenebilir; hangi durumda dolu olduğu kit kayıtlarından oyun deneyiyle doğrulanmalıdır.
- **Ölçek negatifse:** Önizlemede negatif ölçekli mevcut nesneler `scale` işaretli uygulanır; three winding için malzeme `DoubleSide` gerekebilir (negatif determinant üçgen yönünü çevirir; yalnız görsel not, veri değişmez). Sıfır/sıfıra yakın ölçekli bozuk veri varsa önizlemede atlanır + Teşhis uyarısı.

### 5.4 AI mesh, teşhis katmanları, seçim vurgusu

- **AI mesh çizimi:** `ai_mesh` bölümü (v4, varsa; boş olabilir `SCO_BICIMI.md:104-116`) çözülmüş görünümle üst katman olarak çizilir: yüzler yarı saydam yeşil, kenarlar beyaz çizgi, köşeler mavi nokta (yalnız AI modunda veya `Tab` yardımcıları açıkken; aksi halde gizli). `face_count=-1` kenarların çizimi (komşuluk yok; kenar yine uç noktalarıyla çizilir) görsel olarak aynıdır; veri ham kalır. Yüz yoksa/boşsa "AI mesh boş (0 köşe, 0 kenar, 0 yüz)" etiketi; v3'te "v3'te AI mesh bölümü yok"; iç mekânda boş AI mesh tipiktir.
- **Seçim:** AI modunda alt mod `1/2/3` seçime göre öncelik verir (köşe/kenar/yüz); tıklama en yakın öğeyi seçer, `Ctrl` çoklu, kutu seçimi; seçili öğe sarı/turuncu vurgu + gizmo. Vertex taşıma yalnız köşe koordinatını değiştirir; Edge/Face taşıma seçili edge/face'in köşelerini taşır (kenar/yüz kodlaması ham kaldığı için geçerli; topoloji değişmez). Sayısal delta alanları (ΔX/ΔY/ΔZ) ve eksen kilidi `G/T` aynıdır.
- **Teşhis katmanları (AI):** (a) yapısal: aralık dışı köşe/kenar/yüz indeksi, `k` ≠ 3/4, `face_count` != -1/1/2, tek yüzlü komşuluk tutarsızlığı, `has_more` bilinmeyen değer → **hata/uyarı**; (b) topolojik: non-manifold (>2 yüz paylaşan kenar), sınır kenarları, çözülmüş parçalar (bağlı bileşen sayısı), sıfır alanlı yüz, tekrarlı köşe; (c) geometrik: zemin yüzeyinin altında kalan köşeler (yükseklik katmanı varsa), `min/max_position` dışına taşan köşeler; (d) engel içi yüzler: prop çarpışma gövdesiyle kesişim — **BRF `body` geometrisi okuyucuda henüz çıkarılmadığı için** (`BRF_BICIMI.md:398-419`) P0/P1'de "çarpışma teşhisi: gövde verisi yok — S22 sonrası" diye kapalıdır; açılınca BRF body geometrisi (S22) ile üçgen kesişim testi yapılır. Teşhis renkleri: kırmızı = non-manifold/zemin altı/aralık dışı, sarı = engel içi/çözülmüş parça sınırı; yalnız AI modunda veya Teşhis sekmesi açıkken.
- **"Create AI Mesh" (dış mekân sınırı):** Edit Mode'da yalnız dış mekân sahnelerinde çalışır (`sahne.md:70,84`). Studio'da dış mekân koşulu: sahne kaydında `scene_flags` içinde `sf_indoors` yok ve/veya terrain bölümü var; iç mekân ise düğme kapalı + "iç mekân sahnelerinde AI mesh oluşturulamaz (Edit Mode kuralı)" ipucu. Yetersiz veri/override yoksa kullanıcıya bilinmezse uyarıyla açılabilir; kesin kural CHECKUP.
- **AI özet sayaçları:** Durum şeridinde `AI mesh: vc köşe · ec kenar · fc yüz`; Teşhis'te bağlı bileşen sayısı, sınır kenar sayısı, zemin altı köşe sayısı.

### 5.5 Hava ve gökyüzü önizlemesi (SCO'ya yazılmaz)

- **Hava modu:** Ön ayarlar (`Açık`, `Parçalı bulutlu`, `Yağmur`, `Kar`, `Sis`, `Fırtına` — Studio görsel ön ayarları; Edit Mode'un kendi ön ayar listesi bu incelemede ayrıntılanmadı `[DOĞRULANAMADI]`, `sahne.md:73` "her hava durumu simüle edilebilir" der), yoğunluk kaydırıcıları (yağış/sis/ışık), rüzgâr yönü, gün saati/güneş açısı (gökyüzü rengi + yön ışığı), bulut örtüsü. Yalnız görsel katman; `SceneViewModel`/SCO'yu değiştirmez, undo'ya girmez, kirli göstergesi oluşturmaz; kirli belge kaydedilirken hava ayarı etkilemez.
- **Kalıcılık notu:** Hava modunun sağ üstünde ve inspector'da sürekli ipucu: "Hava `.sco`'ya yazılmaz; oyunda kalıcı olması için mission template koduna yazılmalıdır (`Scene.html` `Edit Weather`)." İsteğe bağlı "Mission template'e hava kodu ekle" sihirbazı (P2): kullanıcı bir `mission_template` kaydı seçer (proje kayıtları listesinden), kit işlemleriyle hava satırları önerilir ve Kayıt Atölyesi'nin kanonik `.uw` yazımı ile eklenir; onay olmadan hiçbir `.uw` dosyasına dokunulmaz. Bu sihirbazın kit işlem/alan adları bu tasarımda listelenmez (kitten doğrulanmalı; uydurma yok).
- **Önizleme sınırı:** Bulut/fırtına/yağmur parçacıkları ve gölge yalnız yaklaşık görsel efektlerdir; oyunun hava shader'ı/gün döngüsü ile birebir eşleşme iddia edilmez. Hava modu dalga A'da da açılabilir (yazma yoktur).

### 5.6 Kamera, performans ve büyük sahneler

- **Kamera:** Başlangıç sahnenin `min_position`/`max_position` ve mevcut nesne sınır kutusuna sığacak perspektif; `Persp` + eksen görünümleri (`+X/-X/+Y/-Y/+Z/-Z`) yumuşak geçişle; `F` odak; WASD hızı kameraya/`Ctrl`'e göre; `C/E` dikey; tekerlek mesafeye orantılı. Kamera durumu oturum içi (sahne belgesi başına) hatırlanır; dosyaya yazılmaz (isteğe bağlı `.uw-studio` tercihi P2).
- **Performans:** Nesneler mesh adı başına `InstancedMesh`; görünürlük kırpma (frustum culling) three varsayılanı; büyük sahnelerde (binlerce prop/bitki) yalnız seçim/ölçüm için `Raycaster` nesne listesine değil görünür instans dilimine uygulanır (instanced raycast performansı ölçülüp gerekirse GPU picking veya önce sınır kutusu testi; `[DOĞRULANAMADI]` WebView2'de beklenen FPS). Fırça darbesinde ızgara hücreleri yerel güncellenir, yalnız etkilenen bölge için geometri/doku yenilenir (tam mesh yeniden kurulmaz). Parse/BRF/IO işleri arka uçta `spawn_blocking` ile; UI iş parçacığında dosya okuma/yazma yok. Bellek: `MAX_SCO_BYTES` (ör. 256 MB, BRF ile aynı ilke), oturum başına sınır ve açık oturum sayısı sınırı (§6.6). WebGL bağlamı kurulamazsa tuval yerine açık hata kartı + "oyun içi Edit Mode'u kullanın" yönlendirmesi.
- **Hata dayanıklılığı:** BRF mesh yükleme, doku yükleme, demo verisi bozulması tuvali çökertmez; her çözümleme hatası Teşhis listesine düşer ve işaretçi/placeholder çizilir.

### 5.7 HTTP (tarayıcı) ve oyun dışı önizleme taklidi

Bu başlık iki ayrı şeyi açıkça ayırır:

**(A) HTTP / tarayıcı geliştirme modu (`inTauri = false`):**

- Studio ön yüzü Tauri dışında `npm run dev` (HTTP) ile de açılabilir; bu modda `invoke` çağrıları yoktur, yerel dosya sistemine erişilemez. Bugün `sceneprop` bu durumda yalnız "masaüstü uygulamasında çalışır" notu gösterir (`sceneprop/index.tsx:199-200`).
- **Tasarım:** `SceneViewport` ve tüm sahne alt bileşenleri saf `ScenePreviewModel` üzerinde çalışır. Tarayıcı/HTTP modunda panel, paketle gelen **sentetik, salt-okur bir demo sahnesi** (`sceneDemoModel`: küçük yapay terrain + birkaç prop/entry/bitki işaretçisi + örnek AI mesh + örnek kayıtlar; gerçek proje verisi değildir, dosyaya yazılmaz) ile 3B görüntüleyiciyi, mod çubuğunu, özellik panelini gösterir; üstte "Salt okur demo — masaüstü uygulamasında proje dosyaları açılır" bandı vardır. `Kaydet`, `Oyunda Dene`, `Derle`, `İçe Al`, `Yeni Sahne` kapalıdır; düzenleme hareketleri bellek-içi demo modeli üzerinde çalışıp (tasarım/UX gösterimi) yeniden yüklenince sıfırlanır veya tamamen salt-okur kalır (karar: **salt-okur**; düğmeler ve gizmo etkileşimi ipucu gösterir, model değişmez; böylece "yazabiliyor gibi görünen" yanıltıcı demo olmaz).
- **Neden:** HTTP dev sunucusu/statik önizleme, gerçek dosya yoluna erişemez; yeni bir sunucu/API uç noktası **eklenmez** (güvenlik ve kapsam). Demo modeli ile tuvalin görsel geliştirmesi, ekran görüntüsü/hikâye doğrulaması ve tarayıcı testleri Tauri açmadan yapılabilir. Gerçek `.sco` yalnız masaüstü Tauri komutlarıyla okunur; tarayıcıya gerçek dosya gönderilmez.

**(B) Oyun dışı önizleme taklidi (oyun açmadan 3B görünüm):**

- **Birebir veriden alınanlar:** nesne türü/konumu/dönüş matrisi/ölçeği; zemin yükseklik ızgarası (varsa) ve doku/renk katmanlarının sayısal değerleri; su düzlemi yüksekliği; sınır kutusu; AI mesh köşe/kenar/yüz geometrisi; prop/bitki mesh adı → BRF taban kare geometrisi (varsa doku); iç mekân `mesh_name` taban karesi.
- **Taklit/yaklaşık olanlar (oyunla birebir değil):** ışık yönü/şiddeti, gölgeler, gökyüzü/bulut/yağmur/kar/sis (hava modu), su yüzeyi shader'ı/dalga, çimen/parçacık/efektler, doku karışım formülü ve renk yorumu (hipotez), BRF gölgelendirici/deri/animasyon (henüz yok), AI yol bulma/ajan davranışı, ses, fizik/çarpışma, LOD seçimi. Bunlar tuvalin sağ altındaki küçük "Önizleme yaklaşıktır — nihai kontrol oyunda" etiketiyle ve Hakkında/Teşhis metninde açıkça söylenir.
- **Oyun içi Edit Mode'un yerini tutmaz:** Studio önizlemesi düzenleme geri bildirimi için hızlıdır; görsel doğruluk, AI'ın gerçekten yürüyebilmesi, prop çarpışmaları, hava/ışık için "Oyunda Dene (Edit Mode)" ve CHECKUP oyun deneyi tek kanıttır (`AGENTS.md` Kural 5). Önizleme ile oyun arasındaki farkı kullanıcıya "nasıl bakılır" kılavuzu (köprü kutusu, §6.10) anlatır.

### 5.8 Zemin fırçaları ve AI araçlarının davranış ayrıntısı (dalga C)

**Fırça çekirdeği (tüm zemin modları için ortak):**

- Girdi: dünya `x,y` imleç noktası, `yarıçap R` (dünya birimi), `ağırlık w ∈ [0,1]`, `sertlik h ∈ [0,1]`, katman. Izgarada etkilenen hücreler `dist ≤ R` olanlar; düşüş (falloff) `sertlik` iç yarıçapa kadar 1, dışa doğru yumuşak `smoothstep` ile 0'a iner: `iç = R*h`, `f(d) = 1` eğer `d ≤ iç`, değilse `smoothstep(1→0, (R-d)/(R-iç))`; h=1 ise kenarda keskin. `etki = w * f(d)`. Bu formül Studio'nun kendi deterministik formülüdür; Edit Mode'un fırça eğrisiyle birebir aynı olduğu iddia edilmez (`[DOĞRULANAMADI]`).
- Bir fırça darbesi = bas → hareket örnekleri (imleç yolu iki örnek arası enterpolasyonla, yol üzerindeki her ara noktaya fırça uygulanır) → bırak. Tüm darbe tek undo komutu; geri al bir önceki hücre değerlerini geri yükler (seyrek delta: değişen hücre indeksleri + eski/yeni değer; belirli hücre sayısı üstünde tam katman anlık görüntüsü).
- **Zemin Dokusu:** Hedef katmanın `u8` değeri. Boyama yönü: `hedef = 255` (tam doku) veya `0` (temizle — `Alt`+sağ tık / silgi modu); `yeni = round(eski + (hedef - eski) * etki)`. Edit Mode'un "Weight/opacity" ve "Hardness"ının bizim `w`/`h`'ye eşlendiği varsayılır (`sahne.md:68`); yeni katman ekleme/ katman silme yoktur (format/oyun kanıtı gerekir). "Yalnız bu katmanı göster" görüntüleme filtresidir; "tüm zemini doldur" yalnız düzenlenebilir katmanda ve onayla (tek komut).
- **Zemin Rengi:** `u32` hücre; `hedef` = renk seçiciden paketlenmiş değer. Paketleme fonksiyonu `packRgba` tek yerde, varsayılan hipotez `0x00RRGGBB`; kanal sırası doğrulanmadan yazma kapalıdır; açıldığında bile hücrelerin tamamı 4 bayt LE olarak yazılır, üst bayt korunur/0. "Düz renk doldur" aynı kapıya tabidir. Silme (`Alt`+sağ tık) boş hücreye döndürme anlamı belirsiz olduğundan kapalıdır (yalnız renk boyama); CHECKUP'ta "boş hücre nasıl yazılır" testi yapılır.
- **Zemin Yükselt:** Alt modlar: `Yukarı` `z += delta * etki` (`delta` fırça gücü/ağırlıktan); `Aşağı` `z -= delta * etki`; `Smooth` (Düzle) hücre değerini komşu 8 hücre ortalamasına `etki` oranında yaklaştırır (aynı darbe içinde okuma anlık görüntüden, yazma yeni değere — yönsüz yayılma); `Level` (Seviye) hedef seviye yoksa darbenin ilk noktasındaki yükseklik, hedef alanda verilmişse o değer: `z = lerp(z, hedef, etki)`. "Tüm nesneleri zemine oturt" ayrı komut (nesne bölümü + isteğe bağlı AI köşeleri? — Edit Mode'da nesneleri zemine oturtma yok; Studio eklemesi S; yalnız nesneleri `pos.z` günceller, AI'ya dokunmaz). Heightmap içe/dışa P2: PNG 16-bit gri + yan JSON üst veri (min/max yükseklik, `w,h`, satır sırası, ölçek) ile kayıpsız; içe aktarma onaylıdır ve tek komuttur.
- **AI köşe taşıma (Dalga C-P1):** Yalnız köşe `f32` üçlüleri değişir. Yazıcı `ai_mesh` bölümünde yalnız değişen köşelerin baytlarını değiştirir; `vertex_count`, `edge_count`, `face_count` ve tüm kenar/yüz/`has_more` baytları **birebir ham** kalır; `section_size` değişmediği için dokunulmaz. Bu, iki komşuluk kodlamasına da dokunmadığı için en düşük riskli AI düzenlemesidir; yine de CHECKUP'ta "köşesi taşınan AI ağıyla asker yürüyor mu" denenir.
- **AI topoloji (Dalga C-P2, kapılı):** `Create Face` (seçili köşelerden yüz; 3/4 köşe), `Create AI Mesh` (boş ağdan; yalnız dış mekân), `Weld` (yakın köşeleri birleştir eşikle), `Connect` (iki köşe/kenar arası kenar), `Fill` (sınır döngüsü), `Subdivide` (yüz/kenar bölme), `Remove`/`Delete` (öğe silme). Her işlem topolojiyi değiştirir → yeni `ai_mesh` bölümü **kanonik kodlayıcı** ile yazılır: köşe listesi; kenarlar için `face_count = 1 veya 2`, tek yüzde `face_idx_l = -10000` (ham veride gözlenen tür `SCO_BICIMI.md:112`), iki yüzde komşu yüz indeksleri; yüzler `k ∈ {3,4}`, `has_more = 0` ve ek int yazılmaz (`mab_sco_repack.py:234`'teki gibi; `SCO_BICIMI.md:175`). `face_count = -1` kodlaması ve `has_more = 1` yeniden üretilmez; mevcut dosyada `k ∉ {3,4}` veya tanınmayan kodlama varsa topoloji düzenleme **kapalı** kalır. Kanonik kodlayıcının oyun tarafından kabulü (asker yürüyüşü) ve eski `-1` kodlamasıyla eşdeğerliği CHECKUP oyun deneyiyle kanıtlanmadan bu düğmeler açılmaz.
- **Rastgele/örgü:** Zemin fırçalarında "rastgele" yoktur. AI'da ızgara yakalama (vertex taşırken) `Tab` ızgarası + `Yapıştır` ile.

### 5.9 Terrain code çözümleyici/üretici

- **Çözümleyici (dalga A okuma, P1 yazma):** 48 hex karakterlik `terrain_code` (`scenes.toml:50-53`) 15 alana ayrılır: `seed_1`, `seed_2`, `deep_water`, `seed_3`, `size_x`, `size_y`, `shade_occluded`, `place_river`, `valley`, `hill_height`, `ruggedness`, `vegetation`, `region_type`, `region_detail`, `disable_grass` (`sahne.md:154,251`; bit konumları yapımda `SceneObj.html` tablosundan birebir alınır; `mab_tools/terrain.html` Unlicense yalnız çapraz kontrol). Form: her alan için sayısal giriş + kısa Türkçe açıklama + aralık ipucu (aralıklar kaynaktan; bu belgede uydurulmaz); hex metin alanı iki yönlü senkron; geçersiz uzunluk/karakter/aralık hatası alan altında. Mevcut `terrain_code` bozuk/boşsa "çözülemedi" durumu ham metni korur.
- **Yazma:** Değer `new/override scene` kaydına (`.uw`) Kayıt Atölyesi'nin kanonik alan yazımıyla gider; SCO'ya yazılmaz. `override` Native kaydı ezer; kullanıcı yalnız `terrain_code` alanını değiştirebilir; değişiklik kirli olarak işaretlenir ve Kayıt Atölyesi kurallarına uyar.
- **Offline üretici (P2):** Terrain code + 15 alan → temel yükseklik/arazi önizlemesi. `warband-terraingen` lisansı doğrulanamadı → kodu alınmaz; kendi implementasyonumuz (noise + parametreler; S17'deki MIT/Apache `noise-rs`/`fastnoise-lite`/`mapgen4` fikirleri) tercih edilir. Üreticinin oyunun motor içi terrain üreticisiyle aynı çıktıyı vermesi bu tasarımda iddia edilmez; P2 kabulü oyun içi referans görüntüyle karşılaştırma + CHECKUP. Üretici yalnız önizlemeyi besler; `.sco`'daki yükseklik katmanını kendiliğinden değiştirmez (kullanıcı isterse "bu temel araziyi yükseklik katmanı olarak başlat" gibi ayrı, onaylı, tek undo komutu P2 sonrası).

---

## 6. Veri modeli ve `.sco` çekirdeği

### 6.1 Katmanlar ve sınırlar

| Katman | Yer (öneri) | Sorumluluk | Yasak / sınır |
|---|---|---|---|
| **Saf çekirdek** | YENİ `crates/uw_sco/` (std-only, I/O yok, `unsafe` yok; `serde`'siz saf tipler + hata türleri) — alternatif: `crates/uw_studio/src/sco/` modülü | Ayrıştırma (v0/v2/v3/v4), ham bölüm/ kayıt görünümü, RLE kodek, yazıcı, doğrulama yardımcıları, tipler | Dosya açmaz/yazmaz, Tauri bilmez, UI bilmez. Her türde taşma/kesik dosya/kötü sayaç reddi |
| **Oturum + güvenli yazım** | `studio/src-tauri/src/sco.rs` (yeni modül; `lib.rs` kaydı) + gerekirse `sco_backup.rs` | `AppState`'te doc oturumları (ham bayt + model + kirli bayraklar + komut geçmişi), yazıcı çağrısı, doğrulama, yedek, atomik yazım, çakışma, izleme | Yalnız `assets/scenes/<id>.sco` hedefine yazar (kaynak proje); `ensure_write_allowed` + sahne yolu bekçisi; staging `SceneObj`/Native/kit/kit-meta asla |
| **DTO / Tauri** | `studio/src-tauri/src/{dto,sco}.rs`, `lib.rs` komut kaydı | JSON meta + base64 ikili tamponlar (konum/matris/ızgara); hata mesajları Türkçe mi? — **hata mesajları kullanıcıya Türkçe, kod/teknik ayrıntı log'da** (`AGENTS.md` kod/yorum İngilizce kuralı kod içindir; UI metni Türkçe) | Ham dosya baytı istemciye yazdırılmaz; istemci yalnız semantik komut gönderir |
| **Ön yüz** | `studio/src/panels/map/scene/*` (veya `panels/sceneprop/scene/*`; `map` altında "Sahneler & Proplar" ile aynı klasör) + `studio/src/api.ts` | `SceneWorkspace` (Kaynaklar + Kayıt Özeti), `SceneDocument`, `SceneViewport`, `SceneModeToolbar`, `ObjectInspector`, `SceneObjectsPanel`, `AddLibraryPanel`, `SceneSettingsDialog`, `SceneSaveFlow`, `SceneDiagnostics` | Tauri dışında `ScenePreviewModel` demo ile salt-okur; doğrudan dosya yazmaz |

Not: `crates/uw_sco` ayrı crate önerisi, ileride `uw_cli`/doğrulayıcı/CI'ın `.sco` doğrulamasını Tauri bağımlılığı olmadan kullanabilmesi içindir; entegratör daha az değişiklik isterse `uw_studio::sco` modülü de aynı sözleşmeyi taşıyabilir. Karar yapım görevinin ilk adımıdır (S19 yalnız öneridir).

### 6.2 Rust veri modeli (şema — kod değil)

```text
ScoFile {
  source: ScoSource { path_hint: Option<String>, byte_len: u64, sha256: [u8;32] },
  detected: ScoDetect,                 // V0 | V2 | V3 | V4 | NotSco{reason} | Malformed{findings}
  original: Arc<[u8]>,                 // tam orijinal baytlar (değişmeyen bölümler bundan kopyalanır)
  header_raw: ByteSpan,                // v2+: magic+version (8 B); v0: boş
  version: ScoVersion,                 // V0..V4 (detected ile tutarlı)
  objects: ObjectSection {
    span: ByteSpan,                    // object_count..nesnelerin sonu (tam)
    count_raw: u32,
    records: Vec<MissionObject>,
    dirty: bool,
  },
  ai_mesh: Option<AiSection>,          // v4'te Some (boş olabilir); v2/v3'te None (v3'te artık bayt varsa ayrıca bakılır)
  terrain: Option<TerrainSection>,     // tanınan sihirle ve yapı geçerliyse Some; yoksa None
  tail: TailState,                     // EOF (temiz) | BilinmeyenArtan{span} (salt-okur) | v3TerrainSupheli{span} (salt-okur)
  findings: Vec<Finding>,              // ayrıştırma + yapısal uyarılar (kod, önem, nesne/katman bağı)
}

MissionObject {
  id: ObjectId,                        // oturum içi kararlı kimlik (dosya sırası; dosyaya yazılmaz)
  type_raw: u32,                       // 0..5 ham; bilinmeyen değer ham saklanır
  sub_id: u32,                         // SCO'daki `id` (türüne göre tablo dizini)
  unk_raw: u32,                        // opak; daima ham
  rotation_raw: [u32; 9],              // f32 bitleri ham (9 × f32 bit deseni)
  rotation: [f32; 9],                  // çözülmüş görünüm (gerektiğinde rotation_raw'tan)
  pos_raw: [u32; 3],                   // f32 bitleri
  pos: [f32; 3],
  tag_raw: Vec<u8>,                    // v2+; v0'da boş + has_tag=false
  variation_1: u32,                    // v2+? (ölçüm: v0'da entry_no var; v2+ entry_no+menu_item_no)
  variation_2: Option<u32>,            // v2+ (v0'da None)
  scale_raw: Option<[u32; 3]>,         // v3+ (v2/v0'da None → etkin (1,1,1))
  scale: Option<[f32; 3]>,
  raw_record: ByteSpan / Vec<u8>,      // orijinal kayıt baytları (değişmedikçe aynen yazılır)
  dirty: bool,
  is_new: bool,                        // dosyada yok, eklendi
}

AiSection {
  span: ByteSpan,                      // section_size alanından bölüm sonuna
  section_size_raw: u32,
  vertices: Vec<[f32; 3]>,             // çözülmüş görünüm (önizleme/teşhis)
  vertices_raw_span: ByteSpan,         // köşe float'ları (yalnız bu baytlar değişebilir: köşe taşıma)
  edges: Vec<EdgeRaw>,                 // edge_count + ham alanlar (face_count, a, b, fr, fl)
  faces: Vec<FaceRaw>,                 // k, köşeler, kenarlar, has_more, extra_raw (ham)
  topology_dirty: bool,                // true ise tüm bölüm kanonik kodlayıcıyla yeniden yazılır (kapılı)
  vertices_dirty: bool,                // true, topoloji_dirty=false ise yalnız köşe float'ları yamalanır
  opaque: bool,                        // tanınmayan k/ kodlama: ham; topoloji düzenleme kapalı
}

TerrainSection {
  span: ByteSpan,                      // magic'ten bölüm sonuna
  header_raw: HeaderTerrain,           // magic, size, num_layers, w, h (ham + çözülmüş)
  layers: Vec<TerrainLayer>,           // dosyadaki sırayla; bilinmeyen negatif spec dahil ham
}

TerrainLayer {
  spec_no_raw: i32,
  tag_raw: Vec<u8>,                    // isim ham; indeksten türetilmez
  enabled_raw: u32,
  kind: LayerKind,                     // U8 | F32Elevation | U32Color | OpaqueUnknown
  rle_raw_span: ByteSpan,              // orijinal RLE baytları (dirty değilse aynen)
  cells: Option<LayerCells>,           // çözülmüş ızgara (w×h) — düzenlenebilir türlerde
  default_fill: CellValueHint,         // hipotez: 0 / 0xFFFFFF (yalnız çözümleme/önizleme; etiketli)
  dirty: bool,
}
```

- **Varyasyon alanlarının v0'da durumu:** S18 `mab_sco_file_old.bt:17-45` ve `scn_conversation_scene` ölçümüne göre v0 kaydı 68 bayttır: `type,id,unk`, 3×3 matris, `pos[4]` (4. değer 0), `entry_no`; tag/variation_2/scale yoktur (`SCO_BICIMI.md:70`). Veri modelinde v0 kaydı ayrı `LegacyV0Record` olarak tutulur (üstteki `MissionObject` alanları türetilmiş görünüm olur; v0 yazılmaz). v0'da `tag`/`scale`/`variation_2`/AI/terrain yoktur; `pos[3]` (4. değer) ham korunur; satır düzeni diğer tipler için `[DOĞRULANAMADI]`.
- **Tür etiketleri:** 0 Prop, 1 Entry, 2 Item, 3 Unused (taramada hiç görülmedi, `SCO_BICIMI.md:86`), 4 Plant, 5 Passage. `>5` bilinmeyen ham tür olarak okunur/ korunur, UI "Bilinmeyen tür (n)" der, düzenleme (tür değiştirme) kapalı; dosyada böyle bir nesne varsa genel yazıcı ham kopyalar.
- **Bellek:** `original: Arc<[u8]>` tüm dosyayı bir kez tutar; kayıt/bölüm ham görünümleri `ByteSpan` ile işaret eder; düzenlenen kayıt/katman için ayrı `Vec`/hücre matrisi. En büyük gerçek `.sco` boyutu bu incelemede ayrıca ölçülmedi; `MAX_SCO_BYTES` önerisi 256 MB (BRF ile aynı ilke `brf.rs:27`) + hücre/nesne sayaçlarında dosya boyuna göre sıkı üst sınırlar (§6.6). Önizleme için ızgara `f32` (`w*h*4` bayt), renk `u32`, doku `u8`; birkaç yüz MB üstü dosya reddedilir/düzenleme kapalı inceleme.

### 6.3 Sürüme duyarlı alanlar ve arayüz kısıtları

| Alan / bölüm | v0 | v2 | v3 | v4 | UI davranışı |
|---|---|---|---|---|---|
| magic+version başlığı | yok | var (2) | var (3) | var (4) | Okunur; yazıcı orijinal sürümü korur |
| `type,id,unk`, 3×3, `pos[3]` | var (68 B, `pos[4]`) | var | var | var | Ortak alanlar; v0 salt-okur |
| `tag` | yok | var | var | var | v0'da gizli; v2+ düzenlenebilir (uyarılı) |
| `variation_1` (`entry_no`) | var | var | var | var | v0 salt-okur; v2+ düzenlenebilir |
| `variation_2` | yok | var | var | var | v0'da gizli |
| `scale[3]` | yok | yok | var | var | v2'de salt-okur `(1,1,1)` gösterimi ya da "bu sürümde yok"; v3+ düzenlenebilir (negatif yazımı kapılı) |
| `ai_mesh` bölümü | yok | yok | yok (gözlenen) | **daima** (boş olabilir) | AI modu yalnız v4'te; v3'te "bölüm yok"; v2/v0'da yok |
| `terrain` / ground paint | yok | nesnelerden hemen sonra, isteğe bağlı | gözlenmedi; varsa yalnız inceleme | AI'dan sonra isteğe bağlı | Zemin sekmeleri terrain varsa açık; yoksa kapalı; v3'te şüpheliyse salt-okur |
| Yazma | **hayır** | nesneler (sürüm 2 korunur) | nesneler (sürüm 3 korunur) | nesneler; AI/terrain kapılı | — |
| Otomatik sürüm yükseltme | — | yok | yok | yok | Asla; istenirse açık kullanıcı onayı + yedek + oyun testi ayrı bir "dönüştür" işi (v1 kapsamı dışı, bu tasarımda yok) |

### 6.4 Ham bölüm korumalı yazıcı sözleşmesi

**Amaç:** Dokunulmayan hiçbir bayt değişmesin; değişen yalnız hedef alanlar olsun. S18 §3.2'deki model (`SCO_BICIMI.md:200-202`) burada sözleşmeye çevrilir.

**Yazma algoritması `write(&ScoFile) -> Result<Vec<u8>, WriteError>`:**

1. **Değişmez denetimi (önkoşul):** `detected` yazılabilir sürümlerden (v2/v3/v4) olmalı; `tail == EOF`; `findings` içinde yapısal hata yok; ayrıştırılamamış bölüm yok. `dirty` işaretli alanlar yalnız modelin izin verdiği alanlar olmalı (ör. `unk_raw` asla dirty olamaz; `rotation_raw/pos_raw/scale_raw` yalnız ilgili alan düzenlenmişse).
2. **Başlık:** `original[header_raw]` aynen kopyalanır (magic/sürüm sabit; sürüm asla değişmez).
3. **`mission_objects`:** Yeni `count = records.len()` yazılır. Her kayıt sırayla:
   - `!dirty && !is_new` → `raw_record` orijinal baytları aynen kopyalanır (hiç decode/encode edilmez).
   - `dirty` mevcut kayıt → alanlar sürüme göre yazılır; **değişmeyen alanların ham `f32` bitleri korunur** (ör. yalnız `pos.x` değiştiyse `rotation_raw`, `pos_raw[1..3]`, `unk_raw`, `tag_raw`, varyasyonlar aynen); değişen alan yeni değerden `to_bits()` ile yazılır.
   - `is_new` → type, sub_id, `unk_raw` (dosyanın kendi değeri; aşağıdaki istisna), matris (9 f32), pos (3 f32), tag (uzunluk + bayt), variation_1/2 (v2+), scale (v3+) yazılır.
   - **`unk` politikası:** Mevcut dosyada her nesnenin kendi `unk_raw`'ı korunur; yeni nesne, dosyadaki ilk nesnenin (ölçümde dosya içinde sabit `SCO_BICIMI.md:88`) ham değerini alır. Dosyada hiç nesne yoksa (0 nesneli sahne) "dosyanın kendi değeri" yoktur → **ilk nesne ekleme** ayrı kapılıdır: kullanıcıya "bu dosyada örnek yok; geçici 0 yazılacak, oyun deneyiyle doğrulanmalı" onayı sorulur; `0x1337` gibi uydurma sabit asla kullanılmaz. Onay verilmezse ekleme iptal.
4. **`ai_mesh` (v4):**
   - `!topology_dirty && !vertices_dirty` → `span` orijinalden aynen kopyalanır (bölüm boyu ve tüm kenar/yüz/`has_more` baytları dahil).
   - `vertices_dirty && !topology_dirty` (P1 köşe taşıma) → `section_size` ve tüm topoloji baytları ham; yalnız değişen köşe koordinatlarının 3×`f32` baytları yeni bitlerle değiştirilir (uzunluk aynı).
   - `topology_dirty` (P2, kapılı) → kanonik kodlayıcı tüm bölümü yazar (§5.8 son madde); `section_size` yeni bayt sayısına göre hesaplanır (boyut = kendi 4 baytından sonraki bayt sayısı, `SCO_BICIMI.md:107`). Düzenleme öncesi `opaque` değilse ve tüm yüzler `k ∈ {3,4}` ise izinli.
5. **`terrain`:** Bölüm varsa: magic + yeni `section_size` (kendi 4 baytından sonraki bayt sayısı, `SCO_BICIMI.md:121`) + `num_layers` + `w,h` yazılır. Her katman sırayla:
   - `!dirty` → katmanın `rle_raw_span`'ı (varsa etkin veri baytları) ham; başlık alanları (`ground_spec_no`, `tag_raw`, `enabled_raw`) ham kopyalanır. `enabled_raw != 0` değilse RLE baytı yoktur.
   - `dirty` → spec/isim/etkinlik baytları ham + RLE kodekiyle hücre matrisinden yeniden kodlanır (§6.5).
   - `num_layers=0` ya da 0 katmanlı terrain başlığı varsa dokunulmadıkça **20 baytlık başlık aynen** korunur (`SCO_BICIMI.md:152,177`).
6. **Kuyruk:** `tail == EOF` olduğundan ek bayt yoktur; çıktı biter. `original` hiç değişmediyse (`dirty` yok) yazıcı `original`'ı döndürür (totoloji testi).

**Değişmezler (yazıcı sonrası test/kontrol):** (i) `parse(write(f)) == f` semantik olarak (tüm alanlar aynı; kirli alanların yeni değerleri); (ii) tüm `!dirty` bölümlerin (ve bölüm içindeki `!dirty` kayıt/katmanların) çıktıdaki bayt aralıkları orijinalle **SHA-256 düzeyinde aynı**; (iii) sürüm sabit; (iv) bölüm boyları `bölüm_sonu = offset(size) + 4 + size`; (v) `w*h` hücre toplamı her etkin katmanda tam; (vi) AI indeksleri aralıkta; (vii) `unk` her mevcut nesnede değişmedi; (viii) toplam bayt sayısı = başlık + nesne bölümü + (AI) + (terrain) + 0 kuyruk. Bu değişmezler hata dönerse **yazma iptal**, disk dokunulmaz.

### 6.5 RLE kodek sözleşmesi (terrain katmanları)

- **Biçim (S18):** Etkin bir katmanda `w*h` hücre tamamlanana dek bloklar: `[rle: u32 = boş hücre sayısı]`; kalan > 0 ise `[elem_count: u32] + elem_count × hücre` (`SCO_BICIMI.md:124-130`). Hücre boyutu katman türüne göre 1/4/4 bayt. "Boş" hücreler dosyada değer taşımaz; çözümleyici bunları katmanın "varsayılan" değeriyle doldurur (`0` elevation/doku; renk için hipotez `0xFFFFFF`). `elem_count == 0` kalanı azaltmaz; güvenlik için sıfır ilerleme = hata.
- **Çözümleyici:** `rle` + `elem_count` toplamı `w*h`'yi aşamaz; kalan bayt yetmezse hata; çarpım taşması denetlenir; `w,h > 0` ve `w*h` makul üst sınır (ör. dosya boyu / hücre boyu) içinde. RLE satır/sütun sırası ve `elem_count` hücrelerinin konumu: dosyadaki sıra düz ızgara (row-major) kabul edilir; PFM/PPM dönüşümündeki satır çevirme (`SCO_BICIMI.md:178`) önizleme/ dışa aktarma katmanına aittir, çözümleyici ham sırayı korur; örnek dosyayla doğrulanır `[DOĞRULANAMADI]`.
- **Kodlayıcı (yalnız `dirty` katman):** Hücre dizisini sırayla tarar; `default_fill`'e eşit ardışık hücreleri "boş" sayar → `rle` olarak yazar; araya giren boş-olmayan koşuları `elem_count + hücreler` olarak yazar. Koşu bölme sınırları (ör. uzun boş koşu tek `rle` mi bölünür mü) dosyanın gözlenen kodlamasına uyacak biçimde yapımda belirlenir.
- **Altın test (kapı):** Çalışma alanındaki tüm gerçek terrainli dosyaların (S18 ölçümü: 749 tekil terrainli dosya; 746 v4 + 3 v2 `SCO_BICIMI.md:120`) her katmanında **çöz → kodla = orijinal katman RLE baytları birebir aynı** olmalıdır. Herhangi bir dosyada fark varsa ya kodlayıcı gözlenen varyantı öğrenir ya da o dosyalar "kanonik dışı RLE" olarak işaretlenir ve yazımı engellenir (kirli katman yazımı yalnız tüm desteklenen dosyalarda test geçince açılır). Renk katmanı `mab_sco_repack.py` ile karşılaştırılmaz (oracle değil; endian hatası `SCO_BICIMI.md:176`).
- **Bilinmeyen negatif `ground_spec_no`:** `kind = OpaqueUnknown`; hücre sınırı bilinemediği için katmanın RLE'si bölüm sonuna kadar opak kabul edilir; bölüm düzenlemesi (katman ekleme/silme, diğer katmanlar dahil) güvenle yapılamazsa Teşhis: "Tanınmayan negatif katman (-N): bu dosyada zemin düzenlemesi kapalı" ve tüm terrain bölümü ham kalır. Nesne düzenlemesi etkilenmez (terrain ham kopya).
- **`enabled_raw`:** 0/1 dışı değer görülürse korunur; `!= 0` etkin sayılır; uyarı "beklenmeyen enabled değeri".

### 6.6 Güvenlik sınırları, doğrulama ve teşhis

- **Ayrıştırma güvenliği (`SCO_BICIMI.md:163`):** Tüm sayaçlar (`object_count`, `len` tag, `section_size`, `vc`, `ec`, `fc`, yüz `k`, `has_more`, `num_layers`, `w`, `h`, `rle`, `elem_count`, `elem_count`, `edge_count`) kalan bayta ve `usize`/`u64` taşmasına karşı denetlenir; her ayırma öncesi üst sınır; `rle + elem_count` toplamı `w*h`'yi aşamaz; `k` makul (3/4 dışı uyarı + sınır; aşırı büyük k hata); iç içe yapı yok; döngü başına ilerleme garantisi (sıfır tüketim = hata). Parser **panik etmez** (tüm dilimlemeler denetimli), fuzz/hata testleriyle kanıtlanır.
- **Dosya sınırları:** `MAX_SCO_BYTES` (öneri 256 MB, BRF `brf.rs:27` ile aynı gerekçe); üstünde dosya "çok büyük — inceleme kapalı" teşhisi (okuma bile reddedilir veya başlık özeti + parçalı inceleme P2). Açık oturum başına bellek bütçesi (ör. 512 MB) ve en fazla 4 açık sahne oturumu; aşımda yeni açma reddedilir ("önce bir sahneyi kapatın"). Terrain hücresi sınırı `w*h ≤ 4.000.000` (ör.) gibi makul bir üst sınır; aşarsa düzenleme kapalı inceleme.
- **Hedef yolu bekçisi:** Yalnız `root` (çalışma alanı kökü, kanonik) altında `assets/scenes/<id>.sco` biçimindeki hedefe yazılır. `id` `validate_scene_id` kurallarına uyar (`core_build_scenes.rs:81-106`). Yol normalize + kanonik ebeveyn denetimi (symlink/junction ile kök dışına veya `Module_system 1.171/` içine çıkan yol reddedilir); `ensure_write_allowed` ayrıca çağrılır (`platform.rs:139-172`). `SceneObj/`, staging, Native modül klasörü, `kit-meta/`, kit klasörü hedef olamaz; kaynak `.sco` `assets/scenes/` dışındaysa düzenleme kapalıdır (yalnız inceleme + "Projeye Al").
- **Doğrulama katmanları:** (a) *Yapısal doğrulama* — ayrıştırma sırasında: bölüm boyları, EOF, hücre toplamı, indeks aralıkları, sürüm/alan tutarlılığı; hata = düzenleme kapalı. (b) *Anlamsal doğrulama* — §6.11 listesi; her düzenlemeden sonra hızlı alt küme (ör. değişen nesneler/katman), kaydetme öncesi tam; hata = kaydet engel, uyarı = onaylı kayıt. (c) *Değişmez doğrulaması* — §6.4 sonrası; ihlal = yazma iptal + iç hata raporu. (d) *Kaydetme sonrası* — diskten yeniden oku, parser'dan geçir, SHA-256 yeni baytlarla karşılaştır (yazma sırasında başka süreç değiştirmediyse aynı; değiştiyse uyarı ve çakışma yeniden değerlendirmesi).
- **Teşhis kodları:** Kararlı kodlar + Türkçe başlık + bağlam (`object #sıra`, `layer spec_no`), ör. `SCO-W-UNK-MIXED`, `SCO-E-SECTION-SIZE`, `SCO-W-UNRESOLVED-ID`, `SCO-W-PROP-ID-ZERO`, `SCO-I-NEG-SCALE`, `SCO-W-COLOR-UNVERIFIED`, `SCO-E-AI-INDEX`, `SCO-W-AI-NONMANIFOLD`, `SCO-W-NO-TERRAIN` gibi öneri kodlar (yapımda katalog; bu belgede bağlayıcı ad listesi değil örnektir). Bulgular Teşhis sekmesinde önem sırasıyla; satıra tıkla → ilgili nesne seçilir/kameraya odaklanır ya da katman vurgulanır; hover'da alan/sebep. Sorunlar alt paneline de yansıtılabilir (P1; aynı bulgu kimliği).

### 6.7 Tauri komut sözleşmesi (öneri)

Mevcut desen: komutlar `async` + `spawn_blocking` (dosya işi), DTO `camelCase` serde (`commands.rs:232-237`; `dto.rs:65-70`). Yeni komutlar `scene_` ön ekiyle `lib.rs:55-120` listesine eklenir; ön yüz `api.ts` sarmalayıcıları. **Sahne oturumu arka uçta tutulur** (tek doğruluk kaynağı; bayt/ızgara verisi istemciye yazdırılmaz; geri al/yinele ve kirli bayraklar arka uçta tutarlı).

| Komut | Girdi | Çıktı (özet) | Not / sınır |
|---|---|---|---|
| `scene_index` | `root` | `{ project_scenes: [{scene_id, record_file, record_line, record_mode, has_source, source_rel?, version?, size?, sha256?, summary?}], orphan_scos: [...], missing_files: [...], truncated: boolean, scan_errors: [...] }` | Yalnız `assets/scenes/*.sco` + kayıt listesi (`table_project_records` içeriden veya ön yüz birleşimi); isteğe bağlı sahipsiz tarama dar ve `truncated` bilinçli; `list_files` tavanına bağlı değil. Hızlı başlık özeti veya istek üzerine tam özet |
| `scene_open` | `root`, `rel_path` veya `scene_id`, `read_only?: bool` | `{ doc_id, writable: bool, reason?, detect, version, source: {rel, abs? yalnız UI için değil}, size, sha256, summary, objects: ObjectDto[], ai: AiSummaryDto, terrain: TerrainDto, findings, capabilities: {edit_objects, edit_ai_vertices, edit_ai_topology, edit_terrain_texture, edit_terrain_color, edit_terrain_elevation, save, ...}, demo?: false }` | `scene_id` ile çağrıldığında `assets/scenes/<id>.sco` çözülür; dosya yoksa hata kodu `SCENE_FILE_MISSING` (ön yüz "İçe Al" sunar). Salt-okur çalışma alanı/`assets/scenes` dışı/v0/bozuk → `writable=false` + `reason` + `findings`. `capabilities` dalga bayraklarıdır; dalga A'da `save=false`, tüm edit'ler `false` |
| `scene_close` | `doc_id` | `{}` | Kirli belge için ön yüz guard'ı çağırır; arka uç yalnız kapatır |
| `scene_refresh` | `doc_id` | güncel `summary`, `findings`, `dirty`, `can_undo/redo` | Kayıt listesi/çalışma alanı değişince |
| `scene_apply` | `doc_id`, `op: SceneOp` | `{ changed_ids?, summary_delta?, dirty, undo_label?, redo_cleared, findings_delta? }` | Semantik işlemler: `BeginDrag`/`DragTo`/`EndDrag` (gizmo/sürükleme; tek tarihçe kaydı), `SetFields {id, fields}`, `SetPositions {ids, ...}`, `Rotate {ids, axis, degrees}` / `ResetRotation`, `Scale {ids, ...}` / `ResetScale`, `AddObjects {items: [{template, matrix, scale?, pos, variation...}]}`, `DeleteObjects {ids}`, `DuplicateObjects {ids, offset}` / `PasteObjects {clipboard, at}`, `Randomize {ids, rotation?: [min,max], scale?: [min,max], seed}`, `SnapToGround {ids}`, `Undo`/`Redo` ayrı komut değil `scene_undo`/`scene_redo`; Dalga C: `TerrainStroke {layer, mode, samples[], radius, weight, hardness, ...}` (stroke id + begin/append/end ya da tek çağrı), `AiMoveVertices {ids, delta}` (P1), `AiTopology {op, selection...}` (P2, kapılı) | Geçersiz işlem `Err` (Türkçe mesaj + kod) döndürür, model değişmez. Metin/drag ayrıntıları DTO |
| `scene_undo` / `scene_redo` | `doc_id` | `{ changed_ids?, dirty, label?, can_undo/redo, summary? }` | Tarihçe boşsa `can_undo=false`; `Ctrl+Z/Y` bağlamı. S28 global komut yığını gelince bunlar aynı arayüzü uygular (§6.8) |
| `scene_preview` | `doc_id` | `ScenePreviewDto` (özet: transformlar base64 `f32`, ızgara yüksekliği base64 `f32`, doku katmanları `u8` base64, renk `u32` base64, AI köşeleri/kenarları/yüzleri, sürüm) | Büyük ikili base64 (mevcut `BrfMeshDetail` deseni `lib.rs:613-637`); düzenleme sonrası tamamen ya da `scene_preview_delta {changed}` ile kısmi tazelenir. Ön yüz `ScenePreviewModel`'e çevirir |
| `scene_validate` | `doc_id` | `{ findings: Finding[], ok: boolean }` | Tam doğrulama; `scene_apply`/`scene_save` da içeriden koşturur |
| `scene_save` | `doc_id`, `expected_sha256` | `{ ok, bytes_written, sha256, backup_rel, findings, saved_at }` veya `Err` (`SCENE_CONFLICT` + disk sha/size) | Sıra: doğrula (hata→dur) → yazıcı ile aday bayt → adayı yeniden ayrıştır + değişmez kontrolü → disk güncel sha == `expected_sha256` değilse `Err(SCENE_CONFLICT)` → yedek → atomik yaz → diskten doğrula → oturumun `base_sha`'sını güncelle, dirty temizle, tarihçeyi koru |
| `scene_backup_list` | `root`, `scene_id` | `[{backup_id, saved_at, size, sha256, version?, reason, object_count?}]` | `.uw-studio/backups/scenes/<id>/` + üst veri JSON (`HARITA_ATOLYESI.md:61` `.uw-studio/backups` geleneği); bozuk üst veri atlanır/gösterilmez |
| `scene_restore_backup` | `doc_id?` veya `root, scene_id`, `backup_id`, `expected_sha256` | `{ ok, sha256, new_backup_rel }` | Mevcut dosya önce yedeklenir; yedek baytları doğrulanır (ayrıştırma raporu; `force` olmadan bozuk yedek reddedilir); atomik yaz; açık oturum varsa oturum yeniden yüklenir veya kapatılır |
| `scene_import` | `root`, `scene_id`, `src_path`, `expected_target_sha?` | `{ target_rel, sha256, version, summary, backup_rel? }` | Kaynak dışarıdan okunur, ayrıştırılır (gerçek SCO değilse reddedilir veya "yine de kopyala" yalnız açık onayla? karar: **reddet**; `.sco` olmayan metin stub için "SCO değil" hatası ve sebep). Hedef `assets/scenes/<id>.sco`; varsa `expected_target_sha` ile çakışma denetimi + yedek. `id` doğrulanır |
| `scene_edit_mode_probe` | `root`, `scene_id`, `exe_path`?, `module_name`? | `{ source: {rel, exists, sha256, version}, installed: {path, exists, sha256, version?}, exe_found, module_dir_found, module_ini_found, changed: bool, after_launch_changed: bool }` | Köprü: kaynak `assets/scenes/<id>.sco` + kurulu `dirname(exe)/Modules/<mod>/SceneObj/scn_<id>.sco` (`play/index.tsx:489-511` deseni). Yol yoksa `installed.exists=false` + açıklama. Ağır tarama yapmaz (yalnız iki dosya stat/hash). İzleme poll'u 2 sn (Tauri tarafında da arka plan görevi olabilir; sade Tauri komutu) |
| `scene_edit_mode_adopt` | `root`, `scene_id`, `baseline_sha`, `source: "installed" \| "source"` | `{ imported: bool, backup_rel?, sha256, summary, diff: {objects_delta, transforms_changed, version_from, version_to} }` | Edit Mode'un yazdığı dosyayı proje kaynağına içe alır: diskteki kaynağın sha'sı `baseline_sha` değilse çakışma; yedek + atomik yaz (ham bayt kopyası; içeriği değiştirmez); açık oturum varsa yeniden yükle |
| `terrain_code_decode` / `terrain_code_encode` | `hex: String` / `fields: {...}` | `TerrainCodeDto { fields, hex, valid, errors[] }` | Saf hesap; `SceneObj.html` bit tablosuyla doğrulanır; UI istemci tarafında da çağırabilir (komut aynı doğrulukta tek kaynak) |
| `scene_file_stat` *(alternatif basit)* | `path` | `{ exists, size, mtime_ms, sha256 }` | Edit Mode izleme için; yalnız çalışma alanı/kurulu modül yolu sınırıyla (keyfi dosya okuma yok) |

**Var olan komutların kullanımı:** `table_project_records` (sahne/prop/item kayıtları), `table_save_record_fields` (sheet settings `terrain_code`/kayıt alanları — dalga B/P1), `atlasTableEntries` (`scene_props`, `items`, `flora_kinds` deneysel), `launch_exe` (köprü), `runBuild`/`run_job` (Derle), `parse_brf_summary`/`parse_brf_mesh` (mesh çözümü), `read_image_data_url`/`convert_image_to_png_data_url` (doku önizleme), `read_log_tail` (Play logu), `list_files` (yalnız BRF dosya keşfi/yedek gösterme gibi ikincil işlerde, `truncated` kontrol edilerek). Yeni komutlar mevcut komutları yeniden yazmaz; onları çağırır/onlarla aynı yardımcıları kullanır.

### 6.8 Undo/redo, oturum ve taslak

- **Komut geçmişi (belge başına):** `Vec<HistoryEntry>` + `cursor`; her giriş `{ id, label_tr, affected: SectionMask + ObjectIds/LayerIds, undo_patch, redo_patch }`. Seyrek delta (nesne alanları: eski/yeni değerler; fırça: değişen hücreler veya tam katman anlık görüntüsü; AI: köşe/alan deltaları). Sınır: en fazla **128 adım** ve belge başına **128 MB** delta bütçesi (HARITA_ATÖLYESİ §4.13'teki 128 adım/128 MB ile aynı ölçü, `HARITA_ATOLYESI.md:60`); aşınca en eski adımlar düşer (kullanıcıya "geçmiş sınırı: en eski adımlar atıldı" bilgisi). Yeni komut `cursor`'dan sonrakileri siler (redo temizlenir).
- **Birleştirme:** Sürükleme/gizmo tek `BeginDrag…EndDrag` = 1 giriş; fırça darbesi = 1 giriş; sayısal alan yazımı `Enter`'da 1 giriş; art arda aynı alanı hızlı değiştirme 1 sn içinde birleştirilmez (net ve öngörülebilir); `tümüne uygula` ve `randimize` tek giriş.
- **Kirli bayrak:** Oturumun `saved_cursor` (son başarılı kaydetmeden sonraki konum) ile `cursor` farkı `dirty`'dir; kaydedince `saved_cursor = cursor`; geri alıp tam kaydedilmiş noktaya dönmek `dirty=false` yapar. Kayıtlı noktadan geri alınan komutlar da geçmişte kalabilir; `dirty` yalnız konuma bakar. Bölüm `dirty` bayrakları: bir bölümdeki tüm alanlar orijinal değerine döndüyse (bytes/ hücreler eşitse) `dirty=false` yapılır; yazıcı yalnız gerçekten farklı bölümü yeniden kodlar.
- **S28 uyumu:** `SceneDocument` komut geçmişi önce arka uç oturumunda tutulur (bayt/ızgara bütünlüğü için); dışarıya `scene_undo`/`scene_redo`/`scene_apply` ve etiketli giriş özeti verir. S28'in ortak komut yığını geldiğinde Sahne Atölyesi bu yığını bir adaptörle kullanır (her sahne komutu S28 `Command` arayüzünü uygular; geri/yinele S28 düğmeleri ve `Ctrl+Z/Y` aynı yere gider; diğer atölyelerle `Ctrl+Z` bağlam önceliği etkin panele göredir `YERLESIM.md:627-631`). S28 öncesi yerel geri al/yinele düğmeleri ve kısayolları çalışır; global komut yığını yoksa Sahne Atölyesi kendi yığınını kullanır.

### 6.9 Güvenli kaydetme akışı, yedek, çakışma, geri yükleme, içe alma

**Kaydetme sırası (`scene_save`; dalga B'den itibaren):**

1. **Ön kontrol:** Oturum açık ve yazılabilir olmalı; hiç değişiklik yoksa yine de "Kaydedildi (değişiklik yok)" dönebilir. Tam doğrulama (`scene_validate`): **hata** varsa kaydetme engellenir; hata listesi Teşhis'te açılır; kullanıcı düzeltmeye yönlendirilir. **Yalnız uyarı** varsa diyalog: "N uyarı var — [Uyarılara Git] [Yine de Kaydet (yedekli)] [Vazgeç]"; varsayılan Vazgeç.
2. **Aday bayt üretimi:** Saf çekirdek `write(&ScoFile)` (yalnız kirli bölümler yeniden kodlanır). Değişmez kontrolü (§6.4) aday baytlar üzerinde koşturulur: adayı yeniden ayrıştır, `!dirty` bölüm/kayıt/katman aralıklarının bayt eşitliğini orijinalle doğrula (SHA-256/aralık karşılaştırması), sürüm sabit, bölüm boyları tutarlı, EOF tam. Herhangi bir ihlal = iç hata; disk dokunulmaz, kullanıcıya "iç doğrulama başarısız, dosya değişmedi" + hata ayrıntısı/konsol logu.
3. **Çakışma (TOCTOU) denetimi:** Hedef dosya diskten taze okunur; yoksa (silinmişse) "dosya diskte yok — yeniden oluşturulsun mu? [Evet, yedeksiz oluştur] [Vazgeç]" (silinmiş dosya kayıt varsa yazma onayı). Varsa `sha256(disk) == expected_sha256` değilse `SCENE_CONFLICT` + disk özeti ön yüze döner → diyalog (Kroki 4): **[İçe Al]** (diskteki hâli oturuma yükle; kirli değişiklikler için "önce taslağı kaydet/at" seçenekli ikinci onay), **[Benimkini Yedekleyip Üzerine Yaz]** (diskteki hâli yedek klasörüne kopyalar, sonra adayı yazar — böylece dış değişiklik kaybolmaz), **[İptal]** (varsayılan). Edit Mode aynı anda yazmışsa bu pencere onu yakalar.
4. **Yedek:** Yazmadan hemen önce mevcut disk içeriği `sha,size` ile **yedek klasörüne kopyalanır**: `.uw-studio/backups/scenes/<id>/<YYYYMMDD-HHmmss-SSS>-<sha8>.sco` + yanında aynı adlı `.json` (`{saved_at, reason: "save", source_rel, size, sha256, version, object_count, app_version}`). Yedekleme kopyalama atomiktir (geçici dosya + rename); kopyalama başarısızsa **kaydetme iptal** ("yedek alınamadı; dosyaya dokunulmadı"). Saklama: sahne başına en yeni **20** yedek (sabit; ayarlardan değiştirilebilir P2); silinen eski yedekler yalnız kendi yedek klasörümüzden silinir (kullanıcı dosyası değildir). Yedek klasörü `.uw-studio/` gizli olduğundan derleyici kaynak taramasına/`assets/scenes/` `unused` uyarısına girmez (`KARARNAMELER.md:354-355` gizli klasör kuralı; `HARITA_ATOLYESI.md:61` aynı `.uw-studio/backups` geleneği).
5. **Atomik yazım:** Aday baytlar hedefle aynı klasörde geçici dosyaya yazılır, `sync_all`, hedefin üzerine `rename` — mevcut `write_file_atomically` deseni (`platform.rs:198-235`) kullanılır; yazma öncesi `ensure_write_allowed` + sahne yolu bekçisi. (Windows'ta mevcut kod `std::fs::rename` ile üzerine yazmayı kullanıyor; yedek zaten alındığından ek "yan ada taşı" gerekmez; yine de `rename` başarısızsa geçici dosya silinir, hedef eski hâliyle kalır.) Hata durumları: izin reddi, disk dolu, dosya başka süreçte açık (Windows paylaşım ihlali) → açık mesaj, bellek/oturum korunur, taslak yazılmaya devam eder.
6. **Yazma sonrası doğrulama:** Hedef diskten okunur; SHA-256 aday baytlarla karşılaştırılır; ayrıştırılır; değişmezler yeniden doğrulanır. Fark varsa (başka süreç araya girdi) oturum `base_sha` güncellenmez; kullanıcıya çakışma/uyarı. Başarılıysa oturum `saved_cursor=cursor`, `base_sha=yeni sha`, dirty temizlenir; yedek/son kayıt zamanı durum şeridinde; dosya izleyici (Explorer/başka paneller) ve kaynak özetleri tazelenir; derleme gerekmez ama `Derle` düğmesi kullanıcıya hatırlatılır.
7. **Hedef kısıtı:** Yalnız `assets/scenes/<id>.sco` (proje kaynağı). Staging `SceneObj`, kurulu modül `SceneObj`, Native, `Module_system 1.171/`, `kit-meta/` **asla** yazılmaz (`core_build_scenes.rs:17-19,36-38`; `AGENTS.md` Kural 4). Edit Mode'un yazdığı kurulu `SceneObj` yalnız okunur ve içe alınır (§6.10).

**Yedekten geri yükleme:** `scene_backup_list` yedekleri zaman, boyut, sha, sürüm, neden (`save`/`editmode-import`/`restore` öncesi) ile listeler; seçili yedeğin kısa fark özeti (nesne sayısı ±, sürüm, AI/terrain varlığı; ayrıntılı diff P1) gösterilir. `[Geri Yükle]` → mevcut dosya önce yedeklenir → seçili yedek baytları ayrıştırılıp doğrulanır (bozuksa reddedilir; "ham kopya olarak geri yükle" yalnız açık ikinci onayla ve yine yedekli) → atomik yaz → açık oturum yeniden yüklenir (kaydedilmemiş değişiklik varsa önce guard: kaydet/at/iptal) → diskten doğrula. Yedekten geri yükleme de bir "neden: restore" yedeği bırakır (geri dönüşü mümkün kılar).

**İçe alma (`scene_import`):** Harici bir `.sco`'yu `assets/scenes/<id>.sco`'ya alma (ör. başka modülden/Edit Mode'dan gelen ya da "kayıt var/dosya yok" durumunu doldurma). Kaynak okunur (boyut sınırı), ayrıştırılır: geçerli v0/v2/v3/v4 ise sürüm/nesne özeti raporlanır; "SCO değil (metin)" (ör. `j5_yard.sco` stub'ı) reddedilir ve sebep açıklanır. Hedef varsa açık onay + yedek + çakışma denetimi (`expected_target_sha`); kopyalama bayt-aynı yapılır (dönüştürme yok). Eşleşen `new scene` kaydı yoksa kullanıcıya "bu dosya için `new scene` kaydı yok — Kayıt Atölyesi'nde oluşturun ya da mevcut kaydın id'sini eşleyin" ipucu; Studio kendiliğinden `.uw` kaydı yazmaz (kayıt yazımı Kayıt Atölyesi'nin kanonik işi; varsa oradan yönlendirme).

**Yeni Sahne sihirbazı (P1):** Kayıt yarısı: `new scene <id> like <native>` kaydını Kayıt Atölyesi'nin kanonik yeni-kayıt yolu oluşturur (S05/S06 kapsamı; bu tasarım yeni bir `.uw` yazıcısı icat etmez). Dosya yarısı: (a) **İçe Al** (gerçek bir `.sco` seç; önerilen), (b) **Edit Mode'da oluştur** (yönerge; `sf_generate` uyarısı: derleyici henüz istisna tanımıyor `core_build_scenes.rs:23-27`), (c) **Boş v4 şablon** yalnız dalga B yazıcısı altın testleri + CHECKUP "boş v4 SCO oyun tarafından açılıyor" kanıtından sonra, açık "deneysel" onayıyla ve `unk` için dosyada örnek yok uyarısıyla; varsayılan gizli/kapalı. `assets/scenes/<id>.sco` yazımı aynı güvenli yazıcıdan geçer (yedek/atomik/doğrulama).

### 6.10 Edit Mode köprüsü ("Oyunda Dene", izleme, eski `.sco`'yu yeniden kaydetme)

**A. "Oyunda Dene (Edit Mode)" düğmesi (dalga A'da da var):**

- **Ön koşul kontrolü (Play paneliyle aynı kaynak):** exe yolu `localStorage` `"uw-play-exe"` (`play/index.tsx:29,355`); boşsa "Önce Oyna panelinde oyun exe'sini seçin" + `[Oyna panelini aç]`. Modül adı varsayılanı `baseName(workspace)` (`:356`); kullanıcı Play panelinde değiştirdiyse köprüde de aynı değer kullanılsın diye modül adı alanı gösterilir (varsayılan aynı; Play paneliyle ortak ayar P1). `scene_edit_mode_probe` ile `dirname(exe)/Modules/<mod>/SceneObj/scn_<id>.sco` ve `module.ini` varlığı, kaynak `.sco` sha'sı, kurulu sha'sı okunur.
- **Durum çizelgesi (diyalogda adım adım):** 1) Proje derlensin/kurulsun (değişiklik varsa önce `Kaydet` + `Derle`; `Derle` düğmesi mevcut derleme işini çağırır; `uw build` kurulu modüle yazar — Play paneli `:7-10` notu). 2) Launcher'da **"Allow Edit mode" / "Enable Edit Mode"** işaretli olsun; pencere modu önerilir (`sahne.md:60-62`). 3) Oyunu başlat: `api.launchExe(exe, ["-mod", mod], dirname(exe))` — Play panelinin `launch` çağrısıyla aynı argüman/çalışma dizini kuralı (`play/index.tsx:450-454,682-684`); köprü Play panelinin kendi oturum/log izleyicisini taklit etmez, exe'yi başlatır ve kullanıcıya "Oyna panelinden günlüğü izleyebilirsiniz" der. 4) Oyun içinde ilgili sahneye gir (hangi menüyle girileceği moda/mission template'e bağlıdır; **belirli sahneye doğrudan atlama bu tasarımda yoktur** `[DOĞRULANAMADI]`; ileride bir test mission template/`uw test --scene` tohumu J-3 kanıtıyla eklenebilir). 5) `Ctrl+E` ile Edit Mode'a gir; sağ üstte Edit Mode göstergesi. 6) Değişiklikler yalnız Edit Mode'dan **çıkarken** kaydedilir (`sahne.md:84`); çıkarken kaydet; çıkmadan çökmek/çıkmak tüm değişiklikleri kaybeder (uyarı gösterilir). 7) Studio'ya dön: köprü `scene_edit_mode_probe` ile kurulu dosyanın sha'sının başlangıçtan farklı olup olmadığını kontrol eder (veya izlemeye devam eder — aşağıdaki izleyici).
- **Edit Mode izleyici (P0/P1):** Köprü başlatıldığında hedef kurulu dosyanın başlangıç sha'sı kaydedilir; sahne belgesi açıkken 2 saniyede bir `scene_edit_mode_probe` (veya hafif `scene_file_stat` kurulu yol için) yoklanır. Kaynak `.sco` ve kurulu `.sco` ikisinden biri değişirse (önce başlangıçtan farklı olan; kaynak değiştiyse dış araç) üstte/uyarı penceresinde: **"Edit Mode değişikliği algılandı — `Modules/<mod>/SceneObj/scn_<id>.sco` değişti. `assets/scenes/<id>.sco`'ya içe alınsın mı? [İçe Al (yedekli)] [Yoksay] [Farkı Gör]"**. `[İçe Al]` = `scene_edit_mode_adopt`: kaynak dosya yedeklenir (neden `editmode-import`), kurulu dosyanın baytları `assets/scenes/<id>.sco`'ya atomik yazılır; sonuç ayrıştırılır, sürüm/nesne sayısı/sha raporlanır; açık Studio oturumu varsa **eski kirli değişiklik uyarısı** ile yeniden yüklenir (kirliyse önce "kendi değişikliklerini yedekle/at" seçeneği; aksi halde dış değişiklik ezilmez). `[Yoksay]` yeni baseline'ı günceller (bir kez yoksay; tekrar değişirse yeniden sorulur). `[Farkı Gör]` P1: iki SCO modelinin özet farkı (nesne ±, dönüşüm değişen sayısı, AI/terrain varlığı; ayrıntılı alan diff P2).
- **Eski `.sco`'yu Edit Mode'da yeniden kaydetme (v0 ve istenirse v2/v3):** v0 salt-okur açıldığında (Kroki 3) üst bantta yönlendirme + `[Oyunda Dene]` (aynı köprü; kurulu modülde eski dosya varsa Edit Mode onu açar ve kaydederken oyunun ne yazacağı `[DOĞRULANAMADI]`). Edit Mode yazdıktan sonra izleyici yeni dosyayı önerir; içe alma yedekli yapılır **ve eski dosya yedeği ayrı "eski sürüm" etiketiyle saklanır**; yeni dosyanın sürümü raporlanır (ör. v4'e yükseldiyse "Edit Mode v0 → v4 yükseltti; yedekten geri dönülebilir"). Studio kendi başına sürüm yükseltmez. v2/v3 sahneler için bu yol isteğe bağlıdır; Studio onları kendi sürümünde düzenleyebilir (dalga B).
- **Kurulu yol çözülemezse:** `installed.exists=false` ise "Modül kurulu görünmüyor; önce Derle (kurulum) ya da Oyna panelindeki modül adını kontrol edin" + Edit Mode'un başka bir yola yazıp yazmadığını kullanıcıya sorma yerine, kaynak dosyanın izlenmesi (`scene_edit_mode_probe` her iki yolu da hash'ler) sürer: kullanıcı oyunun yazdığı dosyayı elle seçebilir ("Değişen dosyayı seç" — yalnız `.sco` uzantılı, çalışma alanı veya oyun klasörü altı; keyfi okuma değil `scene_import` kaynağı gibi doğrulanır).
- **Köprünün sınırı:** Köprü oyunu değiştirmez, motor ayarlarını (launcher "Allow Edit mode") otomatik açmaz (launcher ayarı dışarıdan yazılmaz; kullanıcıya talimat verilir), oyun içinde tuşa basmaz, ekranı okumaz. Yalnız başlatma + yönlendirme + dosya izleme + güvenli içe alma yapar. Otomatik sahne atlama/launcher ayarı yazma P2/P1 araştırma konusudur ve bu tasarımda taahhüt edilmez.

### 6.11 Doğrulayıcı bulguları (anlamsal)

| Bulgu | Önem | Koşul / kanıt | Kaydetmeye etkisi |
|---|---|---|---|
| Yapısal: bölüm boyu uyuşmazlığı, kesik dosya, kuyruk baytı, hücre toplamı ≠ `w*h`, AI indeks aralığı dışı, bilinmeyen `k` (3/4 dışı uyarı/hata) | Hata (k=3/4 dışı uyarı; düzenleme kapalı) | `SCO_BICIMI.md:163,112-116,121-129` | Yapısal hata varsa dosya salt-okur; düzenleme/kayıt yok |
| Tanımsız prop/item/flora `id` (türün tablosunda yok) | Hata/uyarı: prop/item için **hata** (kaydet engel) veya kullanıcı bilinçli "yine de kaydet" ile uyarı; varsayılan öneri: **hata** (motor nesneyi bulamaz; `SCO_BICIMI.md:87,180`) | Tablo çözümü proje + Native/atlas; tablo çözülemiyorsa (ör. Native yok) "çözülemedi — doğrulanamadı" bilgisi (hata değil) | Çözülebilen tanımsız id = hata; çözülemeyen tablo = uyarı/bilgi |
| id = 0 prop/plant/item (entry/passage normal) | Uyarı | `SCO_BICIMI.md:87` (prop'ta hiç 0 yok; plant 11.416, item 95) | Onaylı kayıt |
| Tag boş (prop/item/plant) veya tag ile kayıt id'si uyuşmuyor (harf duyarlı) | Bilgi/uyarı | `SCO_BICIMI.md:98`; tag bilgilendirici, motor id kullanır | Bilgi; uyarı onaylanabilir |
| Aynı ad farklı büyük/küçük harf (ör. `spr_CastleGate` / `spr_castlegate`) | Uyarı | `SCO_BICIMI.md:98,180` | Uyarı |
| Ölçek bileşeni sıfır / çok küçük (`|s| < 1e-4`) veya NaN/sonsuz | Hata | Gerçek veride sıfır yok `SCO_BICIMI.md:102`; NaN/sonsuz yok `:89` | Hata (kaydet engel) |
| Negatif ölçek mevcut | Bilgi | 2.705 nesne `SCO_BICIMI.md:102`; davranış `[DOĞRULANAMADI]` | Bilgi; yazma kapısı |
| Matris satır/ sütun normu 1'den sapıyor (dokunulmamış mevcut veri) | Bilgi | `SCO_BICIMI.md:89` (örnekte norm 1) | Bilgi (mevcut veri korunur); kullanıcı yeni döndürmede normalize edilir |
| Bilinmeyen nesne türü (>5) veya tip 3 | Uyarı | `SCO_BICIMI.md:86` (tip 3 hiç görülmedi) | Onaylı kayıt; tür değiştirme kapalı |
| Varyasyon alanı tip için beklenmedik biçimde sıfır dışı (ör. prop `variation_2` 901 nesne) | Bilgi (yorumlanmaz) | `SCO_BICIMI.md:100` | Bilgi |
| AI: non-manifold kenar, sınır kenarı, çözülmüş parça, sıfır alanlı yüz, zemin altı köşe (yükseklik katmanı varsa), sınır dışı köşe | Uyarı (zemin altı/sınır dışı uyarı; non-manifold uyarı) | `SCO_BICIMI.md:112-116`; `sahne.md:150,186` | Uyarı (onaylı kayıt); yapısal hatalar ayrı |
| AI köşesi taşımada `face_count=-1` / `has_more=1` mevcut | Bilgi ("ham korunuyor") | `SCO_BICIMI.md:112-113,175` | Bilgi; topoloji düzenleme kapalıysa neden |
| Tanınmayan negatif `ground_spec_no` | Uyarı + zemin düzenleme kapalı | `SCO_BICIMI.md:154` | Nesne kaydına engel değil; terrain ham |
| 0 katmanlı terrain başlığı (`num_layers=0`) | Bilgi ("boş terrain başlığı korunuyor") | `SCO_BICIMI.md:152,177` | Korunur |
| Renk katmanı var (yorum doğrulanmadı) | Bilgi/uyarı ("renk hücreleri ham `u32`; kanal sırası doğrulanmadı") | `SCO_BICIMI.md:145-146,155` | Bilgi; boyama kapalı |
| Katman adı spec ile bilinen adla uyuşmuyor | Bilgi (isim ham korunur, indeksten türetilmez) | `SCO_BICIMI.md:153` | Bilgi |
| `enabled_raw` 0/1 dışı | Uyarı | S18 gözlenen 0/1 `SCO_BICIMI.md:123` | Uyarı |
| İç mekân `sf_indoors` ve terrain bölümü var (çelişki) / dış mekân `sf_indoors` yok ve terrain yok | Bilgi ("yaratıcı içerik eksik olabilir; tercihe bağlı") | Sahne kaydı `scenes.toml:14-20,50-53` | Bilgi |
| `sf_generate` var, kayıt `.sco` dosyasız / boş v4 şablon | Uyarı ("derleyici `.sco` zorunlu tutuyor; J-3 kanıtı yok") | `core_build_scenes.rs:23-27` | Bilgi (dosya yoksa kaydetme yok; sihirbazda uyarı) |
| Derleme/oyun uyumu: `assets/scenes/` dışı eşleşmeyen `.sco`, kayıt var dosya yok | Uyarı (Kaynaklar listesinde) | `core_build_scenes.rs:20-30` | Kayıt özeti uyarısı |
| Değişmez ihlali (yazıcı sonrası) | İç hata | §6.4 | Yazma iptal, disk değişmez |

Bulgular Teşhis sekmesinde kod/önem/nesne-ya da-katman bağlantısıyla listelenir; tıklama seçer/odaklar; kaydetme diyaloğu hata/uyarı sayılarını gösterir (Kroki 4). Doğrulayıcı, yazıcı değişmezlerinden ayrıdır: yazıcı değişmezleri **her zaman** katıdır (dahili `Result`), anlamsal bulgular kullanıcıya yönelik önerilerdir.

### 6.12 Altın testler ve kabul ölçütleri (yapım dalgaları için)

**Çekirdek birim/altın testleri (dalga B ilk iş; kod yazılmadan önce test iskeleti):**

1. **Tüm gerçek dosyalarda `parse → write` bayt-aynı:** S18'in ölçüm kümesindeki erişilebilen 1.028 tekil `.sco` (v4 1.020, v2 5, v3 1, v0 1, metin stub 1) — v0/metin için "yazılamaz/salt okur" doğrulanır; v2–v4 tekil 1.026 dosyanın tamamında dokunulmadan yazınca **bayt bayt aynı** (SHA-256 eşit). Çalışma alanında dosyalar yoksa sentetik fikstür seti (v4 nesneli + AI iki kodlama + terrain 13/12/0 katman, v3, v2 terrainli/terainsiz, v0, bozuk/kesik/kuyruk) aynı testleri koşar; gerçek dosya testi CI'da korpus varsa koşar, yoksa korpus-skip + sentetik zorunlu.
2. **Tek alan değişince yalnız hedef bölüm:** ör. bir v4 dosyasında nesne `pos.x` değiştir → yazıcı çıktısında başlık, AI bölümü, terrain bölümü ve diğer nesnelerin baytları orijinalle aynı; yalnız o kaydın 4 baytlık `pos.x`'i değişmiş. Aynı test v2 (terrain ham), v3, AI köşe taşıma (yalnız köşe float'ları), terrain tek katman (yalnız o katman RLE'si; diğer katmanlar + başlık aynı).
3. **Sürüm koruma:** v2 dosyası düzenlenip yazılınca başlık sürümü 2 kalır; v3 → 3; v4 → 4. v0 yazma reddi.
4. **`unk`/`has_more`/`fc=-1`/negatif ölçek/0 katman/renk ham:** İlgili gerçek dosya kopyalarında (geçici klasörde) nesne düzenlemesi sonrası bu alanların baytları aynı; yeni nesnede `unk` dosyanın değeri; 0 nesneli dosyada ilk ekleme onay kapısı.
5. **RLE kodek:** tüm gerçek terrain katmanlarında çöz→kodla bayt-aynı; sentetik 13/12/0 katman; taşma/kesik/sıfır-ilerleme hataları.
6. **Bozuk/kesik/çok büyük dosya reddi:** güvenlik sınırı testleri; parser panik etmez; bellek aşımı yok (sayaçlar dosya boyuna karşı doğrulanır).
7. **Oracle çapraz okuma (kod kopyalamadan):** `mab-tools/mab_sco_unpack.py` (Unlicense; test ortamında Python 3, depoya gömülmez) gerçek dosyalardan birinde/ birkaçında bizim çözümümüzle aynı nesne/AI/terrain değerlerini veriyor mu; `repack` ile bayt eşitliği **beklenmez** (S18 5/6 farkı). Karşılaştırma testi isteğe bağlı ortam testi; ana kapı kendi round-trip ve değişmez testlerimizdir.
8. **Yazıcı fikstürü metin stub:** `j5_yard.sco` "SCO değil (metin)" sınıflanır, yazma reddi; derleyici bayt kopyalamaya devam eder (bu iş derleyiciye dokunmaz).
9. **Yedek/atomik/çakışma testleri (geçici klasör):** kaydet → yedek oluşur; disk değişmişse `SCENE_CONFLICT`, disk dokunulmaz; "üzerine yaz" yedekli çalışır; geri yükleme önce mevcut durumu yedekler; atomik yazım hatası simülasyonunda (geçici dosya oluşturulamaz/rename hata) hedef eski hâliyle kalır; hedef `assets/scenes` dışına/kit'e çıkan yollar reddedilir; yedek klasörü 20 sınırında budanır.
10. **DTO/komut testleri:** `scene_open` → `scene_apply` → `scene_undo` → `scene_save` uçtan uca geçici projede; oturum kapanınca temizlik; aynı dosya ikinci oturum kilidi; salt-okur çalışma alanında tüm edit/save `Err`.
11. **Ön yüz:** mevcut Studio'da ön yüz birim test altyapısı yoktur (`YERLESIM.md:37`; `package.json` yalnız dev/build/preview/tauri — `genel_yapi.md:20,43`); en az `npx tsc --noEmit` + gerçek Tauri penceresinde elle duman (sahne aç, 3B görüntüle, seç, mod değiştir, kaydet/geri al, çakışma, HTTP demo) kabul ölçütüdür; vitest/Playwright eklenirse (S5-M) bu senaryolar otomatikleşir.

**Oyun deneyi kapıları (docs/CHECKUP.md önerileri; bu görev CHECKUP'a yazamaz, yapım görevleri ekler):** S18 §6'daki 6 deney (J-3 gerçek SCO ile derleme+giriş; v0/v2'yi Edit Mode'da kaydetme sürümü; `unk`/`has_more`/`fc=-1`; negatif ölçek aynalama; renk katmanı round-trip; 0 katmanlı terrain/boş AI) + bu tasarımın ek deneyleri: (7) dönüş geleneği: X/Y/Z ve U eksen döndürmeleri, matris uygulama yönü, `R` sıfırlama; (8) Studio'nun yazdığı tek nesne değişikliği (konum/ölçek/varyasyon) oyunda aynı görünüyor + AI mesh/terrain bölümleri bozulmamış; (9) Edit Mode'un yazdığı dosyanın Studio köprüsüyle içe alınması ve kaynak/kurulu yolun doğrulanması; (10) AI köşe taşıma sonrası asker yolu; (11) topoloji düzenleme (kanonik kodlayıcı) sonrası asker yolu; (12) zemin fırçaları (yükseltme/doku) sonrası oyun içi görünüm ve `Smooth/Level` davranışı; (13) dış mekân terrain code çözümleyici/üretici referansı.

---

## 7. Edit Mode parite matrisi ve eksik listesi (P0/P1/P2)

### 7.1 Yetenek matrisi (hedef)

| # | Yetenek (Edit Mode / ölçü) | Bugün (`[KOD]`, `[DENETİM]`) | Hedef | Dalga / öncelik | Kanıt |
|---|---|---|---|---|---|
| 1 | Zemin doku boyama (katman, yarıçap, ağırlık, sertlik) | Yok | Zemin Dokusu modu: mevcut katman `u8` fırça + RLE yazımı | C / P1 | `sahne.md:143`; `SCO_BICIMI.md:132-153` |
| 2 | Zemin yükseltme (Yukarı/Aşağı/Smooth/Level) | Yok | Zemin Yükselt modu: `f32` ızgara fırça; heightmap içe/dışa P2 | C / P1 | `sahne.md:71,144`; `SCO_BICIMI.md:145` |
| 3 | Zemin renk boyama | Yok | Zemin Rengi modu: `u32` ham; **yazma CHECKUP #5 sonrası** | C / P1 (kapılı) | `sahne.md:69,145`; `SCO_BICIMI.md:145-146,155` |
| 4 | Nesne ekle/seç (5 tür), kopyala/sil, bağlam menüsü | Yok | Nesneler modu + Ekle kütüphanesi + Inspector liste/property | A/B / P0 | `sahne.md:76-77,146`; `SCO_BICIMI.md:84-102` |
| 5 | Varyasyon no (Varyasyon 1/2) | Yok | Özellik paneli alanları + tip ipuçları; korunur/varsayılan 0 | B / P0 | `sahne.md:80,147`; `SCO_BICIMI.md:100` |
| 6 | Ölçek / ters çevir (aynalama) | Yok | Scale X/Y/Z, `B`, `Alt+B`; v2'de salt-okur; negatif yazımı/aynalama **kapılı** | B / P0 (aynalama P2 kapılı) | `sahne.md:83,148`; `SCO_BICIMI.md:102` |
| 7 | Pozisyon X/Y/Z + döndürme X/Y/Z, U, R (sayısal + gizmo) | Yok | Gizmo + sayısal + `G,T,X,Y,Z,U,R`; tek transform modülü; dönüş geleneği CHECKUP | B / P0 | `sahne.md:78-79,149`; `SCO_BICIMI.md:89-90` |
| 8 | AI mesh düzenleme (vertex/edge/face; Create/Weld/Connect/Fill/Subdivide/Remove) | Yok | AI modu: önce köşe taşıma; topoloji kanonik kodlayıcı kapılı; teşhis | C / P1 (topoloji P2 kapılı) | `sahne.md:70,150`; `SCO_BICIMI.md:104-116,175` |
| 9 | Hava durumu (yalnız önizleme) | Yok | Hava modu görsel ön ayarlar + mission template ipucu/sihirbazı P2 | A (görsel) / P1; sihirbaz P2 | `sahne.md:73,151` |
| 10 | Rastgele döndür/ölçek (tohum, aralık, çoklu seçim) | Yok | Ekle + çoklu seçim rastgele araçları, deterministik tohum | B / P1 | `sahne.md:81,152` |
| 11 | Filtreli sahne nesne listesi (tür/ad/varyasyon/konum; odak; sanal liste) | Yarım (kayıt tanımı listesi) | Inspector "Nesneler": sanal, filtreli, sıralı, çift tık odak, kaynağa git | A/B / P0 | `sahne.md:153`; `sceneprop/index.tsx:245-314` |
| E1 | Terrain code çözümleyici/üretici + offline temel arazi | Yarım (metin alanı) | Sahne Ayarları modalı: 15 alan iki yönlü; offline üretici P2 | A (çözüm) / P1; üretici P2 | `sahne.md:154,251`; `scenes.toml:50-53` |
| E2 | Güvenli kayıt/yedek/çakışma/undo/doğrulama | Yok | Oturum + ham bölüm korumalı yazıcı + yedek + atomik + çakışma + doğrulayıcı + 128 adım undo | B / P0 (terrain/AI yazımı C) | `sahne.md:155`; `SCO_BICIMI.md:171-202,247-251` |
| E3 | Edit Mode köprüsü + eski SCO yönlendirme + izleyici | Yok | "Oyunda Dene" + adım kılavuzu + `scene_edit_mode_probe/adopt`; v0 salt-okur bant | A / P0 | `sahne.md:176,343`; `sahne.md:79-84` |
| E4 | `.sco` salt-okur inceleme/teşhis (v0–v4, SCO değil, bozuk) | Yok | `scene_open` + özet/nesne/katman/AI teşhis DTO + Kroki 3 | A / P0 | `SCO_BICIMI.md:206-222` |
| E5 | 3B görüntüleyici (zemin, nesne işaretçileri, BRF taban kare, AI overlay, hava) | Yok | `SceneViewport` + `ScenePreviewModel` + BRF çözümleyici + InstancedMesh | A / P0 (temel), P1 (BRF doku/genişletme) | `sahne.md:133,296-305`; `BRF_BICIMI.md:398-419` |
| E6 | Kayıt entegrasyonu (`Tabloda Düzenle` bağlamı, `.sco` ↔ kayıt eşlemesi, `truncated`, 500 sınırı kalkması) | Yarım | Sahneler & Proplar yüzeyi + params + Kayıt Atölyesi bağlantısı + `scene_index` | A / P0 | `sahne.md:125-129,341-342` |
| E7 | Prefab/assembly, toplu `raise_height`/`reindex`, benzer sahne onarımı, şablonlar | Yok | P2: pano/prefab, toplu taşıma, reindex yardımcısı, doku/araç | D / P2 | `sahne.md:361-362` |
| E8 | Dış köprüler: OBJ (AI) ve heightmap PNG içe-dışa, sahne OBJ/glTF aktarımı | Yok | P2: AI OBJ, heightmap PNG+JSON; sahne glTF yalnız fikir | D / P2 | `sahne.md:363-366` |
| E9 | Gelişmiş arazi (erozyon, decorator, AO, prosedürel) | Yok | P2: seçici fikirler; oyun uyumu belirsiz | D / P2 | `sahne.md:363-364` |
| E10 | HTTP/oyun dışı demo önizleme | Yok | Saf `SceneViewport` + `sceneDemoModel`, salt okur demo | A / P0 | Bu belge §5.7 |

### 7.2 Eksik listesi — öncelikli P0 / P1 / P2 (neden + kapı)

**P0 — Sahne düzenlemenin ve güvenli okumanın ön koşulu (v0.4.0'a girer):**

1. **P0-A1 — `scene_index` + panelin gerçek atölyeye dönüşmesi (Harita > Sahneler & Proplar).** Sahneler/Proplar/`.sco` listeleri, kayıt↔dosya durumu (var/yok/sahipsiz/override), sürüm/boyut/nesne özeti, `truncated` uyarısı, 500 satır kesmesinin sanal liste ile kalkması, `Tabloda Düzenle` → `map`/Kayıt Atölyesi bağlamı (mevcut S01/S04/S05 hedefleriyle uyum), `.sco` satırlarının açılması. Neden: bugünkü panel vaat ettiği işi yapmıyor; `.sco` görünmez; `sahne.md:335-342` P0-4. Kapı: yok (sıfır yazma).
2. **P0-A2 — Saf `uw_sco` okuyucu + ayrıştırma teşhisi (v0/v2/v3/v4/"SCO değil"/bozuk).** Ham bölüm/ kayıt görünümü, RLE çözme (okuma), AI özeti, güvenlik sınırları; `scene_open` DTO. Neden: tüm okuma, inceleme, 3B ve yazıcı bunun üstünde; S18 §3.2/§5.2 aşama 1. Kapı: birim testler + gerçek 1.028 tekil dosyada ayrıştırma (S18 zaten okudu; kendi parser'ımız aynı doğruluk).
3. **P0-A3 — Salt-okur inceleme/teşhis arayüzü + eski/bozuk yönlendirme.** Özet, nesne listesi (filtreli/sanal), katman/AI özeti, Teşhis, v0/bozuk salt-okur bandı + "Edit Mode'da açıp yeniden kaydet" kılavuzu. Neden: sıfır format riskiyle modcuya gerçek inceleme değeri; `SCO_BICIMI.md:248`. Kapı: yok.
4. **P0-A4 — Edit Mode köprüsü (dalga A sürümü: "Oyunda Dene" + kılavuz; izleme/içe alma A içinde veya B başında).** Exe/modül tespiti Play paneliyle aynı; `-mod` başlatma; adım listesi; `scene_edit_mode_probe`; değişiklik algılanınca "İçe Al (yedekli) / Yoksay"; v0/v2/v3 için yeniden kaydetme yönlendirmesi. Neden: S18 karar C'nin düşük riskli yarısı; benzersiz oyun gerçeği; `sahne.md:343`. Kapı: yok (yalnız oyun başlatma + dosya kopyalama; oyunda deney sahibinde).
5. **P0-A5 — `SceneViewport` temel 3B görüntüleyici + HTTP demo modeli.** Saf `ScenePreviewModel`; zemin (yükseklik `f32` veya düz referans; doku/renk katmanı renk temsili/varsayımsal tint), nesne işaretçileri/BRF taban kare çözümü (mevcut `parse_brf_summary/mesh` + `buildMesh`), AI overlay, su/sınır/ızgara, kamera; tarayıcı/HTTP salt-okur demo; hata/boş durumlar; `inTauri=false` demoda `SceneViewport`. Neden: 11 ölçünün görsel yarısı, nesne seçim/odak UX'i; editöre kadar olan salt-okur değer; `sahne.md:296-305`; §5.7. Kapı: gerçek Tauri penceresinde duman + en az bir gerçek v4 `.sco` ile önizleme; oyunla birebir eşitlik iddiası yok.
6. **P0-B1 — Ham bölüm korumalı yazıcı + altın testler + RLE kodek testi.** `write()`; tüm gerçek dosyalarda parse→write bayt-aynı (veya korpus yoksa sentetik set + CI'da korpus), tek alan→tek bölüm, sürüm koruma, bozuk ret, değişmezler; RLE çöz→kodla bayt-aynı (tüm gerçek katmanlar) — RLE yazımı testi dalga C'de açılsa da kodek testi burada hazırlanır. Neden: S18'in 5/6 repack farkı; yazıcı olmadan hiçbir düzenleme yok; `SCO_BICIMI.md:171-202,247-251`. Kapı: altın testler yeşil (oyun deneyi gerekmez; çıktı motorca henüz kullanılmaz).
7. **P0-B2 — Oturum + semantik komutlar + undo/redo + doğrulayıcı + güvenli kaydetme akışı.** `scene_open/apply/undo/redo/validate/save/backup_list/restore_backup/import`; arka uç oturumu; yedek (`.uw-studio/backups/scenes/<id>/`, 20 adım), atomik yazım (`write_file_atomically`), çakışma (`SCENE_CONFLICT`), hedef yolu bekçisi; kirli guard + otomatik taslak (çöküş kurtarma); S28 uyumlu tarihçe arayüzü. Neden: veri kaybı en ağır hatadır (`AGENTS.md` Kural 1); `SCO_BICIMI.md:179-180,249`. Kapı: geçici klasör testleri + gerçek Tauri'de kaydet/geri al/çakışma dumanı.
8. **P0-B3 — Nesneler modu + Inspector (Nesneler/Ekle/Özellikler/Teşhis) + gizmo/seçim/çoklu seçim/dönüşüm/rastgele.** Seçim (sağ tık/`Ctrl`/kutu), gizmo, sayısal Pos/Rot/Scale, `G/T/X/Y/Z/U/R/B/Alt+B/Delete/Ctrl+D/Space/F/Esc/Tab/Ctrl+S/Ctrl+Z/Y`; özellik paneli (tüm alanlar, sürüme duyarlı kısıtlar); ekleme kütüphanesi (5 tür; `scene_props`/`items` proje+atlas, `flora_kinds` deneme/elle), rastgele dönüş/ölçek tohumlu; çoklu seçim; aynalama/negatif ölçek kapalı; `Kaydet`/`Derle`/`Oyunda Dene`; durum şeridi. Neden: Edit Mode'un en çok kullanılan sekmesi `Edit Objects`; 11 ölçünün 6'sı (4,5,6,7,10,11) burada; `sahne.md:337-338` P0-2. Kapı: altın testler + gerçek Tauri dumanı; her yeni yazma yolu (nesne değişikliği) için CHECKUP #7/#8 (oyun kapısı yalnız son "oyunda çalışıyor" iddiası için; kod/kayıt güvenliği testleri önce).
9. **P0-B4 — Kayıt ↔ `.sco` çapraz kontrolü / teşhis: tanımsız id, tag, ölçek, sürüm uyumu; `sceneprop` eski panel yönlendirme ve eski arama adı.** Neden: `sahne.md:341-342` P0-4; geçiş dalga 4 (`YERLESIM.md:662`). Kapı: yok.

**P1 — Ölçülen zemin/AI/hava yetenekleri ve konfor (v0.5):**

10. **P1-C1 — Terrain code çözümleyici/üretici + Kayıt Ayarları modalı + `terrain_code` yazımı (Kayıt Atölyesi kanonik yoluyla) + `scene_flags`/mesh/body/min-max/su/passage/chest alanlarının görüntülenmesi/bağlantısı.** Kapı: bit tablosu `SceneObj.html` ile doğrulanır + birim testler.
11. **P1-C2 — Zemin Yükselt + Zemin Dokusu fırçaları + katman seçici/görünürlük + RLE yazımı.** Kendi kodekimiz; tüm gerçek katmanlarda çöz→kodla bayt-aynı; dirty yalnız ilgili katman; fırça tek undo; `Alt+orta` iptal; "tüm nesneleri zemine oturt". Kapı: kodek altın testi + gerçek Tauri dumanı + CHECKUP #12 (oyunda görünüm). Renk katmanı bu dalgada salt-okur/varsayımsal tint.
12. **P1-C3 — Zemin Rengi fırçası (kapılı).** Yalnız CHECKUP #5 (renk katmanı round-trip oyunda kanıtlandı) sonrası açılır; o zamana kadar UI'da kapalı + ipucu, ham inceleme ve varsayımsal tint var. Kapı: CHECKUP #5 + birim/altın testler + gerçek Tauri dumanı.
13. **P1-C4 — AI Mesh modu: salt-okur çizim/teşhis + seçim (vertex/edge/face) + köşe koordinatı taşıma (topoloji baytları ham) + sayaçlar.** `Create AI Mesh` iç mekânda kapalı; topoloji düğmeleri kapalı/ipucu; teşhis (non-manifold, bileşen, sınır, zemin altı; engel içi S22 sonrası). Kapı: AI değişmez testleri (yalnız köşe float baytları değişir) + CHECKUP #10 (oyunda AI yolu).
14. **P1-C5 — Hava önizlemesi (görsel ön ayarlar, kalıcılık notu) + sahne içi ışık/sis ön izlemesi.** SCO'ya yazmaz; undo/kirli dışı. Kapı: gerçek Tauri dumanı; görsel taklit etiketi.
15. **P1-C6 — BRF önizleme genişletmesi: gerçek doku yükleme (mevcut DDS/PNG hattı), mesh çözümleme önbelleği/instancing, iç mekân `mesh_name` taban karesi, çözülemeyen mesh Teşhis listesi; S21/S22/S26 çıktıları (tam veri modeli/çoklu mesh/tel kafes/normaller) geldikçe uyarlama.** Neden: P0 taban kare + renk; gerçekçi görünüm Varlık Atölyesi ve DDS/BRF işlerine bağlı. Kapı: Tauri dumanı; doku hatalarında placeholder.
16. **P1-C7 — Edit Mode izleme + fark özeti + eski sürüm yedek etiketi + modül adı ortak ayarı; köprü kılavuzu (dışarıdan launcher ayarı yazmaz).** Neden: `sahne.md:343`; kullanıcı deneyimi. Kapı: geçici dosya testleri; gerçek oyun deneyi sahibinde.
17. **P1-C8 — Rastgele/toplu araç genişletmeleri: çoklu seçimde rastgele dönüş/ölçek, panoya kopyala/yapıştır (sahneler arası), "tümünü seç (tür)"; `Tabloda Düzenle` / Kayıt Atölyesi bağlantıları, `Kodu Aç`.** Neden: `sahne.md:356-357`.
18. **P1-C9 — S28 ortak geri al/yinele komut yığını adaptörü + ön yüz duman testleri/vitest (S5-M ile).** Neden: `YERLESIM.md:632,662` S28; test boşluğu.
19. **P1-C10 — Eksik küçük bulgular: `list_files` yorumlarının gerçek sabitlerle düzeltilmesi (`platform.rs:10-11`), Ekle kütüphanesi `flora_kinds` sınaması, `override scene` kaydı için `.sco` içe alma akışı.** Neden: §1.2-5, §1.3-12.

**P2 — İleri verim ve ekosistem (P0/P1 oturduktan sonra):**

20. **P2-D1 — AI topoloji düzenleme (Create Face/Create AI Mesh yalnız dış mekân, Weld, Connect, Fill, Subdivide, Remove/Delete) + kanonik kodlayıcı.** Kapı: altın testler + CHECKUP #11 (kanonik kodlama oyunda yürünür); `-1`/`has_more=1` verisi korunur; `k∉{3,4}` varsa kapalı. Neden: `sahne.md:352-353`; `SCO_BICIMI.md:175,262`.
21. **P2-D2 — OBJ (AI mesh) içe/dışa aktarma, heightmap PNG+JSON içe/dışa aktarma, AI `Create AI Mesh` dış mekân akışı.** Neden: ScoTools davranış referansı (MIT; kod alınırsa atıf); `mab-tools` OBJ/PFM dönüşümlerinin kayıplılığı nedeniyle içe aktarma açık onaylı ve yalnız AI/zemin katmanı hedefli. Kapı: round-trip + CHECKUP.
22. **P2-D3 — Prefab/assembly kütüphanesi, duvar bağlama, çoklu sahne kopyala-yapıştır, benzer sahne onarımı, toplu `raise_height`/`reindex` (ad↔id eşleme), sahne şablonları.** Neden: Mud Wizard / mab-tools reindex/raise_height fikirleri; veri kaybı riski yüksek, temel yazıcı ve doğrulayıcı sonrası; `sahne.md:361-362`.
23. **P2-D4 — Offline terrain üretici (terrain code → temel arazi) + gelişmiş zemin (erozyon, eğim/curvature decorator, AO, prosedürel arazi).** Neden: Varlık/MG fikirleri; `warband-terraingen` lisanssız, kendi yazımı; oyunla eşleşme belirsiz; `sahne.md:349,363-364`.
24. **P2-D5 — Mission template hava kodu sihirbazı (mission_template kaydına kit işlemleriyle hava satırı ekleme), hava/gün saati kalıcılığı.** Neden: Edit Mode hava kalıcılığı `sahne.md:73`; kit işlem adları kitten doğrulanmalı. Kapı: kit doğrulama + Kayıt Atölyesi canonical yazım + oyun deneyi.
25. **P2-D6 — Gelişmiş dış köprüler: sahne OBJ/glTF aktarımı, Unity/Blender dış süreç iş akışı, çok kullanıcılı ortak düzenleme (yalnız fikir; lisans/çatışma/ağ altyapısı gerekir), mini harita/2B kuş bakışı, otomatik sahne atlama (`uw test --scene` tohumu).** Neden: `sahne.md:363-368`; `MODCU_EKIBI_IHTIYACLARI.md:41,95-96` "seçimli sahneye atla" fikri. Kapı: ayrı tasarım + oyun kanıtı.
26. **P2-D7 — Sürüm dönüştürme (v2/v3 → v4) açık onaylı yardımcı (Edit Mode'a alternatif değil, isteğe bağlı), boş v4 şablonun oyunla kanıtlanması sonrası "Yeni Sahne > Boş v4" seçeneğinin açılması.** Neden: S18 otomatik yükseltmeyi yasaklar (`SCO_BICIMI.md:173`); yalnız açık onay+yedek+oyun testiyle ayrı iş.

---

## 8. Lisans ve köken

| Kaynak | Lisans | Bu tasarımda / yapımda kullanımı | Atıf / bildirim |
|---|---|---|---|
| **Swyter/mab-tools** (`mab_sco_file.bt`, `mab_sco_file_old.bt`, `mab_sco_unpack.py`, `terrain.html`, `mab_sco_unpacked_reindex.py`, `..._raise_height.py`) | **Unlicense** (`repolar/mab-tools.md:9,27-28`; `LICENSE:1-24`) | Biçim şeması, sabitler ve okuma oracle'ı için bilgi referansı. Bu belgede kod alınmadı. Yapımda iki yol: (a) tercih edilen — davranış spesifikasyonundan bağımsız Rust yazımı + oracle çıktılarıyla çapraz test (Unlicense yine de kaynak olarak anılır), (b) Unlicense'a uygun uyarlama (yalnız test/oracle betiği olarak) yapılırsa | Unlicense atıf zorunlu tutmasa da depo kuralı gereği kaynak + Unlicense bildirimi `THIRD_PARTY_NOTICES.md`'ye ve ilgili dosya başlarına; bu görevde kod alınmadığı için değişiklik **yapılmadı**. `dds.bt` kullanılmaz (farklı provenance, `mab-tools.md:29`). |
| **mbmodwiki SceneObj.html** | Public Domain (`SCO_BICIMI.md:40`) | v0 tespiti, magic sabitleri, terrain key bit tablosu (yapımda doğrulanacak); C örnek ayrıştırıcı kodu **kopyalanmaz** | Kaynak notu belge/test başında anılır |
| **cuellius/ScoTools** | **MIT** (`sahne.md:93`; `SCO_BICIMI.md:41`) | Yalnız davranış referansı (heightmap PNG içe/dışa, SCO→OBJ); kod alınmadı | Kod uyarlanırsa MIT lisans başlığı korunur + `THIRD_PARTY_NOTICES.md` / `studio/THIRD_PARTY_NOTICES.md` güncellenir; bu belgede değişiklik yok |
| **Three.js** (`three ^0.187`, `OrbitControls`, `TransformControls`) | **MIT** (mevcut bağımlılık; `studio/package.json:25`) | `SceneViewport` 3B çekirdeği; `TransformControls` aynı paketin eklentisi (yeni paket değil) | Mevcut `THIRD_PARTY_NOTICES.md` / studio bildirimleri yeterli; yeni paket eklenmez. Yeni bir ek (ör. fizik motoru, gizmo kütüphanesi) eklenirse MIT/Apache/BSD atıf satırı zorunlu |
| **OpenBRF / openbrf-redux** | **GPL** (`sahne.md:99`; `BRF_BICIMI.md:6`) | Yalnız davranış/alan bilgisi fikri; **tek satır kod/snippet alınmaz**; BRF entegrasyonu kendi `uw_studio::brf` okuyucumuz ve `BRF_BICIMI.md` şartnamesiyle | Bildirim gerekmez; kod alınmaz |
| **Blender** | GPL | GPL çekirdeği; dış süreç fikri yalnız P2; kod/eklenti paketlenmez | — |
| **UnityMBToolset, BladeEd, Mud Wizard, WarbandToolset, `warband-terraingen`, Scotoleon/Thorgrim/cartographer/`cmpxchg8b` Gist** | Lisanssız / belirsiz / kapalı (`sahne.md:94-97`; `ozet_studio_varlik.md:161`) | Yalnız **fikir, özellik listesi, iş akışı, yerleşim** referansı; **kod, metin, şema dosyası kopyalanmaz**; `warband-terraingen` yalnız "terrain code→mesh mümkün" fikri; offline üretici kendi yazımımız | Bildirim yok (kod yok); adlar yalnız kaynakça/karşılaştırma için anılır |
| **Edit Mode / Warband oyun dosyaları / Native `.sco` örnekleri** | TaleWorlds; mod `.sco` dosyaları üçüncü taraf mod lisanslarına tabidir | Yalnız biçim/davranış gözlemi ve salt-okur ölçüm (S18); **hiçbir `.sco`/mod varlığı depoya kopyalanmaz**; golden fikstürler **kendi ürettiğimiz sentetik** dosyalardır; gerçek dosya testleri kullanıcının kendi çalışma alanındaki dosyalarla, çıktı depoya yazılmadan koşar | — |
| **Studio bağımlılıkları** (`dockview`, `cmdk`, `react`, `lucide`, mevcut `THIRD_PARTY_NOTICES.md`) | MIT/Apache/ISC vb. | Yeni bağımlılık önerilmez (three + mevcut React/dockview yeterli) | Yeni paket yoksa değişiklik yok |

**Sonuç:** Bu tasarım belgesi ve önerilen yapım (önce bağımsız Rust + mevcut three) için `THIRD_PARTY_NOTICES.md` değişikliği gerekmez. Yapımda mab-tools/ScoTools'tan kod/snippet uyarlanırsa ya da yeni bir paket eklenirse aynı görev içinde `THIRD_PARTY_NOTICES.md` (ve Studio'ya özgüyse `studio/THIRD_PARTY_NOTICES.md`) güncellenir ve raporda belirtilir.

---

## 9. Geçiş planı, riskler ve görev önerileri

### 9.1 Dalga planı (eski kullanıcı ne görür, geri dönüş)

| Dalga | Kapsam (yukarıdaki P maddeleri) | Eski kullanıcı ne görür | Geri dönüş / kilit |
|---|---|---|---|
| **Dalga 0 — Hazırlık (bu belge onayı sonrası)** | S19 belgesi onayı; yapım görevlerinin bankaya bölünmesi (S19a/b/c gibi) | Değişiklik yok | — |
| **Dalga A — Salt-okur atölye + köprü (P0-A1…A5, P0-B4)** | `map` > Sahneler & Proplar yüzeyi; `sceneprop` hedefi; `scene_index/open`; salt-okur inceleme/teşhis UI; `SceneViewport` + HTTP demo; Edit Mode köprüsü + izleme/içe alma (yedekli); v0/bozuk salt-okur bant | `Mod > Sahne / Prop` artık **Harita Atölyesi > Sahneler & Proplar** açılır; `.sco` satırları tıklanır, sürüm/nesne/AI/terrain özeti ve 3B önizleme görünür; "Tabloda Düzenle" doğru tabloyu açar; "Oyunda Dene (Edit Mode)" adım kılavuzu verir; hiçbir dosya değiştirilmez (yalnız açık `İçe Al` eylemiyle yedekli kopya) | Eski `sceneprop` bileşeni koddan silinene kadar erişilebilir; yazma yolu olmadığı için veri riski yoktur; kullanıcı eski panele dönmek isterse gelişmiş yönlendirme/geçici eski bileşen komutu bir sürüm kalır |
| **Dalga B — Güvenli nesne yazıcısı (P0-B1…B3 + P1-C10 küçükleri)** | Saf `uw_sco` yazıcı + altın testler; oturum/undo/doğrulayıcı/save/backup/restore/import; Nesneler modu + Inspector + Ekle kütüphanesi + gizmo/kısayollar; kirli guard + taslak | Sahne belgesi artık **Nesneler modunda düzenlenebilir**: seç/taşı/döndür/ölçekle/ekle/sil/kopyala/varyasyon; `Ctrl+S` doğrular, yedek alır, atomik yazar; hata/çakışma diyaloğu; `Ctrl+Z/Y`; AI/terrain bölümleri ham korunur; v0 salt-okur; v2/v3 kendi sürümünde; negatif ölçek/aynalama kapalı | Yazma özelliği belge `capabilities.save=false` bayrağıyla kapatılabilir (dalga A davranışına dönüş); her kayıt öncesi yedek + değişmez denetimi; iç hata = yazma iptal |
| **Dalga C — İleri modlar (P1-C1…C9 + P2-D1…D7)** | Terrain code + ayarlar; zemin yükselt/doku fırçaları; renk fırçası (CHECKUP #5 kapılı); AI köşe taşıma + teşhis; AI topoloji (CHECKUP #11 kapılı); hava önizleme; BRF doku/genişletme; OBJ/heightmap; prefab/toplu araçlar; offline arazi | Edit Mode'un 6 sekmesi Studio'da karşılanır; her ileri yazma yolu ayrı kapı ve açık "deneysel/kanıtlı" etiketiyle açılır; oyun kanıtı bekleyenler kapalı + neden ipucu | Her mod arka uç `capabilities` bayrağıyla tek tek kapatılabilir; terrain yazımı kodek altın testi + CHECKUP; AI topoloji CHECKUP #11; renk CHECKUP #5; prefab/OBJ kendi onay diyalogları |

**Dokunulacak dosyalar (yapım için öneri; bu görev yazmaz):** YENİ `crates/uw_sco/` (Cargo workspace kaydı) veya `crates/uw_studio/src/sco/`; YENİ `studio/src-tauri/src/sco.rs` (+ `sco_backup.rs` gerekirse), `lib.rs` komut kaydı, `api.ts` sarmalayıcıları; YENİ `studio/src/panels/map/scene/*` (veya `sceneprop/scene/*`) bileşenleri + `panels/map/index.tsx` sekme/params yönlendirmesi; `store.tsx`/`panels.ts`/`TitleBar.tsx`/`domains.ts` hedef kaydı (S01/S04 ile koordine; bu belge değişmez); testler: `crates/uw_sco/tests/*`, Tauri `sco.rs` birim testleri, sentetik fikstürler `crates/uw_sco/tests/fixtures/` (kendi üretimimiz). `THIRD_PARTY_NOTICES.md` yalnız kod uyarlaması/yeni paket olursa. `Module_system 1.171/`, `kit-meta/`, `examples/merchant/main.uw` dokunulmaz.

### 9.2 Risk tablosu

| Risk | Kanıt | Önlem / kapı | Artık risk |
|---|---|---|---|
| **Yazıcı kayıpsız değil / bilinmeyen alan kaybı** | S18 oracle: 6 dosyanın 5'inde fark; `unk` uydurma; `has_more` silme; 0 katman düşürme; renk endian hatası (`SCO_BICIMI.md:171-202`) | Ham bölüm/ kayıt/ katman baytı korunur; yalnız `dirty` bölüm yeniden kodlanır; değişmez denetimi her kayıtta; altın test tüm gerçek dosyalarda bayt-aynı; v0 salt-okur; sürüm asla yükseltilmez | Bilinen biçim dışı yeni varyant (yeni oyun sürümü/mod aracı): parser bilinmeyeni reddeder/salt-okur yapar, kaybetmez |
| **Sessiz anlamsal bozulma** (yanlış id, sıfır ölçek, kırık AI) | Motor prop/item'ı sayısal `id` ile bulur (`SCO_BICIMI.md:87,180`); sıfır ölçek/çökme `[DOĞRULANAMADI]` ama gerçek veride sıfır yok | Doğrulayıcı hataları kaydetmeyi engeller; uyarılar onaylı; Teşhis tıklanabilir; her yeni yazma yolu CHECKUP | Kullanıcı "yine de kaydet" ile uyarıyı geçebilir (yedekli); oyun deneyi yine gerekir |
| **Yanlış dosyaya yazma / Edit Mode ile çakışma** | Derleyici hedefi `assets/scenes/<id>.sco`; Edit Mode kurulu `SceneObj`'ye yazar (`sahne.md:84,185`) | Yalnız `assets/scenes/<id>.sco` hedefi + yol bekçisi; `expected_sha256` çakışma; yedek; Edit Mode izleyici "İçe Al / Yoksay"; atomik yazım | Dış süreç tam yazma anında araya girebilir (küçük TOCTOU penceresi); yazma sonrası doğrulama + çakışma bildirimi; yedek kurtarır |
| **Disk/izin/enerji kesintisi** | `write_file_atomically` `sync_all` + rename (`platform.rs:192-235`) | Aynı desen; yedek yazma başarısızsa kaydetme iptal; otomatik taslak | Dosya sistemi bozulması (donanım) kapsam dışı; kullanıcı yedeği geri yükleyebilir |
| **Dönüş/ölçek geleneği yanlış** | Matris uygulama yönü ve Euler işareti oyunda doğrulanmadı `[DOĞRULANAMADI]` | Tek `transform` modülü; matrisi değiştirmeden konum düzenlemeye izin verilir; CHECKUP #7; negatif ölçek yazımı kapalı | Kullanıcı doğrulanana kadar döndürme yapar ve oyunda beklediğinden farklı görebilir; UI önizlemesi kendi geleneğini gösterir, oyun deneyiyle kapı açılır |
| **Renk katmanı / boş hücre varsayımı yanlış** | Kanal/üst bayt belirsiz; boş hücre `0xFFFFFF` hipotez; repack hatalı (`SCO_BICIMI.md:146,155,176`) | Renk yazımı CHECKUP #5'e kadar kapalı; ham bayt; önizleme varsayım etiketli; RLE kodek varsayımı bayt-aynı testiyle sınırlar | Renk yazımı açıldıktan sonra bile farklı dosyalarda farklı yorum olabilir; yalnız kendi kodladığımız hücrelerde oyun testi kanıt |
| **RLE kodeki gerçek dosyalarda farklı segmentasyon üretir** | Repack terrain boylarını değiştirdi (`SCO_BICIMI.md:193-197`); segmentasyon kuralı belgede kesin değil | Tüm gerçek katmanlarda çöz→kodla bayt-aynı altın testi; fark eden dosyalarda katman yazımı kapalı / kural öğrenilene kadar açılmaz; dokunulmayan katman ham | Bilinmeyen yeni segmentasyon: o katman düzenlenemez, inceleme sürer |
| **AI topolojisi / komşuluk kodlaması yanlış** | İki kodlama; `-1` ve `has_more` motor anlamı bilinmiyor (`SCO_BICIMI.md:112-116`) | Topoloji ayrı kapılı (P2), kanonik kodlayıcı + CHECKUP #11; normalde ham; köşe taşıma topolojiye dokunmaz | Yeni AI düzenlemeleri oyunda çalışmazsa geri al/yedek; eski yapı korunur |
| **BRF önizleme yanıltıcı / eksik mesh** | Okuyucu ek kare/deri/gövde/animasyon/gölgelendirici vermez (`BRF_BICIMI.md:398-419`); doku hattı sınırlı | Önizleme "yaklaşıktır" etiketi; placeholder işaretçi; Teşhis'te çözülemeyen mesh/doku listesi; zorunlu değil — düzenleme engellenmez | Kullanıcı önizlemede eksik/yanlış görünüm görebilir; oyun içi doğrulama esastır |
| **Qty/perf: büyük sahneler, binlerce flora, WebGL** | 403.155 nesne toplamı, tek dosyada binlerce olabilir (`SCO_BICIMI.md:86`); WebView2 FPS ölçülmedi | Instancing, sanal listeler, arka uç `spawn_blocking`, mesh önbelleği ve sınırı, `MAX_SCO_BYTES`, oturum bütçesi; aşımda açık mesaj | Düşük donanımda FPS düşebilir; FPS göstergesi; gerekirse seçim/çizim LOD ayarı P1 |
| **Tarayıcı/HTTP modunda beklenti yanlışlığı** | HTTP'de dosya erişimi yok; `inTauri=false` bugün yalnız not (`sceneprop/index.tsx:199-200`) | Saf `ScenePreviewModel` + sentetik demo; "Salt okur demo" bandı; yazma düğmeleri kapalı; yeni sunucu/API yok | Kullanıcı tarayıcıda düzenleme bekleyemez; masaüstüne yönlendirilir |
| **Lisans ihlali** | OpenBRF/Blender GPL; kapalı/lisanssız araçlar; `mab-tools` Unlicense; ScoTools MIT | Kod kopyalanmaz; bağımsız Rust; atıflar §8; `THIRD_PARTY_NOTICES.md` kod uyarlamasında; kaynakça dürüst | Katkı yapan biri yanlışlıkla GPL kod taşırsa CI/inceleme yakalamalı (yapım görevinde gözden geçirme) |
| **Kapsam şişmesi / yarım iş** | Maksimum kapsam ilkesi (`KARARNAMELER.md:357-358`); S19 P1 olmasına rağmen sahibi v0.5 hedefi | Dalga kapıları + `capabilities` bayrakları; her P maddesi ya yapılır ya raporda "yapılmadı, nedeni" (`UW_GOREV_BANKASI.md:51`); "önce basit sonra genişletiriz" yok — tasarım tam kapsam, yapım kapılı | Takvim/öncelik: dalga A/B sahibinin v0.4/v0.5 planına göre; bu belge sıra önerir |

### 9.3 Görev bankası için yapım dilimi önerileri (bu görev eklemez; raporda öneri)

- **S19a [Y] P0 — Sahne salt-okur atölye + Edit Mode köprüsü:** P0-A1…A5, B4. Dosyalar: `crates/uw_sco` (okuma), `studio/src-tauri/src/sco.rs`, `studio/src/panels/map/scene/*`, `api.ts`, `panels.ts`/`map` yönlendirme. Test: `cargo test -p uw_sco`, Tauri hedefli testler, `tsc --noEmit`, gerçek Tauri dumanı.
- **S19b [Y] P0 — `.sco` güvenli yazıcı + Nesneler modu:** P0-B1…B3. Dosyalar: `crates/uw_sco` (yazıcı/kodek), `studio/src-tauri/src/sco.rs` (oturum/backup/save), `studio/src/panels/map/scene/*` (viewport etkileşim, Inspector, Ekle, SaveFlow). Test: altın testler (tüm gerçek dosyalar bayt-aynı + sentetik), Tauri entegrasyon testleri, Tauri dumanı.
- **S19c [Y] P1 — Zemin fırçaları + terrain code + hava:** P1-C1, C2, C5 (+ renk C3 ayrı kapı). **S19d [Y] P1/P2 — AI mesh (köşe taşıma P1, topoloji P2 kapılı) + BRF doku genişletme + OBJ/heightmap/prefab (P2).** Her biri kendi CHECKUP kapılarıyla.
- **Sahibinin oyunda denemesi gerekenler (CHECKUP kuyruğu önerisi; bu görev CHECKUP'a yazamadı):** S18'in 6 deneyi + §6.12'deki 7 ek deney (dönüş geleneği, tek nesne değişikliği, Edit Mode içe alma + kurulu yol, AI köşe taşıma, AI topoloji kanonik kodlayıcı, zemin fırçaları, terrain code referansı).

---

## 10. Kaynakça (bu oturumda okunanlar)

**Belgeler (depo):**
- `docs/bilgi/studio_tasarim/SCO_BICIMI.md:1-301` (S18; biçim, ölçümler, oracle, riskler, karar C, açık kalanlar).
- `docs/bilgi/studio_denetim/sahne.md:1-407` (Edit Mode, ölçü matrisi, `Sahne / Prop` paneli, karar, tasarım önerisi, eksikler, kaynakça).
- `docs/bilgi/studio_denetim/genel_yapi.md:71,122,148,189,235,261` (panel envanteri, Harita & Sahne birleşmesi, Creation Kit dersi, profiller).
- `docs/bilgi/studio_tasarim/YERLESIM.md:16,109,174,189-208,403-472,585-638,654-663` (yerleşim, `map` params, Sahne/SCO sınırı, kısayollar, dalga planı).
- `docs/bilgi/studio_tasarim/BRF_BICIMI.md:1-45,395-450` (BRF biçimi, §12 okuyucu eksikleri, §13 plan).
- `docs/bilgi/studio_tasarim/HARITA_ATOLYESI.md:1-70` (örnek tasarım dili; `.uw-studio/backups` ve 128 adım ölçüsü satır 60-61).
- `docs/acikkaynakarastirma/ozet_studio_varlik.md:149-163,187-189` (sahne önerisi, lisans tuzakları, doğrulanamayanlar).
- `docs/acikkaynakarastirma/repolar/mab-tools.md:1-55` (lisans, envanter, riskler, maliyet, öneri).
- `docs/bilgi/MODCU_EKIBI_IHTIYACLARI.md:41,95-96` (sahne köprüsü / seçimli sahneye atlama fikri; yalnız P2 adayı).
- `.evrim/otonom/KARARNAMELER.md:354-358` (klasör dayatması yok, maksimum kapsam); `AGENTS.md` Kural 1, 4, 5.
- `docs/HARITA.md:64-80` (yeni belge satırı için biçim; bu görev tek satır ekler).

**Kod (salt okuma, bu oturum):**
- `studio/src/panels/sceneprop/index.tsx:1-409`.
- `studio/src/lib/panels.ts:80-229`; `studio/src/store.tsx:30,195,233,340,403-411,559-568,646-648,712,745,1009-1063`; `studio/src/panels/tables/index.tsx:120-239`; `studio/src/panels/play/index.tsx:29,353-356,432-454,462-534,640-703,1500-1528`; `studio/src/panels/map/MapTerrain3D.tsx:3,16,125-163`; `studio/src/components/BrfMeshScene.tsx:1-120`; `studio/src/lib/brfThree.ts:1-120`; `studio/src/api.ts:75-80,295-316,351-354,399-400,432-445,470,535-541`.
- `studio/src-tauri/src/lib.rs:55-120,516-653`; `commands.rs:232-332,2211-2246`; `platform.rs:1-11,133-238`; `dto.rs:50-99`; `workspace_tools.rs:430-529,1218,1362-1368`; `table_records.rs:953`; `crates/uw_studio/src/brf.rs:1-45`.
- `crates/uw_cli/src/core_build_scenes.rs:1-120` (ve grep ile `:152,165,170,238-282`); `crates/uw_cli/src/core_build.rs:37-38,2036,2154-2163,2920-2931`.
- `kit-meta/records/scenes.toml:1-74`; `scene_props.toml:1-38`; `items.toml:7-9`; `kit-meta/records/` dizin listesi (27 dosya; `flora_kinds.toml` yok).
- `examples/scene_new_j5/features/yard.uw:1-7`; `examples/scene_new_j5/README.md:1-37`; `studio/package.json:25,32`; `crates/uw_cli/tests/docs_map.rs:1-70`.
- Git durumu: `git status --short` (çalışma ağacında başka ajanların değişiklikleri; bu oturumda yalnız bu belge ve `docs/HARITA.md` satırı değişti).
