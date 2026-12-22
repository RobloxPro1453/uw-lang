# Yol haritası: UW v1'e kadar — yapım kitabı (Büyük Meclis 2, 2026-11-29)

> **Bugünkü iş sırası burada değil, `docs/meclis/DEVIR.md` > "Geliştirme planı"ndadır (2026-12-22).** Bu belge, bugünkü
> Pascal gibi dilden (`docs/guide.md`) önceki planın kaydıdır; sayıları yazıldıkları günündür.
>
> Bu belge Büyük Meclis 2'nin (`docs/meclis/v2/KARAR.md`) ürünüdür ve 1. aşamanın A–O yol haritasını temel alıp
> sınayarak yeniden kurar (eski metin: `docs/arsiv/roadmap-2026-11-29-meclis1.md`). Dil tasarımı **donmuştur**:
> `docs/meclis/v2/DIL_V1.md`. Buradaki her adım "yalnız kod işi"dir; kalan her soru "Deney X, sonuç şuysa şu seçenek"
> diye yazılıdır (deneyler A6 deney turunda). Sınav programları: `docs/meclis/v2/SINAVLAR.md`. Yanlış çıkan eski
> bilgiler: `docs/meclis/v2/ESKI_DENETIM.md`.
>
> **Perspektif Anayasası:** Module System = Assembly, UW = Python. Hiçbir adım derleyiciye mekanik kelime eklemez; motor
> kelimeleri kitten gelir; sıfır tavan; hem Native üstü hem sıfırdan.

> **Denetim 2026-12-18 (güncel durum; aşağıdaki tablo ve "Durak durak" özeti 12-10/12-12 ölçümüdür, tarihçe olarak durur).**
> Güncel resmî ölçü (`docs/bilgi/ilerleme-yuzdesi.md`, son satır 2026-12-16 tur 2, `6b8e997e`): **v1 %57,1** (aralık
> %52,1–%62,6), **çekirdek %69,4**. `uw view` Native okunurluğu **81.416/85.308 op (%95,4)**, tam blok 8.002/9.113 (%87,8) — F kapısı (≥ %95) geçildi.
> Kapsam ekseni (2026-12-13 ölçümü): işlem 1055/1060 erişilebilir (5'i nedenli boş), `ti_*` 45/45, `game_*` 49/49,
> tablo hücresi 76/135, oyunda kanıtlı altın hücre hâlâ **3**. Son 12-10'dan beri kapananlar: F2, I2–I6, I10, K1, K3, K5,
> K6, L3, L8, O0.2 (`[~]`, oyun turu bekliyor). Bu denetimde kodla doğrulanıp işaretlenenler: **A6.0, C6.2, C6.3, D1k, L5**;
> kısmi olduğu not edilenler: **B0.4, B0.6, D4k, L4**. Dal düzeni: yerel tek ana dal `main` (tam iç geçmiş); GitHub
> `main` filtreli yayın ağacıdır (bkz. `docs/meclis/DEVIR.md` > "Dal ve yayın").
> **En büyük açık:** oyunda kanıt. Altın hücre 3'te; A6 deney turu, A8 saha hataları ve CHECKUP oyun turu yapılmadan
> v1 ilan edilemez (O0.1–O0.5). Kod tarafında sıradaki kaldıraç: G (eski ön yüz `uw_syntax`/`uw_lower` emekliliği),
> J (`assets/` hattı), M (kayıt uyumu), amiral gemisi `examples/merchant`.

**v1 nedir?** Sahibinin aklına gelen her şeyi derleyiciye dokunmadan yalnız UW yazarak yapabildiği an. Ölçülebilir hâli
(O durağının kapısı; her rakam komuttan):

| Ölçü (komuttan) | 2026-11-29 | v1 hedefi |
|---|---|---|
| Kapsam — **dört ayrı rakam** (adlandırılan / indirilen / altın kanıtlı / oyunda kanıtlı) | 1042 / 1068 / 3 / 3 (1060 işlemden; güncel ölçüm 2026-12-12, `uw coverage --json`, taban `e089152`: adlandırılan/erişilebilir 1042/1060 (%98,3), indirilen 1068 kelime (words 1075, skipped 33); gümüş hücreler: işlem 949/1060 (%89,5), tablolar 68/135 (%50,4), `ti_*` kancaları 34/45 (%75,6), `game_*` kancaları 49/49 (%100), genel %69,6; altın (oyunda kanıtlı) hücre 3 — `menus.new`, `hook.ti_on_agent_spawn`, `op.display_message` (`docs/coverage-gold.txt`). Önceki ölçüm 2026-12-10 (`c5f6ce3`): 1038 / 689 / 3 / 3; 2026-11-29 karşılığı: 1013 / 663 / 7 / 0) | 1060 / 1060 / ≥ 900 / sınavlarla kapsanan her aile; yazılamayan her işlemin nedeni belgeli |
| `uw view` Native okunurluğu (op birimiyle) | 9035/85308 (%10,6) (2026-11-29); **güncel 81.416/85.308 (%95,4)** (2026-12-16) | ≥ %95, gidiş-dönüş aynı |
| Sınav listesi (oyunda geçen) | 1/11 | bütün duraklardaki sınavlar, hepsi oyunda |
| 27 tablo UW'den: yeni / ezme / kapatma | kısmi; **güncel: `new` 27/27 sıfırdan, `override` 27/27** (2026-12-16) | 27/27 (`new`, `override`, `override … when false`) |
| Taban | `native`; **güncel: `native` + `empty` (kit derlemesi; oyunda denenmedi)** | `native` + `empty` (oyunda) |
| Rust'ta Native kayıt adı / UW ataması Native aralığında | ölçülmedi / K1, K3 canlı hata | 0 / 0 (testle) |

## ⏵ DERLEYİCİ ODAĞI — sıradaki işlerin sırası (2026-12-19, sahibi: "derleyiciye odaklan")

Studio rafta (VISION 2026-12-19). Bu bölüm yeni durak açmaz; var olan durakların **hangi sırayla** yapılacağını söyler.
Maddelerin ayrıntısı kendi duraklarındadır, kutu orada kapanır.

**Bugünkü ölçü (2026-12-19, komuttan):**

| Ölçü | Değer | Anlamı |
|---|---|---|
| `uw check` gizlenen "assumed number" notu | merchant 457 · alex 525 · company 1.870 | Derleyici bu değerlerin türünü bilmiyor, sayı sayıyor; yanlış tür sessizce geçebilir |
| `uw check` süresi (debug ikili) | merchant 2,8 sn · alex 3,0 sn · company 5,6 sn | Release ikili ölçülmedi |
| `uw coverage` (debug ikili) | 10 dakikada bitmedi, kesildi | Kapsam yerelde ölçülemiyor; aşağıdaki kapsam sayıları 2026-12-13 ölçümü |
| Oyunda kanıtlı hücre | 3 (`docs/coverage-gold.txt`) | v1'in asıl darboğazı |
| Tablo hücresi / işlem | 76/135 · 1055/1060 | Dilin yazabildiği |
| `uw new --from native` | dökülen proje henüz derlenmiyor (komutun kendi yardımı) | Var olan mod UW'ye alınıp geliştirilemiyor |
| Eski ön yüz | `uw_syntax` + `uw_check` + `uw_lower` + `legacy_conv.rs` ana dosyaları 9.966 satır | Her dil işi iki yerde yaşıyor |

**Birinci öncelik (sahibi, 2026-12-19): Native'in tamamı okunaklı UW olsun, modcu onu yerinde değiştirsin.**
Boş bir `main.uw`'den başlayıp Native'e ekleme yapmak ikinci yoldur; asıl yol Native'i açmak, okumak, değiştirmek,
derlemektir. Bu, G durağının öne alınmasıdır.

**Kök neden (2026-12-19, çıktıya bakılarak):** iki ayrı yazıcı var. `uw view` çekirdek dilde yazıyor (op birimiyle
%95,4, 2026-12-16). `uw new --from native` ise hâlâ eski, Module System şekilli yazıcıyı kullanıyor; modcunun eline geçen
bu. Yani "%95 okunaklı" ölçüsü, modcunun açtığı dosyaları ölçmüyor.

Dökülen projenin kendisinde kalan Module System izi (6.195 `.uw` dosyası, 182.504 dolu satır; `languages/` hariç, desen sayımı):

| İz | Kez | Dosya |
|---|---|---|
| Ham işlem çağrısı, `assign(:x, 1)` biçimi | 48.342 | 1.746 |
| `:yerel` değişken işareti | 51.751 | 1.278 |
| `$global` işareti | 15.770 | 1.218 |
| Slot işlemi (numarası adsız kalan: 3.774) | 8.256 | 991 |
| `call_script(...)` | 4.147 | 804 |
| `regN` yazmacı | 3.955 | 707 |
| `{sN}` metin yazmacı | 3.292 | 701 |
| 200 karakteri aşan satır | 2.416 | 1.851 |

`uw view`'ın kendi eksikleri (üç kayda bakıldı): sayı kalan slotlar (`party_slot_eq, $current_town, 35, 0`), sayı kalan
sabitler (`flags: 256`, `type == 4`, `unlock_achievement(50)`), `text.store_troop_name(x)` hedef yazmacı göstermiyor ama
metinde `{s5}` duruyor, bazı koşullar `(kit conditions)` yorumuna düşüyor, kayıtlarda boş/ayrılmış alanlar (`reserved_7 0`) dökülüyor.

**Sıra:**

| # | İş | Bitti ölçüsü | Durak |
|---|---|---|---|
| **N1** | **Ölçü.** İz sayımı dökülen projenin üzerinde çalışan bir komut/test olur; `uw view --verify` hızlanır (debug ikili 110 sn'de bitmedi) | Yukarıdaki tablo tek komutla üretilir; sayı artarsa test kırılır | F, B0 |
| **N2 [x] 0.4.0** | **Tek yazıcı** (`uw_core::native` + `uw_decomp::records::form`; 9113/9113 gövde kanıtlı)**.** `uw new --from native` betik, menü, diyalog, tetik, sunum ve görev gövdelerini `uw view` yazıcısıyla çekirdek dilde yazar; yazılamayan işlem `ms { }` içinde kalır, hiçbiri atılmaz | `:yerel`, `$global`, `call_script(`, `assign(` = 0 (`ms { }` dışında) | G2, G3 |
| **N3 [x] 0.4.0** | **Dökülen proje derlenir.** `uw build` → `.txt` → Native ile kıyas | 27 tabloda anlam farkı 0; tek satır değiştirilince yalnız o kayıt değişir | G4, G5 |
| **N4 [x] 0.4.0** | **Ad çözme** (atlas `names`)**.** Slot numarası, sabit, bayrak ve birim türü sayıları kitin adlarına döner | Adsız slot 3.774 → yalnız kitte de adı olmayanlar; kalan liste nedenli | G1, G3 |
| **N5 [x] 2026-12-20** | **Metin.** `{sN}`/`regN` kurulumu ile kullanıldığı metin birleşir: `"{center_no.name} awarded to {lord.name}"` | Yazmaç yalnız betikler arasında taşındığı yerde kalır; her biri nedenli | G3 |
| **N6 [x] 0.4.0** | **Kayıtlar.** Varsayılan/ayrılmış alan yazılmaz, uzun liste alt alta gelir, seviye/nitelik adla yazılır; yüz kodu dosyanın sonunda | 200 karakteri aşan satır ≤ 50 | G1, G3 |
| **N7 [x] 2026-12-20** | **Düzen ve silme.** Dosyalar konuya göre bulunur; bir şey silinince ona bağlı yerler konumuyla hata verir | Turnuva silme sınavı (G7) | G1, G7 |
| **N8** | **Eski ön yüzü silme** | `uw_syntax`, `uw_lower` çalışma alanında yok | G8–G9 |

N2 ve N3 tablo tablo birlikte ilerler: önce betikler, sonra menü ve diyalog, sonra kalan gövdeler. Okunurluk hiçbir
zaman anlamı değiştirerek kazanılmaz: geri derlenince aynı işlem dizisi çıkmayan blok `ms { }` olarak kalır.

**Sonra gelenler (önceki sıra, değişmedi):** tür bilgisi (üç örnekte 2.852 gizli not → ≤ 142) · kendi kendine oyun
sınaması (`uw run --probe`, A1.4/A6/O0) · kalan dil boşlukları (H, D, E, I) · kayıt güvenliği (M1–M5) · `uw coverage` hızı.
Aynı yazıcı sonra başka modlara da uygulanır (X5: Light & Darkness).

**Paralel küçük hat:** her turda bir hata iletisi iyileştirilir (dosya:satır:sütun + ne yapmalı) ve LSP'ye aynen yansır.

**Kurallar:** Dile mekanik kelime eklenmez. Native adı uydurulmaz, kitten alınır. Her adım testle kapanır. Oyunu ekranda
açan iş yalnız sahibi bilgisayarı kullanmıyorken ve o seferlik onayıyla koşar. Sayılar komuttan yazılır.

**Riskler:** kimlik sırası bozulursa eski kayıtlar açılmaz: sıra `uw.lock`'ta sabit kalır, N3 bunu sınar. Güzel görünen
ama geri derlenmeyen çıktı en tehlikelisi: her blok yazılırken geri derlenip karşılaştırılır. TaleWorlds metni olan döküm
depoya girmez; yalnız kullanıcının kendi kopyasından üretilir.

## Durak sırası ve bağımlılık grafiği

```
S ──► A0 ──► A ──► B (B0 ilk) ──► C ──► E ──► D ──► F ──► G ──► H ──► I ──► J ──► K ──► L ──► M ──► N ──► O ──► P ──► Q ──► R ══► v2 (TurboUW)
 │      │                    │      │     │     ▲     │     ▲     ▲
 │      └─ A6 deney turu ────┼──────┼─────┴─────┼─────┼─────┘     │   (deney sonuçları: B yazmaç, D saat, E kanal, I taban)
 └─ biçim 2 kilit göçü ──────┘      └─ `ms{}` çekirdeği G'den önce ─┘     └─ I1 boş taban deneyi (A6) ─► I
```
**Sıra gerekçesi (CATISMA M5):** A0 bugün kayıt bozan üç hatayı (K1–K3) kapatır — her yeni depolama yapısı ondan sonra.
A sahanın gerçeğini ve deneyleri toplar (sonraki tasarımların seçenekleri deneye bağlı). B0 derleyiciyi katmanlar: B'nin
metin/konum/yazmaç işi, D'nin durum makinesi ve E'nin ezmesi tek tür denetimi ve UIR üstüne kurulur. C etkinlik modelini
(import, `when`), `class`'ı ve kayıt literal'ini verir. **E D'den önce:** E yalnız B'nin değer modeline dayanır ve Native
üstü modcunun en sık işi (başlangıcı ezmek, seçenek kapatmak); D'nin akış çerçevesi C'nin depo ve etkinlik modeline
dayanır. F–I okumayı, Native'i proje olarak, motorun kalanını ve boş tabanı; J–O varlık, std, araç, sağlamlık, pilot, kapı.

## Yapılanlar (baştan bugüne)

*Ölçüm: 2026-12-10 (taban `c5f6ce3`; komut: `pwsh assets/readme/make-progress.ps1`).
Tarihler `git log`, `docs/PROGRESS.md` ve `docs/arsiv/progress-2026-11.md`'den; adım sayıları bu belgedeki kimlikli
işaret kutularından (`make-progress.ps1`, arşiv kutuları dahil) sayıldı. Bu bölüm özettir; işaretlerin asıl yeri
durakların kendisidir. Önceki ölçüm 2026-12-05 idi.*

### Yol haritasından önce (A–O durakları yokken)

| Tarih (2026) | Ne yapıldı | Modcuya ne kazandırdı |
|---|---|---|
| 11-14 → 11-15 | Kurulum, araştırma, büyük mimari meclisi, Rust iskeleti | Native'in 27 tablosu (12815 kayıt) okunup birebir geri yazılıyor; Native'den dökülen proje 32/32 çıktıyı bayt bayt aynı veriyor; ilk deneme modu oyunda açıldı |
| 11-16 | Okunaklı yazım turları | Nesne yazımı, `fn`, `every`, çeviriler, ilk VS Code eklentisi |
| 11-21 → 11-22 | Yeni çekirdek dil; 17 açık kaynak mod incelendi | Motor kelimeleri kitten geliyor; zaman, ekran göstergesi, tuşlar, başlangıç akışı |
| 11-25 | "Özellik deposu değil, saf dil" hizalaması | Çekirdek dilden ulaşılan motor işlemi 901/1060 |
| 11-26 | Açık depo | Kaynak GitHub'da |
| 11-28 | Genel yapı taşları | Metin içinde değer, liste, ekran, savaş olayları, UW ile yazılmış ilk standart kütüphane; adlandırılan işlem 1013/1060 |
| 11-29 | Modun tamamı UW ile; oyunda deneme turları; Büyük Meclis 2 | `import`, menü, diyalog, yeni kayıt, kayıtlı metin; renk ve harita simgesi hataları düzeldi (oyunda doğrulandı); dil tasarımı `DIL_V1.md` donduruldu, bu yol haritası yazıldı |
| 11-30 | Büyük deneme modu *Free Company of Calradia* | Gerçek boyutta mod kitle derleniyor; ilk oyun turunun bulduğu derleyici hataları düzeldi |

### Durak durak

*Güncel kutu sayımı (2026-12-18, bu belgedeki `[x]`/`[ ]`/`[~]` kutuları, durak başlığı altında; arşivdeki kutular
dahil değil): S 2/4 · A 2/23 (+1 kısmi) · B0 2/6 · B 6/14 · C 7/16 · E 18/27 · D 10/15 · F 1/1 · I 6/6 · K 4/4 · L 8/10 ·
O 0/5 (+1 kısmi). G, H, J, M, N'nin adımları henüz kutusuz. Aşağıdaki tablo 2026-12-10 grup sayımıdır (arşiv dahil).*

| Durak | Biten / toplam adım | Tarih (2026) | Modcuya ne kazandırdı |
|---|---|---|---|
| **S** Stres sınavı ve kolaylık | 2 / 4 | 11-29 → 12-02 | Büyük bir hikâye modunun 113 mekaniği tasarıma karşı sınandı (95 tam yazılır, dil boşluğu 0); 10 mekanik Native ile yan yana ölçüldü. Kalan: S3 sadeleştirme meclisi, S4 |
| **A0** Native belleği | 11 / 11 | 11-30 → 12-02 | Mod artık Native'in kayıtlı verisinin üstüne yazmıyor (ilişkiler, ticaret fiyatları, metin yazmaçları). Ayrıca `v0.1.0` Windows sürümü: Rust kurmadan `uw build`. A0-1 oyun sınavının sonuç kaydı henüz yok |
| **A** Oyunda çalışsın ya da nedeni bilinsin | 9 / 30 | 11-29 (oyun turları), 12-05 → 12-10 | Hata `dosya:satır:sütun` ve öneriyle çıkıyor; `uw build --debug` bir seçeneğin neden görünmediğini oyunda yazıyor; `uw log` oyundaki betik hatasını `.uw` satırına bağlıyor |
| **B0** Derleyici iskeleti | 5 / 9 | 12-05 → 12-10 | Modcuya görünmeyen sağlamlık: çıktıyı koruyan altın testler, tür sözlüğü ve denetimci iskeleti, `uw_sim`; derleyicinin dev dosyası parçalara bölündü |
| **B** Değerler, fonksiyon, döngü | 14 / 22 | 11-28 → 12-10 (metin değişkeni, listeler gibi temelleri 11-28 → 11-29) | `while`/`break`/`continue`, yeni işleçler, `count/any/all/sum/min/max`, birden çok değer döndürme, `inline fn`, ölçek çıkarımı; kalan grup parçaları durak satırında açık |
| **C** Modüller, sistemler, kendi türün | 12 / 24 | 11-29 → 12-10 (`import` temeli 11-29) | `when` koşulu sağlandıkça çalışan sistemler, `class` ile kendi türün, kayıt literal'leri; kalan grup parçaları durak satırında açık |
| **E** Native'i ezmek | 18 / 27 | 12-06 → 12-10 | 27 tablonun tamamı `override` ile ezilebilir; betikler ve motor kancaları oyunda kanıtlı, gerisi oyun denemesi bekliyor |
| **D** Zamanla akan kod | 11 / 19 | 12-06 → 12-10 | `wait`/`start`, olaylar, `flows.lock`; kalan: takma ad sonrası karışım ve tuş beklemeleri |
| **L** Araçlar | 8 / 10 (2026-12-18) | 12-10 → 12-16 | `uw report`/`llm`/`graph --project`/`why`/`tries`, `uw lsp` (tanı, tamamlama, hover, tanıma git, anahat, referanslar), `std/debug.uw`; kalan L4 (elle vsix sınavı), L9 |
| **F** Native'i okumak | 1 / 1 kutu (2026-12-16) | 12-14 → 12-16 | `uw view` Native kodunun %95,4'ünü UW olarak okuyor (v1 kapısı ≥ %95 geçti) |
| **I** Sıfırdan dünya | 6 / 6 kutu (2026-12-16) | 12-13 → 12-16 | `base: empty` ile 27 tablonun hepsi sıfırdan `new`; `uw new --preset empty`; oyunda açılış denemesi bekliyor |
| **K** std | 4 / 4 kutu (2026-12-16) | 12-16 | Saf UW `std.list/time/settings/rand/curve/geo/debug/ui`; yeni `std/x.uw` otomatik keşif |
| **G, H, J, M, N, O** | kutusuz ya da açık | — | Planlı: eski ön yüz emekliliği, motorun kalanı, varlıklar, sağlamlık, pilot, v1 kapısı |

**Toplam (S–C kutuları):** 53 / 100 grup (eski ölçüm 2026-12-05: 27 / 100). E/D/L ayrıca: 18/27, 11/19, 3/10. Kutu "bitti"yi gösterir; oyunda deneme bekleyenler
`docs/CHECKUP.md`'dedir. Ağırlıklı yüzde (2026-12-10, `make-progress.ps1` ham modeli): v1'in %24,5'i testli (%26,5 iddia), kullanılabilir çekirdeğin %57,2'si testli (%60,8 iddia); kanıt merdivenli standart başlığı (**güncel resmî ölçüm 2026-12-11 akşamı**, taban `067b762` Tur10 sonu): v1 **%37,5**, çekirdek **%64,8**, aralık %35,8–%40,9 (önceki 2026-12-10 ölçümü %34,6 etiketliydi). Ayrı kapsam ekseni (2026-12-12 `uw coverage --json`, başlığa toplanmaz): genel %69,6.

## Nasıl okunur (biçim)

Biçim kuralları (durum işaretleri, durak şablonu, açılış/sonu taraması, ilerleme satırı): `docs/DEVELOPMENT.md` >
"Roadmap format". Kapanan maddeler `docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`'de; ilerleme betiği onları da sayar.

### İki durakta geçen işler (denetim E6): **ilk geçen durak sahibidir**, sonraki "kullan/doğrula" demektir
hardwired eksikleri A0.7 (E1 kullanır) · şema `default` C5.2 (E1 kullanır) · `aspects.toml` A0.9 (C4.2 genişletir) ·
`s68+` deneyi A6 (E5 sonucu uygular) · W1–W4 deneyleri A6 (D8 yalnız D-sınavlarını oynar) · Deney 13/B1.8 A6 (B2.8 uygular) ·
`triggers.lock` kararı A6 Deney 8 (M-D1 yalnız uygular). `$uw_save_schema` B3.9'da girer. Alex gerileme seti: C1.1/C2.4
`examples/alex`'i kırarsa göç `examples/c2_alex/` kopyasında yapılır; sahibinin `examples/alex`'i onayı olmadan değişmez.

---

## ⏵ S — Stres sınavı ve kolaylık turu (kod yok; tasarım kapanmadan kod başlamaz)
<!-- ilerleme: ağırlık=1.5 kapsam=çekirdek -->

**Amaç:** DIL_V1'i (a) gerçek bir büyük modun bütün mekanikleriyle ve (b) yazım kolaylığıyla sınamak; bulunan her boşluk
ve her gereksiz uzun yazım, kod yazılmadan önce DIL_V1'e meclisle işlenir.

**Neden şimdi (Claude kararı, 2026-11-29; sahibi "yararlı ne varsa ekle, karar senin"):** Büyük Meclis 2'nin karşı sınavı
yalnız 6 programla ve tek düzeltme döngüsüyle yapıldı (kota); sabah denetimi 3 boşluk daha buldu (DIL_V1 §22 G1–G3).
Sahibi ayrıca sözdizimini karışık buluyor. Sözdizimi değişikliği kod yazıldıktan sonra yapılırsa iki kez iş olur; A0 bellek
işidir ve sözdiziminden bağımsızdır ama S önce gelir ki B0'ın EBNF sözleşmesi son yazımla kurulsun.

**Girdi:** *Light & Darkness: Heroes of Calradia* mekanik envanteri (yerel, depoya girmez: `ornek mod mekanik arastirmasi
(stres testi)/light-and-darkness-report/`, 11 bölüm; mod Warband 1.153 Module System'i, WSE yok). Rapor davranış
envanteridir, modun kaynak kodu değil; "birebir" = aynı davranış.

**Adımlar.**
- [x] **S1 Stres sınavı.** *(2026-12-02: `docs/meclis/v2/STRES_LND.md` içindeki 113 mekaniğin tamamı `kit-meta/anlam/s1/` + `ops.json` kanıtlarıyla dolduruldu — 95 tam, 6 kısmen [dış varlık/motor], 2 motor sınırı, 3 doğrulanmadı, 7 kapsam dışı; **0 DIL_V1 dil boşluğu**.)* 11 bölümün her mekaniği için v1 ile tam program ya da yeterli parça yazılır
  (`docs/meclis/v2/STRES_LND.md`); her satırın sonucu: *tam yazılır / kısmen (neden) / motor sınırı (kit kanıtı) /
  doğrulanmadı*. Kit adları `kit-meta/easy/ops.json`'dan denetlenir, uydurulmaz. Öncelik: görev durum makinesi ve
  seçimler (1), yoldaşlar (5), artefakt ve kristal yükseltme (6), harita ve krallık simülasyonu (7), zindan ve boss (9),
  arayüz ve gelişim (10).
- [x] **S2 Kolaylık ölçüsü.** *(2026-12-02: M1–M10 üçlü karşılaştırması [Native MS · Bugünkü UW · UW v1] `docs/meclis/v2/STRES_LND.md`'ye işlendi; v1'in bugünkü UW'den uzun çıktığı yerler [G1, G4, G5 + yeni G7 HUD, G8 `otherwise`, G9 kayıt bayrak `const fn`] `docs/meclis/v2/S3_GUNDEM.md`'ye eklendi.)* Aynı 10 mekanik üç biçimde yan yana: Native Module System, bugünkü UW, v1. Ölçü: satır sayısı,
  modcunun bilmesi gereken kavram sayısı, ilk okumada anlaşılırlık (sahibinin "oh be" ölçüsü). v1'in bugünkü UW'den uzun
  olduğu her yer işaretlenir (bilinen: kısa yazımların `menu`/`talk` kalkması, KARAR §6 madde 2).
- [ ] **S3 Sadeleştirme meclisi.** S1 boşlukları + S2 işaretleri; koltuklar: dil mimarı, sahibi (kolaylık), kırmızı takım,
  sınav tasarımcısı. Kural: kolaylık **genel** yapıyla gelir (takma ad aynı AST'ye iner, mekanik kelime yok, P0 turnusolu);
  "bir anlam, bir yapı" ilkesi takma adın eski yazımla iki farklı anlam taşımamasıyla korunur. Kararlar `DIL_V1.md`'ye,
  SINAVLAR ve sınav metinleri yeni yazıma.
- [ ] **S4 İkinci düzeltme döngüsü.** SINAVLAR'daki 6 program ve STRES_LND son DIL_V1 ile baştan okunur; tutarsızlık kalmaz
  (ör. `key.numpad_8` → `key_numpad_8`).

**Bitti ölçüsü:** STRES_LND'de "kısmen" ve "doğrulanmadı" satırlarının her birinin nedeni ve kapanacağı durak yazılı;
"tam yazılır" dışı her satır ya motor sınırı (kit kanıtlı) ya bir durağın adımı; S2 tablosunda v1, bugünkü UW'den hiçbir
mekanikte daha uzun ve daha zor değil; DIL_V1 değişiklikleri meclis kaydıyla; `docs_map` yeşil. **İş tahmini:** bir tam
5 saatlik pencere (yalnız Claude, alt ajanlarla; kota kuralı TASARIM.md).

---

## A0 — Native belleği ve Anayasa temizliği (acil; iki şerit, tek kapı)
<!-- ilerleme: ağırlık=3 kapsam=çekirdek -->

> **Durak kapandı (2026-12-02, 11/11 madde).** Amaç, adımlar, sınav ve riskler: `docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`. İlerleme betiği arşivdeki kutuları da sayar.

---

## A — Saha gerçeği: oyunda görülen her şey çalışsın ya da nedeni bilinsin
<!-- ilerleme: ağırlık=4.5 kapsam=çekirdek -->

> Kapanan maddeler (8) arşivde (`docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`, ilerleme betiği sayar): A1.1, A1.2, A1.3, A2.1, A2.2, ağaç vuruşu, K-RENK, K-SİMGE.

**Amaç:** Önce hatayı görmeye yarayan araç; sonra sahibin bulduğu 5 sorunun kök nedeni (genel çözümle) ve oyunda bekleyen her sınav kapanır; motor davranış deneyleri tek turda ölçülür ki sonraki duraklar ölçülü motor
bilgisine dayansın. Yeni dil yapısı yok (yalnız hata düzeltmesi, araç ve ölçüm).
**Neden şimdi / sıra gerekçesi:** 9 sınav oyunda denenmeden yeni kat çıkmak kum üstüne bina. "Seçenek neden yok" sorusu elle teşhisle 3 oturum yedi (`E2/5` §2.9): araç **A'nın ilk adımı**; her sonraki durak bununla ucuzlar.
A0 önce çünkü A6 deney turundaki liste/alan sınavları K1'den etkilenir. **Giriş koşulu:** A0 bitti (A0.4 kapısı yeşil, A0-1 oyunda geçti).

**Tasarım kararları:** U15 (`uw build --debug` çekirdekte, koşul parçalama yalnız yan etkisiz ifadede, `uw log`) · U14 (altın test + kit derlemesi; `uw_sim` B0'da, burada yok) · U8 (deney 14) · U13 (kayıt etkisi) ·
M1 §6 W1–W4 ve M3 §6 deneyleri bu durağın deney turuna alınır. **Değirmen bulgusu:** üretilen koşul DOĞRU (`target/uw-build/alex/staging/module_game_menus.py:77-93`: `store_troop_gold` → `val_mul 1000` → `ge 500000`,
sonra `call_script script_uw_mill_has_mill` → `eq 0`; seçenek `village` menüsünün sonuna `add_option`); sınav kendi koşuluna uymuyor: `examples/alex/main.uw:20` `player.add_gold(400)` ama `features/mill.uw:19` `>= 500` (bina 400 altınla
**hiç** görünmez; CHECKUP "500+ altın varken" diyor, sahibin gerçek altını belirsiz). Bu yüzden eski A3.1 "derleyici şüphelisi" büyük olasılıkla yanlış; yine de A1 aracı bunu yeniden gösterir (adım A4.1). `examples/alex` bu durakta **okunur, değiştirilmez**
(düzeltme sahibinin dosyalarında sahibinin onayıyla; derleyici kodunda değil).

**A1 Araç (ilk adım)**
- [~] **A1.4** (2026-12-05: `examples/log_probe/` kuruldu, CHECKUP'ta sahibine tek adım; gerçek `rgl_log.txt` gelince `crates/uw_cli/tests/fixtures/rgl_log_sample.txt` onunla değişir) Bilerek hatalı mini mod (`examples/log_probe/`, UW dosyası: liste dışı indeks + var olmayan betik çağrısı): sahibi bir kez açar → `rgl_log.txt` kopyası fixture olur. Oyun adımı: yeni oyun, görülen satırı sahibi yapıştırır.

**A2 Başlangıç akışı + C ekranında ad (sahibin 1. ve 5. maddesi; büyük olasılıkla tek kök)**
> **[belirsiz] (CHECKUP 1–2, 2026-11-29 sınıflama):** dil, denenen her kit işlemini yazabiliyor (`main.uw:33-49` →
> üretilen `staging/module_game_menus.py:15-27`: menü 0 `change_screen_return`, `start_phase_2` girişinde ad/yüz/parti adı +
> `set_jump_mission`/`jump_to_scene`/`change_screen_mission`); ekranların çıkması üç deneyle motor sınırı adayı
> (`docs/bilgi/baslangic-akisi.md` D4b). Makro değil (yanlış üretim yok), mikro da kanıtlanmadı. **Yeni ipucu (mikro aday):** Native
> `start_phase_2` seçeneği Praven'e gitmeden önce `$current_town = p_town_6` ve `$g_starting_town` atar
> (`Module_system 1.171/module_game_menus.py` `start_phase_2` > `town_1`); sınav bunları atamadan `town_center`'a atlıyor →
> "Praven'de başlamıyor" bundan olabilir. Aday satır: `global.current_town = party.town_6` (+ `global.g_starting_town`).
> Kapatacak deney: A6 #5 (`set_player_troop`) + bu aday satırla bir yeni oyun.
- [x] **A2.3** Test: `crates/uw_core/tests/start_flow.rs` ve `examples/alex` altın derleme testi başlangıç menü satırlarını sabitler. Oyun sınavı A-1 (aşağıda). **Bitti (2026-12-07):** golden `alex_start` (`examples/alex/main.uw` başlangıç menüleri), `start_flow.rs`.

**A3 Yarış bayrakları yere otursun:** **[mikro] (CHECKUP 3):** `race.uw:29-36` konumu yere indirmiyor; kit işlemi var
(`header_operations.py:359` `position_set_z_to_ground_level`, "only works during a mission"). Düzelten satır (derlendi, üretilen
`(position_set_z_to_ground_level, pos60)` doğru yazmaçta): `pos.z_to_ground_level = p` (`pos.spawn = p`'den önce). **Kolaylık notu
(makro listesinde):** çağrı biçimi `pos.z_to_ground_level(p)` "unknown property" verir; tek konum parametreli işlem setter sayılıyor.
[ ] A3.1 `features/race.uw` bayrak konumu `pos.z_to_ground_level` ile (derleyici değişmez; dosya sahibin onayıyla). [ ] A3.2 `docs/kilavuz/UW_KILAVUZU.md` konum bölümüne "nesneyi yere indir" örneği.
**A4 Değirmen:** **[makro K3, 2. turda düzeltildi; aşağıdaki mikro notu eksikti] (A8 "Dil/derleyici işleri" K3)** · **[mikro] (CHECKUP 4):** `main.uw:20` bugün `player.add_gold(300)` (eski not 400 diyordu), `mill.uw:19`
`player.gold >= 500`; üretilen koşul doğru (yukarıdaki değirmen bulgusu). Düzelten satır: `player.add_gold(600)` (main.uw) ya da
`mill.uw` fiyatı 300. [ ] A4.1 A1.1 aracı çalışınca sahibin alex'ine bir kez oyunda bak: `--debug` satırı altın 400 olduğunu gösterir (beklenen) → düzeltme `mill.uw` 500 → 300/400 (sınav kendi ön koşulunu kurar, E2/8 §2) ya da `main.uw` başlangıç altını 500+.
      [ ] A4.2 Seçenek yine yoksa (altın yeterken): Native `village` menüsünde 21+ seçenek sınırı [HİPOTEZ] — derlemde en çok seçenekli menü ve motor sınırı tek deney (A6 #19); `$current_town` köyde dolu mu (`uw explain`).
      [ ] A4.3 Test: golden `menu_option_fn_cond` (koşul `and` + kullanıcı `fn`, bugünkü doğru çıktıyı sabitler; hatayı DEĞİL doğruluğu kanıtlar).
**A5 Gizlilik kütüphane gibi:** **[mikro] (CHECKUP 5):** `stealth.uw:16-25` `every 0.5 seconds` her sahnede koşar ve
`not a.is_ally` kasabalının/muhafızın hepsini "düşman" sayar (kit: `agent_is_ally` = oyuncu tarafı, düşmanlık değil). Düzelten
satırlar (derlendi; üretilen `agent_get_team` + `teams_are_enemies`): `let mine = player.agent.team` · `for a in agent where
a.is_alive and a.is_human { if game.teams_are_enemies(a.team, mine) { … } }`; "konuşurken de" için sistem yalnız seçilen
sahnede çalışmalı (A5.2). [ ] A5.1 `stealth.uw` → `lib/sight.uw` `fn sees(watcher, target) -> number` (mesafe, görüş hattı, eğilme; düşman = kit takım kelimeleri, `not is_ally` değil), sistem kendiliğinden çalışmaz.
      [ ] A5.2 Kullanım örneği bugünkü dille: yalnız `mission_template` koşulunda `if` ile (koşullu sistem `when` C'de). [ ] A5.3 Sınav A-4.

**A6 Deney turu (tek sıralı sayfa; her deney ≤5 dk, tek gözlem; `docs/CHECKUP.md`)**
- [x] **A6.0** *(Denetim 2026-12-18: `uw build --experiment <dosya.py|->` `crates/uw_cli/src/build.rs` + `patchload.rs`'te var, birim testi `build.rs` (W5-11); golden `experiment_patch` adıyla değil.)* Çekirdekte yazılamayan deneyler (5, W-wait, 8, 15, I1) için tek kullanımlık ham yama yükleyici: `uw build --experiment <dosya.py>` staging'de UW çıktısından sonra `uw_runtime.py` işlevlerini (`replace_body/prepend_ops/append_ops`) uygular;
      rapora "DENEY YAMASI" basar; üretim derlemesinde bayrak yok. Test: golden `experiment_patch`.
- [ ] **A6.1** Sayfa şu sırada (tüm kaynak: E2/3 §7 deney 1-12, E3/3 13-15, M1 W1-W4, M3 §6, S1, I1; kopyalar birleştirildi): her satır "ne gözlenir → sonuca göre ne"; sonuç `docs/bilgi/`'ye [DENEY], satır CHECKUP'tan silinir.

| # | Deney | Kod | Sonuç → karar |
|---|---|---|---|
| 1 | A0-1 Native belleği (yoldaş ilişkisi + liste + köy fiyatı) | alex | geçmezse A0.3/A0.2 kökü |
| 2 | Deney 14: `s68`/`pos64` yaz-oku | çekirdek | olumlu → havuz üst bölge (A0.6); olumsuz → ölçülmüş havuz |
| 3 | Deney 13: `troop_set_slot <depo> 5000`, .sav boyu, yükleme | çekirdek | büyük slot kayda giriyor/şişiyorsa depo sütun sınırı küçülür |
| 4 | Deney 4/K9-oyun: köy büyüğü + `{s64}` metni, sonra "my Lord" | çekirdek | hitap bozulursa atlas canlılık ölçüsü genişler |
| 5 | Deney 1: `set_player_troop` + `change_screen_map` | çekirdek | A2 çözümü |
| 6 | Deney 2/W2: haritada aralık 0 basit tetik sayacı; duraklamada/menüde | çekirdek | M1 harita adımlayıcısı biçimi |
| 7 | W1/Deney 12: görevde 60 sn sonra `store_current_hours` | çekirdek | değişiyorsa E-M1 uyarısı kalkar |
| 8 | W3: aralık 0 haritada 16×5 durum, harita FPS düşüşü | çekirdek | >%2 ise saatlik dağıtıcıya katla |
| 9 | Deney 7/W4: `wait`'li kayıt (haritada 2 gün; görevde 30 sn) | ham yama (A6.0) | kalan süre; kuşak iptali günlüğü |
| 10 | Deney 3: `start_background_presentation A` + `start_presentation B` | çekirdek | HUD menü ekranında kalır mı |
| 11 | Deney 5: `game_get_troop_wage` yalnız `reg0` / yalnız `trigger_result` / ikisi / iki kez | ham yama | `hooks.toml` kanalı daralır mı, son yazan kazanır mı (M3 K5) |
| 12 | Deney 6: yeni `"@…"` metni öne ekle, eski kaydı yükle | çekirdek | quick string kayıtta mı (B1.8) |
| 13 | Deney 8: eski tip `triggers` `ti_once`, kaydet, tetiği kaydır, yükle | ham yama | `triggers.lock` gerekir mi |
| 14 | Deney 9: `menu_demo` (eski ön yüz `override/change option/remove option`) | eski ön yüz | M3 §7.10 görünüm eşitliği |
| 15 | Deney 10: `try_for_range 0..N` N=1e5/1e6/1e7 donma süresi | çekirdek | `while c max N` varsayılan sınırı (U3) |
| 16 | Deney 11/S1: derle, kaydet; alan+liste+asker ekle, derle; eski kaydı yükle | çekirdek | "kayıtlar çalışıyor" cümlesinin önkoşulu; gerileme setinin 6. adımı |
| 17 | Deney 15 + E-3: boş gövdeli `game_*` ya da eksik betik; kit kaydı elle değişti → parmak izi | ham yama | I1 `required = true` listesi; M3 K7 |
| 18 | I1 kodsuz: boş taban (`base empty`, dil kodu yok) → yeni oyun, savaş, kasaba, ücret | ham yama (kit boş modül) | hangi hardwired/`game_*` gerekir (M3 K11/K12) |
| 19 | Menü seçenek sınırı: `village` menüsüne 25. seçenek | çekirdek | A4.2 hipotezi |
| 20 | Eski kuyruk: telefon, notlar, kamp, sinematik, VN, dost selamı, yeni asker, ağaç, hesap makinesi, Excel, sıralama, envanter, ekran X/Esc | alex (tuş/yer CHECKUP'ta) | her geçmeyen için kök + altın test |
- [ ] **A6.2** Sahibi oynar; geçmeyen her madde için kök neden + düzeltme + altın test (mod koduysa mod kodu). **A6.3** Sonuçlar KNOWLEDGE/`docs/bilgi/`'ye [DENEY]; sınav listesi işaretlenir.

**A7 Qwen kalanları:** [ ] A7.1 P4 `kit-meta/aciklama` fiil karşıtlığı testi (`add/remove`, `get/set`, `enable/disable`). [ ] A7.2 P5 metin sayı yazmacı ifade başına 52'den (`quick_strings.lock` büyümesi durur). [ ] A7.3 P6 `and_or_not`,
`if_else_chain` altın testleri çekirdek dilde de. [ ] A7.4 `cond_not` çok koşulda `this_or_next` gözden geçirme (`lower/mod.rs:3530-3554`). [ ] A7.5 `const` süre ifadede (`mission.time + REST`).

**A8 Sahibinin 2026-11-29 öğleden sonra deney turu** (13 sınav: 8 çalıştı, 4 kısmen, 1 çalışmadı; ayrıntı KNOWLEDGE [DENEY 2026-11-29b]).
Her madde önce **derleyici mi, sınav kodu mu** ayrımıyla açılır (sınav kodu `examples/alex` = sahibinin onayıyla düzelir).
- [ ] **A8.1 Dost selamı yanlış metin** (öncelik 1): ilişkisi >10 iki lord da Native'in evlilik/ziyafet satırını söyledi. Hipotez
  sırası: (a) K2 yazmaç çakışması (UW metni `s60-67`, Native hitap/evlilik metinleri `s64-67`) → A0.6 ile birlikte; (b) yeni
  diyalog satırının Native durumuna eklenirken sırası/hazırlık satırı kayması (`dialog.<durum>[n]`, DIL_V1 §12.2). Test:
  üretilen `module_dialogs.py` satırı + `--debug` ile metnin hangi yazmaçtan geldiği.
  > **[belirsiz, büyük olasılıkla mikro] (CHECKUP 6, sınıflama 2026-11-29). K2 hipotezi bu satır için ÇÜRÜDÜ:** üretilen satır
  > (`staging/module_dialogs.py:10-27`, derlenmiş `out/conversation.txt:17`) metni `s61`'e kendi koşulunda yazıyor; Native
  > hazırlık satırının `s64-67` yazması (`conversation.txt:3`, op 2320 × `64..67`) onu bozmaz. Sıra da doğru: `insert_before_state`
  > hazırlık satırının (`(eq,1,0)` ile biten, kit `module_dialogs.py:47`) **arkasına**, ilk gösterilen `start` satırının önüne koyuyor.
  > **Asıl neden adayı:** sınav sonraki durumu `lord_start` seçmiş; Native `lord_start`'ın ilk satırı lordun günlük yorumudur
  > (kit `module_dialogs.py:6094` `(gt,"$g_comment_found",0)` → `{s42}`; yorum hazırlık satırında bulunur, `:128-149`), ardından
  > düğün satırları (`out/conversation.txt:638-639` `wedding_ceremony_bride_vow`, `lord_wedding_reschedule`). Yani lord bizim
  > cümleyi söyleyip hemen ardından Native'in yorum/ziyafet cümlesini söylüyor olabilir. Düzelten satır (sınavda, derlenip
  > denenmeli): `talk start -> lord_pretalk "Ah, {player.name}, my friend! …" when …` (`lord_pretalk` = "Anything else?" →
  > `lord_talk`, kit `module_dialogs.py:7638`). Kapatacak deney: lordla konuş, "my friend" satırından sonra bir tık: evlilik/ziyafet
  > cümlesi **ikinci** satır mı (→ mikro, kanıtlandı) yoksa bizim satır hiç çıkmıyor mu (→ makro, yeniden açılır).
- [ ] **A8.2 Ağaç kesme** (çalışmadı): ağaç devrilmiş hâlde, can çubuğu yok. Hipotez: (a) `like destroy_tree_a` kopyası zaten
  devrilmiş meshi alıyor; (b) `spawn_scene_prop` ile doğan nesnede `init` olayı/`hit_points` yazımı çalışmıyor. Test: üretilen
  `module_scene_props.py` kaydı ve init tetiği; Native'de kesilebilir ağaç kaydı kitten bulunur (ad uydurulmaz).
  > **[mikro] (CHECKUP 7):** (a) doğrulandı: `destroy_tree_a` meshi devrik ağaçtır, kit onu yol engeli olarak da kullanır
  > (kit `module_scene_props.py:353` ve `:2287` `obstacle_fallen_tree_a`). (b) üretilen kayıt `("cuttable_tree", 34816, …)`
  > = `0x8800` = `sokf_destructible|sokf_show_hit_point_bar` (`header_scene_props.py:19,23`), **`sokf_moveable` yok**; kitin can
  > çubuklu her yıkılabilir nesnesi `sokf_moveable` taşır (`module_scene_props.py:360,645,875`) ve init'te `scene_prop_set_hit_points`
  > yazar (`:648-651`, UW'nin ürettiğiyle aynı). Düzelten satırlar (derlendi → `("cut_tree", 100352, "tree_a01", …)`):
  > `new scene_prop cuttable_tree like tree_a01 { scene_prop_flags [sokf_moveable, sokf_destructible, sokf_show_hit_point_bar] }`
  > (`tree_a01` ayakta ağaç, kit `module_scene_props.py:2347`).
- [ ] **A8.3 Sinematik**: kamera çalıştı ama (a) "Chapter I" yazısı çıkmadı, (b) tuşa tekrar basınca yarıda kesip baştan
  başlıyor, (c) kamera hareketinde oyuncu WASD/fare ile kontrol ediliyor. (b) D durağının akış `max`/`cancel` kuralıyla genel
  çözülür; (c) için kitte oyuncu denetimini kilitleyen işlem aranır (kitten; yoksa motor sınırı olarak yazılır); (a) A6'da.
  > **(a) [makro] K-RENK + [belirsiz]** (CHECKUP 8): sınav yazının rengini vermiyor; kit metin katmanlarına hemen hep renk verir
  > (kit `module_presentations.py`'de `create_text_overlay` sonrası `overlay_set_color` 117 kez) ama UW'de `t.color = #FFFFFF` bugün
  > `(overlay_set_color, ":t", 16777)` üretiyor (1000'e bölünmüş). Önce K-RENK düzelmeli; sonra `t.color = #FFFFFF` ile denenir.
  > **(b) [mikro]:** `cinema.uw:21` `while key.pressed(numpad_3)` oynarken de koşuyor. Düzelten satır (derlendi):
  > `while key.pressed(numpad_3) and playing == 0 {`. **(c) [mikro]:** kit işlemi var: `agent_set_no_dynamics` "required for
  > cut-scenes" (`header_operations.py:835`), UW'de `agent.no_dynamics` (derlendi → `(agent_set_no_dynamics, …, 0)`). Düzelten
  > satırlar: başta `player.agent.no_dynamics = 0`, bitişte `= 1`. Fare/WASD girişinin tamamen kesildiği oyunda doğrulanacak.
- [ ] **A8.4 Konuşma kutusu portresi**: yüz yerine tüm gövde, konum kaymış, arka plan mavimsi. Neden sınav kodunda:
  `tableau_material.game_party_window` tüm gövde verir; kitte portre/yüz tableau'ları ayrı (doğrusu kitten seçilir). Arka plan
  modcunun kendi kodudur: kitin `create_mesh_overlay`, `overlay_set_color`, `overlay_set_alpha`, `overlay_set_size`
  işlemleriyle yarı saydam kutu yazılabilir (dil izin veriyor; sınav C6 `std/ui.uw` ile örnek olur).
  > **Portre [mikro] (CHECKUP 9):** kit ekranları yüz/bust için `tableau_troop_note_mesh` kullanır (kit `module_presentations.py:9598`,
  > kayıt `module_tableau_materials.py:550`). Düzelten satır (derlendi → `create_mesh_overlay_with_tableau_material … "tableau_troop_note_mesh"`):
  > `face = ui.mesh_with_tableau_material(-1, tableau_material.troop_note_mesh, troop.npc1)`. Konum kayması: yerleşim, mikro.
  > **Mavimsi arka plan [makro] = K-RENK:** `story.uw:31` `bg.color = #0E1116` (koyu gri) yazılmış ama üretilen değer 1000'e
  > bölünüyor (#0E1116 = 921878 → 921 = `#000399`, koyu mavi). Aynı ailede alex'in bütün ekran arka planları:
  > `staging/module_presentations.py:102` `1972` (`calc.uw:72` `#1E1A14`), `:217` `1053` (`#101418`). Bildirimsel HUD rengi doğru
  > (`:24` `15260064` = `#E8D9A0`). Sınav kodu doğru; dil yanlış üretiyor.
- [ ] **A8.5 Kamp görseli**: kamp kuruldu ama haritadaki parti simgesi kamp görünümüne geçmedi. Native kampın simgeyi nasıl
  değiştirdiği kitten okunur (`uw explain` / atlas); sınav kodu buna göre düzelir. Derleyici hatası beklenmez.
  > **Kamp [mikro] + şehir simgesi yolu [makro] = K-SİMGE (CHECKUP 10).** Native: kamp seçeneği yalnız
  > `$g_player_icon_state = pis_camping` atar (kit `module_game_menus.py:3020`, sabit `module_constants.py:622-623`); simgeyi her
  > karede çalışan basit tetik değiştirir (kit `module_simple_triggers.py:2380-2401`: durum → `icon_camp` → `party_set_icon p_main_party`).
  > `camp.uw` bunu yapmıyor. Düzelten satırlar (derlendi → `(assign, "$g_player_icon_state", pis_camping)`):
  > `option set_up_camp` içinde `global.g_player_icon_state = pis.camping`, `option leave` içinde `= pis.normal`.
  > **Sahibinin ölçüsü ("oraya şehir simgesi bile koyabilmeliyiz"):** genel yol `party.main_party.icon = map_icon.town`
  > (`party_set_icon`, `header_operations.py:729`, UW adı `party.icon`) bugün **yanlış üretiliyor**:
  > `(store_div, ":_uw0", "icon_town", 1000)` → `(party_set_icon, "p_main_party", ":_uw0")` (simge kimliği 0'a iner). Not: doğrudan
  > `party_set_icon` Native tetiğiyle çakışmaz; tetik yalnız durum değişince yazar (kit `module_simple_triggers.py:2399`
  > `neq … $g_player_party_icon`).
- [ ] **A8.6 Hesap makinesi görünümü**: çalışıyor, düğmeler bazen takılıyor, görünüş kötü. Önce sınav kodu (yerleşim); takılma
  tekrarlanırsa olay/presentation sırası incelenir.
  > **Görünüş [makro] = K-RENK (CHECKUP 11):** `calc.uw:72` `bg.color = #1E1A14` → üretilen `1972` (koyu mavi); yerleşim mikro.
  > **Takılma [belirsiz]:** `ui.button` = kitin `create_button_overlay`; kapatacak deney K-RENK düzeldikten sonra: hangi tuş, kaç
  > hızlı tık, takılınca Esc çalışıyor mu (tek gözlem).
- [ ] **A8.7 Başlangıç akışı** (A1/A2'nin kanıtı güçlendi): stat ve ad ekranı, ardından yüz editörü çıkıyor; girilen ad ve yüz **Yeni kanıt (2026-12-05, sahibi, steve):** menü 0 `change_screen_map` zinciri yalnız erteliyor; C ile yaratma kipi + kayıt sorusu + yüz editörü + `start_phase_2` + tüccar prologu geri geliyor (`docs/bilgi/baslangic-akisi.md`). A2.1/A2.2 öncelik.
  sonra kodun `const` değerleriyle eziliyor, ama C ekranında ad yine değiştirilebiliyor. Akış atlaması tam değil: A1.1–A1.3 bu
  iki ekranı (stat/ad ve yüz) ayrı ayrı hedefler.
  > **[belirsiz] (CHECKUP 1–2):** sınıflama ve aday satır A2 başında.

**A8 sınıflama listeleri (2026-11-29, kural: KARARNAMELER "Oyun bulgusu önce sınıflanır").** Kanıt satırları yukarıdaki maddelerde;
önerilen satırlar ayrı bir deneme projesinde (`target/uw-build/probe`) derlendi, `examples/alex` değişmedi.

*Sınav düzeltme listesi (mikro, sahibinin onayıyla `examples/alex`'e):*
1. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 1): `camp.uw` kamp seçeneği: `global.g_player_icon_state = pis.camping`; "Break camp": `= pis.normal` (CHECKUP 10). Dinlenmede ayrıca `global.g_camp_mode = 1`: Native dinlenme bitince simgeyi kendisi normale döndürür (kit `module_simple_triggers.py:134-138`).
2. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 2): `tree.uw`: `like tree_a01` + `scene_prop_flags [sokf_moveable, sokf_destructible, sokf_show_hit_point_bar]` (CHECKUP 7).
3. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 3): `cinema.uw`: `while key.pressed(numpad_3) and playing == 0`; `player.agent.no_dynamics = 0` başta, `= 1` sonda; yazıya `t.color` (K-RENK sonrası; **uygulanmadı**) (CHECKUP 8).
4. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 4): `story.uw`: `tableau_material.troop_note_mesh`; portre/kutu yerleşimi (CHECKUP 9).
5. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 5): `race.uw`: `pos.z_to_ground_level = p` (CHECKUP 3).
6. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 6): `main.uw`/`mill.uw`: başlangıç altını ≥ 500 ya da fiyat 300 (CHECKUP 4) — uygulanan: `mill.uw` fiyatı 300 (metin, koşul, `remove_gold`); `main.uw` sahibinin açık değişikliği yüzünden dokunulmadı.
7. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 7): `stealth.uw`: `game.teams_are_enemies(a.team, player.agent.team)`; yalnız seçilen sahnede (CHECKUP 5).
8. [x] uygulandı, oyunda bekliyor (CHECKUP deneme 8): `friend.uw`: `-> lord_pretalk` (önce A8.1 deneyi) (CHECKUP 6). **2. turda geçti (a–d): A8.1 [mikro] kanıtlandı, K2 bu satırda yok.**
9. `main.uw` aday: `global.current_town = party.town_6` (A2 deneyiyle) (CHECKUP 1) — uygulanmadı, A2 deneyine kalır.

*2. tur (2026-11-29c) sınav düzeltmeleri — [x] uygulandı, oyunda bekliyor (sahibinin onayı "evet uygula"):*
10. `camp.uw` dinlenmede `global.auto_menu = campsite` (kit `module_simple_triggers.py:125-128`): haritaya tıklayınca kamp menüsü geri gelir. [mikro]
11. `cinema.uw` `no_dynamics` sırası çevrildi: başta `1` (dondurur), sonda `0` (kit düğün sahnesi `module_mission_templates.py:4450`). [mikro]
12. `story.uw` `face.size = (0.20, 0.20)`, `face.position = (0.06, 0.08)` (kit portre boyutu verir: `module_presentations.py:9599-9601`). [mikro]
13. `sprint.uw` `and player.agent.horse < 0` (kit `agent_get_horse`, `header_operations.py:775`): atta koşma/stamina yok. [mikro]
14. `tree.uw` tanı: init/hit mesajları + Numpad 8 `dummy_a` (deney; kök [belirsiz]). Gizlilik: kod değişmedi, deneme kolaylaştırıldı.

- [ ] **K3 (zaten A0'da) = değirmen (2. tur, CHECKUP 2026-11-29c):** 10.000 altınla da seçenek yok. Üretilen koşul doğru
  (`staging/module_game_menus.py:81-97`: `ge 300000` ve `script_uw_mill_has_mill` → `eq 0`), ama `has_mill` party slot 250'yi
  okuyor (`staging/module_scripts.py:245`, `examples/alex/slots.lock:19 mill = 250`) ve 250 Native'de
  `slot_town_trade_good_prices_begin` (`Module_system 1.171/module_constants.py:540`): köyün mal fiyatı (≠ 0) okunuyor →
  seçenek hiç görünmez. Önceki `[mikro]` sınıflaması (A4: altın) **eksikti**: asıl kök makro K3. Düzeltme A0 (party alanları
  Native aralığının üstüne); sınav kodu doğru, değişmez.
- [ ] **Esc ekranı kapatmıyor, duraklatma açılıyor (2. tur 9b) [belirsiz; 3. turda gerileme olmadığı kanıtlandı, aşağıda]:** üretilen tetik her görev şablonunda
  `(ti_escape_pressed, 0, 0, [(is_presentation_active, "prsnt_uw_calc_calc")], [(presentation_set_duration, 0)])`
  (`staging/module_mission_templates.py:23-30`; toplam 246). 444e0b4 yalnız 8 özellik dosyasına dokundu (hesap makinesi/Esc
  yok): bizim değişikliğimizden gelen gerileme kanıtı yok. Tek oyunculu görevde motorun `ti_escape_pressed` varken de
  duraklatma menüsünü açıp açmadığı KNOWLEDGE'ta hâlâ [HİPOTEZ]; 1. turdaki "çalıştı" büyük olasılıkla başka bir ekranla
  denendi. Kapatacak deney: aynı yerde (Praven sokağı) telefon, hesap makinesi, Excel açıkken Esc, ayrı ayrı. Motor açıyorsa
  makro (Esc yolu `ti_escape_pressed` olamaz; başka kanca/sunum bayrağı aranır).
- [ ] **"Chapter I" yazısı (2. tur 3e; 3. turda yine yok) [belirsiz; 4. turda HUD yazısıyla ayrıştırılıyor, liste 17]:** ekran açılıyor ve sırası doğru (HUD sunumu `neg|is_presentation_active
  "prsnt_uw_cinema_chapter"` ile bekliyor, `staging/module_scripts.py:711-719`; başlatma `:741`). Adaylar: (1) yazıya renk
  verilemiyor (K-RENK) ve varsayılan renkle görünmüyor; (2) sunum bayrağı 0 (`module_presentations.py:172-173`). Kapatacak
  deney K-RENK düzeldikten sonra `t.color = #FFFFFF`.


*3. tur (2026-11-29d) sınav düzeltmeleri — [x] uygulandı, oyunda bekliyor:*
15. `camp.uw` menü metni "Rests taken in this camp" (sayaç gece değil dinlenme sayıyor). [mikro]
16. `tree.uw` vuruş mesajı hasarı `trigger.param_2` ile düşüyor (kit tetiği hasar düşmeden çalışır, `header_triggers.py:44-48`). [mikro]
17. `cinema.uw` "Chapter I" yazısı ekran yerine HUD yazısı (`ui.text … visible = playing == 1`): HUD renkleri doğru üretiliyor
    (`staging/module_presentations.py:19-20` `16777215`), ekran renkleri değil (K-RENK). Ekran tanımı K-RENK sonrası deney için duruyor. [mikro + tanı]
18. `story.uw` portre `0.35`, uzun satır `^` ile ikiye bölündü (panelden taşmasın). [mikro]
19. `stealth.uw` sahibinin istediği sürekli durum yazısı: üst ortada kırmızı EXPOSED / turuncu SEARCHING (görüş kaybından 5 sn) /
    sarı CAUTIOUS (düşman 2× menzilde, görmüyor) / mavi HIDDEN; dört `ui.text` + `visible` (renkler doğru: `14695473` = `#E03C31`). [mikro, sınav isteği]

*4. tur (2026-11-29e) sınav düzeltmeleri — [x] uygulandı, oyunda bekliyor:*
20. Sinematik boyunca HUD yazıları/çubuğu ve koşma kapalı: `stamina.uw`, `headcount.uw`, `stealth.uw` `visible … cinema.playing == 0`,
    `sprint.uw` koşulu `cinema.playing == 0` (dosyalar kütüphane gibi: `import cinema`). [mikro]
21. `stealth.uw` sahibinin sırası: EXPOSED → SEARCHING (10 sn) → CAUTIOUS (40 sn'ye dek) → HIDDEN; düşman yoksa yazı yok
    (şehir sokağı temiz). [mikro]
22. `tree.uw` mesajda kalan can 0'ın altına inmez. [mikro]
23. `story.uw` portre `0.55` (kit 0.5 kullanır, `module_presentations.py:9599-9601`), yazılar ve düğmeler sağa kaydı. [mikro]
24. `camp.uw` deneme seçenekleri: "Test: show my party as a town on the map" (`party.main_party.icon = map_icon.town`) ve
    "Test: show my party normally again" (`global.g_player_party_icon = -1`: kitin kare tetiği olağan simgeyi geri koyar,
    `module_simple_triggers.py:2399-2401`). Bugün K-SİMGE yüzünden yanlış üretiliyor (`staging/module_game_menus.py:76`
    `store_div … icon_town, 1000`); derleyici düzeltmesi gelince denenecek. [sınav + K-SİMGE deneyi]

*Sahibinin dil soruları (4. tur, "en az 2 makro soru"):*
- [ ] **"Tanımladığım özellik yalnız belli yerlerde çalışabiliyor mu?"** [makro: dilde planlı, bugün yok] DIL_V1
  `when mission.template == mission_template.x { … }` (`docs/meclis/v2/DIL_V1.md:275`) = ROADMAP **C** (koşullu sistem).
  Bugün yalnız gövdede `if` ile (ör. `game.current_scene == scene.x`, kit `store_current_scene`) yazılabiliyor; sistem yine her
  sahnede koşuyor. Sınav bu turda "düşman yoksa gösterme" ile geçici çözüldü.
- [ ] **"Kendi görev sahnemi (ör. gardiyanlardan saklanarak zindandan kaçış) kurup oyunda kullanabilir miyim?"** [makro: dilde
  planlı, bugün yok] DIL_V1 §12.1 `new mission_template.x { flags …; entries …; on … }` ve `new scene` (27 tablonun hepsi,
  `DIL_V1.md:318-324`); derleyicide henüz alçaltma yok (`crates/uw_core/src/lower` içinde `new mission_template` geçmiyor).
  Bugün yalnız kitin hazır şablon/sahneleriyle (`mission.jump = mission_template.x`, `scene.x.jump()`). Hedef sınav:
  "zindandan kaçış" (yeni şablon + gardiyanlar + gizlilik yazısı) — C ve kayıt (`new`) durağının oyun sınavı adayı.
- [ ] **Kamp dinlenmesi 8 saat dolmadan menüye dönüyor [belirsiz]:** Native `village_steal_cattle` de aynı çifti kullanır
  (`module_game_menus.py:8138-8139`). Kapatacak deney: Native'in kendi "Take an action → steal cattle" (3 saat) erken dönüyor mu.

*Sınav istekleri (yeni sınav, dil sorunu değil):*
- [ ] **Gezilebilen kamp** (sahibi, 3. tur): "kampta gezilebilen yoldaşlarımızın olduğu bir kamp" — kamp menüsünden bir sahneye
  (kit: `scn_camp_scene`, `module_scenes.py:70`; Native hile seçeneği "Walk around" `mt_ai_training` + `script_setup_random_scene`,
  `module_game_menus.py:3006-3010`) geçip yoldaşları (partideki kahramanlar) sahnede doğurmak. Önce kit kelimeleriyle tasarım,
  sonra `camp.uw` 2. sürüm.
- [ ] **Kamp dinlenmesine dönünce parti biraz yürüyor [belirsiz]:** menüden yeniden dinlenince parti haritada tıklanan hedefe
  birkaç adım gidiyor. Aday: tıklama hedefi partinin hareket emri olarak kalıyor; kitte oyuncu partisinin hedefini sıfırlayan işlem aranacak.

*Dil/derleyici işleri (makro; genel kural, sınav adı derleyicide geçmez, P0 turnusolu):*
- [ ] **Esc duraklatma menüsünü açıyor = motor davranışı [belirsiz → kanıtlı motor sınırı adayı] (3. tur, 3 ekran):**
  `ti_escape_pressed` (UW `on mission.escape_pressed`) tek oyunculu görevde motorun duraklatma menüsünü engellemiyor; derleyici
  doğru üretiyor (2. tur kanıtı). Dil yapısı değil, motor yolu sorunu: MADEN'de tek oyunculu modlarda "Esc yalnız ekranı
  kapatsın" örneği aranır (ör. sunum bayrağı, `key_clicked key_escape` + sunum içi kapatma); bulunamazsa VISION'a motor sınırı
  olarak yazılır ve `escape_pressed` belgesine not düşülür.
- [ ] **K-OLAY-PARAM (kolaylık):** sahne nesnesi olayları tek parametre alıyor (`on scene_prop.x.hit(p: prop, damage: number)`
  → "expected ')'"); hasar bugün `trigger.param_2` ham kit kelimesiyle okunuyor. Kitin tetik açıklamalarındaki ikinci/üçüncü
  değerler (`header_triggers.py`) olay parametresi olarak adlandırılmalı mı: S/DIL_V1 gündemi.
- [ ] **K-KONUM-ÇAĞRI (kolaylık, S/DIL_V1 gündemi):** tek konum parametreli kit işlemleri (`position_set_z_to_ground_level`) setter
  sınıflanıyor (`kit.rs:375-378`): `pos.z_to_ground_level(p)` "unknown property"; çalışan biçim `pos.z_to_ground_level = p` okunması
  zor. Karar meclisle (yanlış üretim yok; yazım kolaylığı).

**Oyun sınavı** (E2/8 §3): **A-1 Alex** (yaratma yok ya da kanıtlı sınır → Praven sokağı, ad/yüz sabit, Alt ile koş, çubuk; kaydet-yükle → C ekranında "Alex"; `L` ile `uw log` 0 hata) · **A-2 At yarışı** (numpad 4: 3 bayrak yerde, sırayla, süre; numpad 5 en iyi beş; yükle → aynı) ·
**A-3 Değirmen** (köyde seçenek → altın düşer → ertesi gün +20; yükle → o köyde seçenek yok) · **A-4 Görme tek yer** (yalnız seçilen sahnede uyarı, sokakta sessiz) · **A0-1** (yukarıda).
**Kayıt uyumu:** A'da yeni kalıcı yapı yok; A1.1 debug'ın 2 sn global'i `variables.lock`'a yalnız ekler; A4 `party.mill` yeni taban (A0.5). **S1 (Deney 16)** burada ilk kez ölçülür ve gerileme setinin kalıcı 6. adımı olur (derle-değiştir-yükle).
**Riskler:** `rgl_log` biçimi bilinmiyor → A1.4 fixture önce · `--debug` mesajı karede spam → 2 sn kısıtı + yalnız menü girişinde · sahibin deney hızı (R17) → tek sayfa, ≤5 dk, 20 satır · sınav dosyalarını düzeltmek `examples/alex`'e dokunur → sahibin onayı, derleyici kodu ayrı.
**Bitti ölçüsü:** `cargo test --workspace` yeşil; `uw build examples/alex --debug` değirmen satırını basar (golden); A6 sayfasındaki 20 satırın hepsi "geçti / kanıtlı motor sınırı / kökü düzeltilip geçti"; `uw log` sahibin bir gerçek hatasında işe yaradı;
sınav A-1…A-4 + A0-1 oyunda x/5; A6 sonuçları KNOWLEDGE'ta [DENEY]. **Bilerek yapılmayan:** yeni dil yapısı (`when`, `wait`, `override`) · `uw_sim` (B0) · krallık sınavı (E) · `uw why` (E2/5'te ayrı öneri, A dışı).
**İş tahmini:** 4-5 oturum kod (A1: 1,5; A2-A5: 1,5; A6.0: 0,5; A7: 1) + sahibi ile 2 oyun seansı (A1.4 ve A6 turu, her biri ~1 saat).

## B0 — Derleyici iskeleti: bölme, tek tür denetimi, UIR, `uw_sim`, EBNF
<!-- ilerleme: ağırlık=4 kapsam=çekirdek -->

> Kapanan maddeler (3) arşivde (`docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`, ilerleme betiği sayar): B0.1, B0.2, B0.3.

**Amaç:** `lower/mod.rs` (3963 satır) tek parçalı; tür bilgisi `expr_kind`/`getter_kind`/`call_kind`/`Scaled`/`to_engine` içinde dağınık ve bilinmeyen tür sessizce sayıya düşer;
yazmaç havuzu sessizce üst üste biner; oyunsuz doğrulama yok. B0: davranış değişmeden bölünmüş, tek `type_of` ile denetlenen, yazmacı tahsisten gelen, `uw_sim` ile sınanan bir hat.
**Neden şimdi / sıra gerekçesi:** B (ölçek, metin, demet, `class`) ve C (`when` denetimi: yan etkisiz; `class` türü) bu hattın üstüne yazılır; üstüne yazılacak kod bölünmemiş `mod.rs`'e eklenirse
bölme sonra imkânsızlaşır (başkan sırası: A0 → A → **B0** → …). `uw_sim` yoksa sınavların "S" kolu (E2/8 §2) hiç koşmaz.
**Giriş koşulu:** A0 bitti (özellikle A0.6 `kit-meta/registers.toml`, A0.3 `uwstore`, A0.11 `kit-meta/core/words.toml`); A'nın ilk adımı `uw build --debug`/`uw log` (hata ayıklama günlüğü) hazır.
**Tasarım kararları:** `E2/2-derleyici.md` §2.1 boru hattı · M4 K1 (`Ty::Num(Scale)`, `Scale = Raw | Milli`) · M4 §7.5 (`ty.rs`+`check.rs`) · U8 (yazmaç: statik pencere, taşarsa hata, özyinelemeli fn'de metin/konum yereli hata E5)
· U14 (çekirdek altın test + `uw_sim` + kit derlemesi + belirlenimcilik) · U12/U15 (kapalı liste, sessizlik yasağı: "bilinmeyen tür = hata ya da raporda 'assumed number'"). **Kademe kararı:** UIR önce yalnız
metin/konum değer üretimini kapsar (sayı yerelleri bugünkü `:_tN` kalır); deyim akışı B3.1'de UIR'e geçer. Büyük patlama yok: her adım altın ağdan geçer.

**Adımlar**
- [ ] **B0.4 `ty.rs` + `check.rs`.** *(Denetim 2026-12-18: kısmi — `ty.rs` 1270 + `check.rs` 1875 satır var, B1.2 ölçek çıkarımı içinde; ama indirme (`lower`) henüz bu türleri kullanmıyor, `check` yalnız tanı veriyor; `Scaled` duruyor.)* `crates/uw_core/src/ty.rs`: `Ty { Num(Scale), Bool, Text, Obj(Kind), Class(Id), Pos, List(Box<Ty>, cap), Tuple(Vec<Ty>), Unit }`; `ast.rs`'e `ExprId`, `check.rs` yan tablo `Types: ExprId → Ty`.
      `expr_kind`/`getter_kind`/`call_kind` (M:2716-2860) tek `type_of`; `Scaled` (M:281) kalkar; `to_engine` (M:2992) tür tablosundan dönüşümü koyar (Milli→Raw sıfıra doğru kesme). **Bilinmeyen tür sayıya düşmez:**
      `kit-meta/easy/types.toml` (B1.1) gelene dek bugünkü sezgi korunur ama her kullanımı derleme raporuna "assumed number" satırı yazar (U15). Test: golden `x1000_*` seti (E1/02 c: `assign_field` ≡ `assign_var` aynı ölçek), `error_*` vakaları.
- [ ] **B0.5 Hata modeli.** `uw_core::Error` (`lib.rs:205`) → `uw_diag` tipi (dosya:satır:sütun + aralık + yardım); tür hataları yalnız `check.rs`'ten. Test: golden `error_*` çıktıları M4 §3 metinlerinin biçimini taşır (`E1…E8`, `W1`, `W2`'nin iskeleti; metinler B1-B3'te dolar).
- [ ] **B0.6 `uir.rs` + `regalloc.rs`.** *(Denetim 2026-12-18: kısmi — UIR kaydedici + canlılık tabanlı metin/konum yazmaç planı ve iki geçişli basım çalışıyor (CHANGELOG "Register minting"); kalan: sayı yazmaçları (`reg52..59`) ve sabitlerin tamamen silinmesi.)* UIR: sanal metin/konum yazmacı (`VReg`), yapılı `Block/If/Loop`; `regalloc.rs`: çağrı grafiği (bugünkü M:254 yürüyüşü) üzerinden fn başına statik pencere; havuz sınırları `kit-meta/registers.toml`'dan (A0.6),
      `s60..s67` / `pos56..63` / `reg52..59` sabitleri (M:455, 3005, 3075, 3849) silinir; havuz taşarsa **hata** (bugün sessiz tur atma); özyinelemeli fn'de metin/konum yereli = E5 hatası; `{expr}` 8 sınırı ara `s` yazmacıyla kalkar.
      Test: golden `regalloc_window`, `error_recursive_text`, `error_pool_full`; kit derlemesi alex (bayt-aynı ya da yalnız yazmaç numarası farkı, fark rapora).
- [x] **B0.7 `uw_sim` ilk sürüm.** (2026-12-07: `crates/uw_sim`, 75+ işlem, `crates/uw_sim/tests/ops.rs`, `crates/uw_core/tests/sim_core.rs` + LCG özellik testi.) Yeni crate `crates/uw_sim` (bağımlılık yok): `ops.json` adlarıyla ~40 işlem — `assign`, `store_add/sub/mul/div/mod`, `val_*`, `try_begin/else_try/end_try`, `try_for_range`, `try_for_agents` (sahte ajan listesi),
      `call_script` + `store_script_param` + `reg0..`, `troop/party/agent_set_slot` + `_get_slot`, `str_store_string(_reg)`, `str_store_troop_name`, `store_*` toplama, `position_set/get_x/y/z`, `set_fixed_point_multiplier`, eşitlik/küçüklük koşulları;
      bilinmeyen işlem = "unsupported op X" (sessiz geçmez). Anlamlar kit belgesinden elle yazılır; `uw_sim`'in kendisi `crates/uw_sim/tests/ops.rs`'te işlem başına birim testle sınanır.
      `crates/uw_core/tests/sim_*.rs`: `.uw` → `Lowered` → `uw_sim` → beklenen durum (ör. `hp * 0.5` = x1000 kaybı yok; iki metin aynı yazmaçta ezilmez). Özellik testi: rastgele aritmetik ifade (sabit tohumlu `lcg`, `proptest` eklenmez) → Rust hesabı ≡ `uw_sim`.
- [x] **B0.8 EBNF dondurma.** M4 §2 parçası + `E2/1` §2.2-2.5, 2.10, CATISMA U1-U7 birleştirilip `docs/dil/CORE-v0.md` sonuna "Ek A — Dilbilgisi (EBNF) v1.0" (yeni dosya yok); terminaller `kit-meta/core/words.toml` (A0.11) ile birebir. Test: `crates/uw_core/tests/ebnf_words.rs` **Bitti (2026-12-07):** `CORE-v0.md` Appendix A bugünkü ayrıştırıcının dilbilgisi; Test: `crates/uw_core/tests/ebnf_words.rs` (kelimeler iki yönlü, her kural yazılı ve kullanılıyor).
      (EBNF'teki her sabit kelime `words.toml`'da, `parse.rs`'in her `at_word` kelimesi EBNF'te; fark = kırmızı). Sonraki her durak EBNF'e ekleme yalnız bu testle.
- [ ] **B0.9 Gerileme turu.** Her `lower` dosyası baştan okunur (ölü yol, sınava özel dal, kitten gelmeyen kelime); `cargo build --workspace && cargo test --workspace`.

**Oyun sınavı:** yok (altyapı). Gerileme: B0.2 bayt-aynıysa oyun gerekmez; yazmaç numarası değiştiyse A-1 Alex (E2/8 §3) bir kez oynanır: yeni oyun → Praven → Alt ile koş → çubuk dolar/boşalır → kaydet-yükle → çubuk aynı.
**Kayıt uyumu:** `.lock` dosyaları bayt-aynı kalmalı (B0.1 `expected.lock`, B0.2); yazmaç havuzu `.lock` dışı ama kayıt-güvenli (yazmaç kayda gitmez).
**Riskler:** (1) UIR kapsamı şişer → kademe kararı, her adım altın ağ; kapanış: B0.1-B0.2 yeşil kalarak ilerler. (2) `uw_sim` anlamı yanlış yazılır (sahte güven) → ilk 40 işlemin anlamı kit kaynağından satır atıflı; **Deney S0:** 5 işlemlik bir diziyi `uw_sim` ile oyunda (`display_message`) karşılaştır. (3) `Ty` sonradan genişler (Handle: D'de) → enum `#[non_exhaustive]`.
**Bitti ölçüsü:** `cargo test -p uw_core --test golden` ≥ 40 vaka yeşil; `wc -l crates/uw_core/src/lower/mod.rs` ≤ 1200; `grep -rn "Scaled::" crates/uw_core/src` = 0; `cargo test -p uw_sim` yeşil; `uw build` iki kez bayt-aynı.
**Bilerek yapılmayan:** `flow.rs`/`wait` (D), `native_edit.rs` (E), tüm deyimlerin UIR'ye taşınması (B3.1'de başlar), `uw_syntax` emekliliği (E son adım). **İş tahmini:** 4 oturum (B0.1-2: 1; B0.3: 1; B0.4-5: 1; B0.6-8: 1).

---

## B — Değerler tamam: ölçekli sayı, bool, metin, liste, konum, demet, fonksiyon, döngü denetimi
<!-- ilerleme: ağırlık=7 kapsam=çekirdek -->

> Kapanan maddeler (14) arşivde (`docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`, ilerleme betiği sayar): B1.3, B2.1, B2.3, B2.4, B2.5, B2.6, B2.7, B3.1, B3.2, B3.3, B3.4, B3.5, B3.7, B3.8.

**Amaç:** Bir değerin dilde gidebildiği her yer her tür için çalışır; modcu `×1000`, `reg0`, `s60`, `pos56`, `try_begin` bayrağı yazmaz; birden çok sonuç tek satır; döngüden/gövdeden çıkış doğrudan.
**Neden şimdi / sıra gerekçesi:** Sınavların çoğu metinde, listede, erken `return`'de takıldı (E2/8 B-1…B-4); C'nin `class`'ı `list`/`pos`/metin sütunlarına, `when`'in yan etki denetimi `-> bool` fn'e dayanır. Native'in %35'i atama/aritmetik: F (`uw view`) bunun üstüne kurulur.
**Giriş koşulu:** B0 bitti; A0.3 (`uwstore_<n>`), A0.5 (kilit göçü), A0.6 (registers.toml) bitti. Deney 13 (depo boyu) ve B2.8 deneyleri B2'nin kapanışından önce sonuçlanmalı (A'nın deney turuna konur).
**Tasarım kararları:** M4 K1 (tek `number`, `Raw/Milli`), K2 (`bool`), K3 (metin üç katman), K4 (`pos`), K5 (demet), K11 (`none`), K14-K16 (liste parametresi başvuru, `.length`, toplama ifadeleri), K13 (`migrate`, kapılı), §4 biçim 2 · U3 (`while c max N`
yalnız döngü), U4 (`break`/`continue`/erken `return`), U9 (bellek), U12 (kapalı liste) · `E2/1` §2.2 (zincir karşılaştırma hata, `%`/bit), §2.3 (`inline fn`, `-> bool` koşul fn, fn değeri).

**B1 — Sayı, bool ve kit türü verisi**
- [x] **B1.1 Tür verisi.** `crates/uw_easy` `uw easy` yeni çıktılar: `kit-meta/easy/scales.toml` (`*_fixed_point` adlı **46 işlemde 70 parametre** → Milli; `duration-in-1/1000-seconds` → zaman birimi; gerisi Raw) ve `kit-meta/easy/types.toml` (getter sonuç türü: doc + ad kuralı + `manual.toml`;
      `koşul işlemi → -> bool`, 104 işlem). Rust'ta liste yok. Test: `crates/uw_easy/tests/scales.rs` (46 işlem Milli; `_id`/`_no` sezgisi `grep` = 0), bayt-aynı yeniden üretim. **Bitti (2026-12-11 devrim dalgası):** scales 2029 satır (milli 96, 55 işlem), types 1060 satır (122 unknown, B1.2'ye kaldı); anlam kaynağı baskın, 5 tur/birim çakışması başlıkta listeli.
- [ ] **B1.2 Ölçek çıkarımı.** `check.rs` (B0.4): Raw = tamsayı literal/Raw getter/sayaç/`.length`/bit işlemi; Milli = kesirli literal, `/`, `*_fixed_point`, karışım; sınır dönüşümü derleyicinin (Milli→Raw kesme; kesirli sabit Raw parametreye = W2 uyarısı; `--debug` kayıp günlüğü);
      `int` kelimesi E3 hatası; kit blok başına `set_fixed_point_multiplier 1000` (Native betiği çarpanı 100'de bırakabilir, E1/02). Test: golden `scale_*` (raw+milli, `agent.speed`, `%` Raw), `uw_sim` `hp * 0.5` senaryosu, E3/W2 metinleri.
- [x] **B1.3k Kalan (B1.3):** `none` üstünden `var agent.x` alan okuması 0 / yazması etkisiz koruması (`--debug` günlüğüyle); sınıf alanında günlük var. **Bitti (2026-12-07):** nesne alanı, `pos` alanı ve liste alanı `none`da 0 okur, yazmaz; `for a in agent` değişkeni korumasız (bedelsiz); `--debug` satırı. Test: `kinds.rs`, `values_kit.rs`.
      Test: golden `bool_*`, `error_none_number`.
- [ ] **B1.4 Kayıt kilidi biçim 2.** `uw_core/src/slots.rs`: M4 §4 `[schema] [base] [scale] [store] [new_troops]`; biçim 1 oku + tek yönlü yükselt (A0.5 yalnız numaraları göçürdü, burada biçim yazıcı/okuyucu); `[scale]` değişimi = "KAYIT KIRAR" E7. Test: `crates/uw_core/tests/slots_lock.rs` genişler + yeni `lock_v1_to_v2.rs`
      (alex kilidi → beklenen v2, numaralar korunur, göç gövdesi altın), `lock_scale_change_error`.
- [ ] **B1.5 Deney O1 (taşma genişliği)** `store_mul` 3·10⁹ × 1000: *64-bit ise* K1 aynen; *32-bit ise* kalıcı alanlar ve sayaçlar Raw'da zorunlu, Milli değer sınırı ±2.147.483 derleme uyarısı (`check.rs` tek satır).

**B2 — Metin, liste, konum, demet (kalıcı depolar)**
- [ ] **B2.1k Kalan (B2.1):** Kalan: `uw_sim` testi, `inline fn` metin parametresi, gerçek yazmaç pencereleri (çağrıdan sonra da yaşayan metin).
- [x] **B2.2 Kalıcı tekil metin.** `var title: text`: bugünkü `declare_text` (M:596) `[new_troops] uwtext_<mod>_<ad>` aynen (yeni mekanizma yok); `var troop.nick: text` statik tabloda `max` gerekmez. Test: `crates/uw_core/tests/text.rs` genişler, `lock_text_single`. **Bitti (2026-12-07):** tekil metin ve kilidi (golden `lock_text_single`); `max`sız `troop` alanı B2.3k'de.
- [ ] **B2.3k Kalan (B2.3):** statik tabloda (`troop`) `max`'sız alan (tablo boyu atlas'tan, eklenen askerle segment); `for s in log`, `log.length`, metin listesini `fn`'e geçirme; nesne başına metin listesi; kit derlemesi + oyunda kaydet-yükle (B2.8).
- [ ] **B2.4k Kalan (B2.4):** fn-yerel liste ve `text/pos` eleman kaldı.
      `lower/mod.rs:815 list_holder` çağrıları sıfırlanır. Test: `crates/uw_core/tests/lists.rs`, `uw_sim` liste değişikliği çağırana görünür.
- [x] **B2.5k Kalan (B2.5):** Kalan: kit derlemesi testi. **Bitti (2026-12-07):** Test: `crates/uw_cli/tests/values_kit.rs` (gerçek kit, `--debug`lı ve `--debug`sız).
- [ ] **B2.8 Deneyler (oyunda).** **B1.8/Deney 6:** 500 gizli asker adı yaz, kaydet-yükle: *kalıyorsa* B2.2-2.3 kesin; *kalmıyorsa* kalıcı metin `[DENEY]` etiketiyle yalnız görev-içi, B-1/B-2 sınavı "ad kayıtta kalır" maddesi düşer. **Deney 13** (`troop_set_slot uwstore_0 5000 7` → kaydet-yükle): geçerse `slots = 4096`, değilse 1024 + çok depo.

**B3 — Fonksiyon, akış, işleç, toplama**
- [x] **B3.3k Kalan (B3.3):** tür uyuşmazlığı ve "did you mean" iletileri için birim testleri. **Bitti:** mismatch testleri `uw_core::check`'te (2026-12-10/11), did-you-mean sınır testleri `uw_diag`'ta (2026-12-11).
      Test: `crates/uw_core/tests/logic.rs` genişler, golden `fn_*`, `error_args_15`.
- [ ] **B3.6 Fonksiyon değeri `fn(T) -> U`.** **Deney B-fnv:** `call_script` işlenenine yazmaçtaki betik numarası motorda çalışır mı. *Çalışırsa* dolaylı `call_script` (N13); *çalışmazsa* değer parametresi `inline`/derleme zamanı açılır (yalnız `const` fn değerleri; çalışma zamanı seçimi
      `try_begin` zinciri ile üretilir). Test: golden `fn_value_*`.
- [x] **B3.9 `migrate` kapılı + U12 kapalı liste.** `$uw_save_schema` global'i (B3.9'da `variables.lock`'a girer; M-K3 kullanır), `migrate to N { }` ayrıştırılır ama "waits for the old-save experiment (S1)" hatası verir (S1 sonrası açılır: A'nın deney turu). `kit-meta/core/words.toml`'a M4 kelimeleri (`number bool text pos list of class self max migrate to true false none count any all sum min`); **Bitti (2026-12-07):** `migrate` okunur ve bekleme hatası verir; eski kelimeler `words.toml` `[[old_word]]` verisinden öneri alır (ayrıştırıcıda dal yok). `$uw_save_schema` M-K3'e bırakıldı: yazılmamış global eski kayıtta 0 okunur, `0 < N` zaten doğru çıkar.
      `int/record/group/extend(tür)/pub/yesno` eski yazım hatası + öneri (`extend menu` E'nindir, dokunulmaz). Test: `ebnf_words.rs`, golden `error_old_words`.

**B4 — Sınavlar (oyunda; M4 yazımıyla, `_` önekli, `bool`)**
| Sınav | Dosya | Tuş / nerede | Görülecek | Kaydet-yükle |
|---|---|---|---|---|
| **B-1 Kişi kartı** | `examples/b1_kart/{lib/card.uw,main.uw}` | `numpad_6`, bir lordun yanında | ad, unvan, krallık, ilişki tek ekranda (metin `fn` ile) | yükle → unvan aynı (B2.2) |
| **B-2 Günlük** | `examples/b2_gunluk/` | gün geçince; `numpad_7` ekranı | `list[10] of text` en eski düşer, 11. günde 1. satır yok | yükle → 10 satır aynı |
| **B-3 Ad üretici** | `examples/b3_ad/` | `numpad_8`, bir asker alınca | hece listesinden ad, askerin adı olur (metin `return`) | (S) yalnız ad üretimi |
| **B-4 Yarış v2** | `examples/b4_yaris/` | `numpad_4`, A-2 ile aynı | `list[8] of pos`, erken `return`, `break`; kod A-2'den kısa | yükle → en iyi beş aynı |
Her sınav: G (altın) + K (kit derlemesi) + S (`uw_sim` senaryosu; E2/8 §2 kuralı: sahibi oyunu açmadan üçü yeşil). Excel metin hücresi sınavı (eski B4 maddesi) `examples/alex/features/calc.uw`'in metin sürümü olarak B-1 ile birlikte oynanır.
**Kayıt uyumu:** her yeni sütun `slots.lock` biçim 2 `[store]`'a "yalnız büyür" (U13); S1 (derle-değiştir-yükle): B sonunda bir sınavın kaydı alan eklenerek yeniden derlenip yüklenir; `[scale]` kilidi, `[new_troops]` metin koşuları sayılır. `variables.lock`/`quick_strings.lock` yalnız büyür.
**Riskler:** (1) 32-bit taşma → O1. (2) Gizli asker adı kayıtta kalmıyor → B2.8 sonucu; B-1 maddesi düşer. (3) `uwstore` boyu → Deney 13. (4) `call_script` yazmaç numarası → B-fnv. (5) `pos` dönüş kaybı → O2. (6) Eski `while` 8 yer → B3.2/C2.4 sıralaması.
**Bitti ölçüsü:** `cargo test --workspace` yeşil; `cargo test -p uw_core --test golden` vaka sayısı komuttan; `uw coverage` ulaşılabilir işlem ≥ A sonundaki sayı; B-1…B-4 oyunda x/4 (hedef 4/4); `grep -rn "Scaled\|_id\"\|ends_with(\"_no\")" crates/uw_core/src/lower` = 0.
**Bilerek yapılmayan:** `class` (C), `wait`/akış (D), `assert`, adlı kümeler `const a .. b` (E12) — **`if`-ifadesi, `in` üyelik, `enumerate`, alt kayıt literal'i `{ a = b }` B3'te yapılır (DIL_V1 §3, §4.5; denetim E6)**, kalıtım, demet listesi, `str` slotu (motor yok). **İş tahmini:** 7 oturum (B1: 1,5; B2: 2,5; B3: 2; B4+deneyler: 1).

---

## C — Modüller ve sistemler: kütüphane gibi dosya, koşullu çalışan sistem, kendi türün, kayıt literal'i
<!-- ilerleme: ağırlık=6 kapsam=çekirdek -->

> Kapanan maddeler (13) arşivde (`docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`, ilerleme betiği sayar): C1.1, C1.2, C1.2k, C1.3, C1.4, C1.5, C2.1, C2.2, C2.4, C2.5, C3.1, C3.2, C3.3.

**Amaç:** Modcu kodu kütüphane gibi düzenler; dosya = modül, `import` zinciri = etkinlik; bir sistem yalnız modcunun söylediği yerde ve kim için çalışır; kendi türünü (`class`) tanımlar; kayıt (`new troop.x { … }`) ve görev şablonu UW ifadesiyle yazılır.
**Neden şimdi / sıra gerekçesi:** Sahibinin iki notu (import zinciri, koşullu sistemler) ve gizlilik dersi (A5). Akış (D: `wait` çerçevesi `uwstore`'da, `when` içinde `every`) ve Native ezme (E: `new … before …`, `game_*`) "hangi kod ne zaman etkin" ve "kayıt nasıl yazılır" sorusuna buradan cevap alır;
E, D'den önce, ikisi C'den sonra (başkan sırası).
**Giriş koşulu:** B bitti (özellikle B0.4 `check.rs`, B2.4 liste/`uwstore`, B2.6 `pos` sütunu, B3.3-B3.4 `fn`/`-> bool`, B3.8 toplama); A0.1 `slot_bases.toml`; B1.4 kilit biçim 2.
**Tasarım kararları:** U1 (tek `when`; dinleyici ve blok; yan etkisiz; `MissionTarget::Named`), U2 (etkinlik = import), U3 (`when c { every frame {} }`), U5 (madde düzeyi `for/if` derleme zamanı, `const`, `const fn`, `inline for`), U6 (kayıt literal'i, şema `default`), U7 (görev şablonu kaydı), U9 (`class` = `uwstore` sütunları; `var troop.x` = `[base]`),
M4 K6 (`class … max N`, `fn(self)`, kalıtım yok), K7 (alan `var troop.x`, yöntem = ilk-parametre kuralı; `extend`/`class … of` yok), K9 (`player` yönleri `aspects.toml`), K10 (üst düzey `let` = canlı ad), K12 (`_` görünürlük; `pub` yok), K4 K8 `const` aralık (E'de), U12, U15.

**C1 — Modül, ad alanı, görünürlük, `std/`**
- [x] **C1.1k Kalan (C1.1):** *(2026-12-18, sahibinin kararı: UW klasör dayatmaz; importsuz proje hata olmayacak, uyarı kalır.)* Importsuz `features/` projesi hata değil uyarıdır; `main.uw` hiç import etmiyorsa bütün proje dosyaları derlenir (`lib/` yalnız import edilince) ve `uw fix imports` ile import satırı yazılabileceğini söyleyen uyarı kalır. Zincirde olmayan dosya için "not built" raporu da kalır.

**C2 — `when` (koşullu sistem)**
- [x] **C2.3 `MissionTarget::Named`.** `when mission.template == mission_template.x` derleme zamanında çözülürse tetik yalnız o şablona (`lib.rs:63-67`; bugün üreticisi yok) — anlam değişmez, maliyet düşer; çözülmezse koşul bloğunda. Test: golden `when_template_named`, kit derlemesi (tetik yalnız hedef şablonda). **Bitti (2026-12-11):** conjunct ayırma + atlas çözümlemesi + yanlış biçim hataları; golden `when_template_named`/`when_template_conflict`. Kalan: `every`/frame dağıtımı hâlâ reddediyor (C3 mesajı).
- [x] **C2.4k Kalan (C2.4):** eski madde düzeyi `while` hâlâ uyarı: sahibinin `examples/alex` ve `examples/company` dosyaları kullanıyor; sahibi çevirince hataya çevir.
      Test: golden `error_while_item`, `time.rs` `every frame`. **Bitti (2026-12-11):** 23 site göçtü, uyarı hataya çevrildi, AST varyantları silindi; golden `error_while_item` parse hatası biçiminde.

**C3 — `class`** · **C4 — Var olan tür: alan, yöntem, `player`**
- [x] **C3.2k** (2026-12-07) `--debug`: dolu kurucu ve serbest örnek okuma/yazma oyunda satır basar. Test: `debug.rs`.
      Test: `uw_sim` iki kamp, dolu `max` → `none`, `free` sonrası yeniden kullanım; `lock_class_columns`.
- [x] **C3.3k Kalan (C3.3):** kit derlemesi testi; liste alanında yazılı indeksin derlemede sınır denetimi (bugün oyunda korumalı). **Bitti (2026-12-07):** yazılı indeks derlemede denetlenir. Test: `classes.rs`, `values_kit.rs`.
- [ ] **C4.1 `var troop.x` ve ilk-parametre yöntemi.** Alan: `var troop.loyalty = 50` slotu `[base].troop` sonrası (A0.1 `slot_bases.toml`), `highest_slot` (M:1225) veriden; yöntem: ilk parametresi `troop` olan `fn` = `talker.is_lord()` (`check.rs` UFCS çözümü); kit işlemi ile aynı ad = hata (K7). Test: golden `ufcs_*`, `error_method_clash`, `native_ranges.rs` (A0.4).
- [ ] **C4.2 `player` yönleri veriden.** `kit-meta/core/aspects.toml` (`agent = "mission.player_agent"`, `troop = { hardwired = "troops", pos = 0 }`, `party = { hardwired = "parties", pos = 0 }`); `player_aspect` (M:972) üç sabit satırı veriden okur; iki yönde olan özellik E6 hatası ("which one?");
      `player.agent` açık yön yazılır. Test: golden `player_aspects`, boş taban (hardwired pos 0) ≡ Native taban çıktısı (A0.9 `no_native_names.rs` ile birlikte).
- [ ] **C4.3 Üst düzey `let` = canlı ad (K10).** `let talker = global.g_talk_troop` her okunuşta hesaplanır, yan etkisiz (C2.2 denetçisi), atanamaz; katlanabilirse katlanır. Test: golden `let_live`, `error_let_assign`.

**C5 — Madde düzeyi derleme zamanı, kayıt literal'i, görev şablonu**
- [ ] **C5.1 `const`, `const fn`, `comptime.rs`.** Yeni `crates/uw_core/src/comptime.rs`: `check.rs` sonrası küçük HIR yorumlayıcısı; yalnız sabit ifade, `const fn`, madde düzeyi `for`/`if`; motor işlemi çağıran kod comptime'da hata; `build.debug` ve `uw build --define x`; `inline for`/`inline if` gövde içi (U5). Makro yok. Test: `crates/uw_core/tests/comptime.rs`, golden `comptime_*`, `error_comptime_engine_op`.
- [ ] **C5.2 Şema `default` sütunu.** `uw_atlas` kitin boş/varsayılan değerinden `kit-meta/records/*.toml`'a `default` üretir (27 tablo); elle düzenlenmez. Test: `crates/uw_atlas/tests` `schema_default` (her alanda `default` ya da "zorunlu" damgası), bayt-aynı yeniden üretim.
- [ ] **C5.3 Kayıt literal'i (U6).** `ast.rs` `NewRecord.body: String` → `Vec<(Ident, Expr)>`; `parse.rs` UW ifadesi gövde; `lower/records.rs` alanları şemadan tipler (`raw` alanlar tiplenir), `like` isteğe bağlı başlıkta, kimlik şablonu `troop.guard_{i}` yalnız madde düzeyinde; `crates/uw_cli/src/core_build.rs:282-295` `uw_syntax::parse` + `check_with_schemas` köprüsü silinir.
      Test: 27 tablonun her biri için golden `record_<tablo>`; kit derlemesi; `uw_syntax`'ın `new` kullanımı kalmadı (`grep`).
- [ ] **C5.4 Görev şablonu (U7).** `new mission_template.x { flags…; entries = [ {…} ]; on agent_hit(…) {…} }`: iç içe `{}` = alt kayıt (şemaya `spawn_records` alt şeması), gövdedeki `on/every` yalnız o şablonun tetik listesine (bugünkü scene prop tetiği kalıbı, `lower/mod.rs` M:1989 civarı). Test: golden `mission_template_new`, `uw_sim` tetik listesi, kit derlemesi.

**C6 — `ui.bar`/`ui.text` → `std/ui.uw`**
- [ ] **C6.1 Deney C-ui (oyunda):** iki salt-okunur sunumu aynı anda ekranda tut (`presentation_start` iki kez). *Birlikte duruyorlarsa* her çubuk kendi sunumu (`std.ui.bar(...)` madde düzeyi `const fn` = `new presentation.uw_bar_<ad>` + `when mission.is_active { every frame {…} }` yeniden başlatma); *çakışıyorsa* tek `std.ui.hud { bars = [...] }` bildirimi, modcu çubukları tek yerde listeler.
- [x] **C6.2 `std/ui.uw`** *(Denetim 2026-12-18: `crates/uw_core/std/ui.uw` var, `lower/ui.rs` 71 satıra indi, test `crates/uw_core/tests/hud.rs`; oyunda yeniden deneme C6.3 sınavıyla.)* yazılır: `lower/ui.rs` (352 satır) mantığı (overlay yerleşimi, `mesh_white_plane` 1/50, `MARGIN`) UW sabit/`fn`'ine; "sunum yoksa yeniden başlat" (`script_uw_mission_frame` dağıtıcısı) UW `when … every frame` olur. Test: `crates/uw_core/tests/hud.rs` std üstünden aynı çıktıyı verir; kit derlemesi.
- [x] **C6.3 Parser'dan kalkış.** *(Denetim 2026-12-18: `Item::Ui` kalktı; `parse.rs` eski `ui.<parça>` yazımını `screen` + `std/ui.uw` önerisiyle reddediyor; alex HUD `screen` + keep-alive'da (PROGRESS 2026-12-10). A-1 çubuk sınavının oyun tekrarı açık.)* `Item::Ui`, `parse.rs:640`, `lower/mod.rs:1472`, `lower/ui.rs` silinir; `ui.*` eski yazım hata + öneri (`import std.ui`); alex `stamina`/`stealth` çubukları kopyada yeni yazıma. Test: golden `error_ui_old`, A-1 çubuk sınavı oyunda yeniden.

**C7 — Sınavlar (oyunda)**
| Sınav | Dosya | Tuş / nerede | Görülecek | Kaydet-yükle |
|---|---|---|---|---|
| **C-1 Görme iki yerde** | `examples/c1_gorme/{lib/sight.uw,features/castle.uw,features/camp.uw,main.uw}` | kale: menüden "gizlice gir"; kamp: `numpad_9` saklambaç | aynı `lib/sight.uw`: muhafız seni görünce uyarı; kampta yoldaş ebe; sokakta sessiz | yükle → mod hâlâ seçili sahnede (K S L) |
| **C-2 Alex import** | `examples/c2_alex/` | A-1 ile aynı | `main.uw` yalnız `import` satırları + `game.start`; stamina+sprint import zinciriyle | (K) yükle → "Alex" adı, çubuk aynı |
| **C-3 `class Camp`** | `examples/c3_camp/` | `numpad_6` bulunduğun yere kamp kur | iki kamp, her biri yer + gece sayısı; üçüncü deneme `max` doluysa mesaj; `free` sonrası yeniden | yükle → iki kamp, geceler aynı |
Her sınavın G/K/S üçü sahibi oyunu açmadan yeşil; `lib/` dosyaları dinlemez, tuşlar yalnız kullanım dosyasında `const` (E2/8 §2).
- [ ] **C8 Derlem kanıtı.** MADEN M3 dilimi: 17 moddan birinin (Diplomacy) bir menü + slot kümesi `class`/modül olarak `examples/c8_dip/`'te yazılır; kit derlemesi + `uw_sim`; yazılamayan her şey boşluk listesine (CHECKUP).
**Kayıt uyumu:** `class` sütunları `[store]` (hiç sütun taşınmaz), `var troop.x` `[base]`, metin `uwtext_*` koşuları `[new_troops]`; kayıt literal'i yeni asker/kayıt tablo sonuna (`before` E'de). Taşıma/yeniden adlandırma `uw rename`. **S1:** C-3 kaydı alan eklenerek yeniden derlenip yüklenir.
**Riskler:** (1) `lib/` dinleme yasağı `import` ile kütüphane etkinleştirmeyi zorlaştırır → C-1 yazımıyla kanıtlanır; olmazsa Deney: `lib` bayrağı isteğe bağlı (yazılmazsa uyarı). (2) `uwstore` sütun taşması → B1.4 `reserved`. (3) Yeni oyunda `class` tarama maliyeti (`_alive` taraması her çağrıda) → **Deney C-perf:** 64 örnek × her kare, kare süresi. (4) `ui` std'ye taşınınca sunum çakışması → C6.1. (5) `uw_syntax` köprüsü kalkınca `override`/`extend menu` yolu eskiye bağımlı kalır → bu yol E'nin işi, C5.3 yalnız `new`.
**Bitti ölçüsü:** `cargo test --workspace` yeşil; `grep -rn "uw_syntax::" crates/uw_cli/src/core_build.rs` içinde `new` yolu = 0; `grep -n "Item::Ui\|Item::While" crates/uw_core/src` = 0; C-1…C-3 oyunda x/3; aynı `lib/sight.uw` iki bağlamda derleyiciye kelime eklemeden (`words.toml` farkı yalnız M4/U kelimeleri).
**Bilerek yapılmayan:** paket dağıtımı (başka modun kütüphanesini indirmek: L/N), `pub`, kalıtım, `class … of … where`, `const` aralık kümeleri (E12), `wait`/akış (D), `override`/`before` (E), `migrate` açılışı (S1 sonrası), std'nin geri kalanı (K). **İş tahmini:** 6 oturum (C1: 1; C2: 1; C3-C4: 1,5; C5: 1,5; C6+C7+C8: 1).

## E — Native'i adla ezmek (`override`, `native()`, `when false`, `game_*`, `native.lock`) ve eski ön yüzü emekli etmek
<!-- ilerleme: ağırlık=11 kapsam=çekirdek -->

**Amaç.** Native'in 27 tablosundaki herhangi bir kaydı (menü, seçenek, diyalog satırı, betik, tetik, eşya alanı, asker, parti…)
kararlı adıyla **tek fiille** (`override`) değiştirmek, öncesine/sonrasına kod eklemek (`native()`), kapatmak (`when false`);
49 `game_*` kancasını dönüş değeriyle sahiplenmek; Native kaydı değişirse derlemeyi durdurmak; krallık/merkez gibi aralıklı
kayıtlara genel yoldan yeni üye eklemek. Son adım: eski ön yüz (`uw_syntax`, `uw_lower`) emekli.

**Neden şimdi / sıra gerekçesi.** E yalnız B'nin değer modeline (tür, yazmaç tahsisi, `uw_sim`) ve C'nin kayıt literal'ine (U6) /
koşullu sistemine (U1 `when`) dayanır; D'nin çerçevesi (`uwstore`, `on` etkinliği) ise C'den gelir, E'den değil — D'den önce E'nin
nedeni: başlangıç akışı (A1) ve eski ön yüzün yarısı ezme yoluna bağlı, D'nin gerekmediği her şey burada kapanır. Eski ön yüzü
kaldırmak da kayıt literal'i (C) bittiğinde mümkün; ertelenirse iki ön yüz iki kilit sırası üretir (risk R9).

**Giriş koşulu.** A0 bitti (K1, K2, K3 slot çakışması, `hardwired.toml` eksikleri, U11 olay–tablo eşlemesi); B0 + B bitti
(`ty.rs`, `check.rs`, `kit-meta/registers.toml`, `uw_sim` ilk 40 işlem, çekirdek altın test); C bitti (U6 `new <tablo>.<ad>`
kayıt literal'i → `core_build.rs:282-295` köprüsü kalkmış, U7 görev şablonu, U1 `when`, U9 `uwstore` ve `slot_bases.toml`,
U12 kapalı liste testi). Deney **s68+/pos64+** (U8) A0/B'de yapılmış olmalı (E5 adımı sonucuna bakar).

**Tasarım kararları** (M3 K1–K13 aynen; kısa):
- K1 tek fiil `override` + `native()` (sarma biçimi: üst düzey tek `native(...)` deyimi → `prepend_ops`/`append_ops`; kopya
  biçimi: Native gövdesi `script_uw_native_<ad>` olarak sona kopyalanır, `set_trigger_result`/`set_result_string` → havuza `assign`).
  `wrap`/`disable` kelimesi yok (U12). K2 `override X when false`; boş gövde kapatmaz, uyarı (W1).
- K3 kanca yolu `script.game_X`; `override game.X` hata. K4 `on game.X` dönüşsüz dinleyici (E2 hatası dönüşlüde). K5 `return`
  `hooks.toml` kanallarına iner; karışık kanal = demet. K6 hedef başına tek sahip; dönüşsüz sarma zincirlenir (import sırası).
- K7 parmak izi `sha1(repr(entry))` + `native.lock` (yalnız büyür, U13, `--relock <yol>` tek satır). K8 diyalog kimliği
  `dialog.<durum>[n]`. K9 Native bağlamında yazmaç: ölçülmüş havuz + sakla/geri yükle, `s64-67`/`pos63` yasak (U8).
- K10 `menu/screen/extend/talk/reply/disable` kalkar → `new <yol> [-> yol] [like yol] [before yol]` / `override <yol>`; eski yazım
  hata + tam yeni satır önerisi. K11 boş tabanda eksik `game_*` = boş gövde + uyarı (`required = true` yalnız I1 kanıtıyla).
  K12 hardwired yer tutucu = asgari kayıt (şema `default`), `fill = "kit"` yalnız animasyonlarda. K13 derleme raporu.
- Krallık/küme (eski E4, `E3/4-sorgu` B3, `E3/3-sorgu`): adlı küme `const kingdoms = kingdoms_begin .. kingdoms_end` ya da `const` liste (M4 K8; `group` kelimesi YOK); `base: native`'de kit
  aralıkları (`kingdoms_begin..end`, `centers_begin..end`) kitin kendi sabit adlarıyla `const` aralıktır;
  `new faction.x before kingdoms_end`, `x in kingdoms`, `for k in kingdoms`. İniş: ardışık kimlikli grup = aralık (`is_between`/`try_for_range`),
  ardışık değilse gizli liste → U9(a) `uwstore` (Native askerinde değil). Yeni üyenin aralığa girişi deneyle seçilir (E10).

**Adımlar** (kimlik `E1`…; her adımda test):
- [x] **E4.1** (2026-12-06) `override script.x { … }` / `when false` / `(p) -> number` ayrıştırma (`Item::Override`, `fn_signature`), `override` kapalı kelime listesinde. Test: `crates/uw_core/tests/overrides.rs`.
- [x] **E6.1** (2026-12-06) İniş: gövde değiştir, boşalt, `{ a; native(); b }` sarma (öncesi `prepend_ops`, sonrası `append_ops`, her parça `try` bloğunda, ortak ad kapsamı), tek sahip (K6); motora özgü kanca gövde/`when false` ile betik olur. Oyunda kanıtlı (`examples/probes/override_probe`, KNOWLEDGE). Test: `overrides.rs`.
- [x] **E7.1** (2026-12-06) `Lowered.overrides`/`script_prepends` → `Patch` (`ReplaceBody`, yeni `Action::Prepend`), yama sırası önce değiştir sonra sar/ekle; D4b hatası betikler için kalktı. Test: `kit_identity`, `overrides.rs`.
- [x] **E8.1** (2026-12-06) `crates/uw_core/src/native_lock.rs` oku/yaz/yalnız büyü/`unused`/`changed`/`check`/`relock` (derlemeye bağlama + `--relock` bayrağı E8'de kaldı). Test: `native_lock.rs` birim testleri.
- [x] **E10.1** (2026-12-06) `on game.X` dönüşsüz dinleyici: 49 kit kancası (`hooks.toml`) + motorun kitte olmayan 6 kancası (`kit-meta/engine_hooks.toml`, `rgl_log.txt` kanıtı) yeni betik; dinleyici başına `try` bloğu, `reg0` saklama. Oyunda kanıtlı (C tuşu, ok atma). Test: `crates/uw_core/tests/game_hooks.rs`.
- [x] **E10.2** (2026-12-06) `override script.game_X(p) -> number { return v }`: `set_trigger_result` + `reg0`'a aynı tam sayı (Native toplam ücret `reg0` okur), parametre türü kitin yorumundan (`Hook::param_kind`). Oyunda kanıtlı (asker ücreti). Test: `overrides.rs`.
- [x] **E10.3** (2026-12-06) `-> text` (kanal kitin yorumundan: `s0` ya da `result_string`; not kancalarında `set_trigger_result 1`), yalnız `reg0` bekleyen kancada `-> number`; yanlış türde "-> text yaz" hatası. **Davranış:** override'ın türsüz sayı parametresi ×1000 ölçekte okunur. Kalan: `item_extra_text` rengini UW'den seçme. Test: `overrides.rs`.
- [x] **E12.1** (2026-12-06) Krallık aralığı araştırması `docs/bilgi/krallik-araligi.md` (öneri c: bekçinin önüne ekle, zincir sabitleri derleyici hesaplar). Oyun deneyi ve kod E12'de kaldı.
- [ ] **E1** `kit-meta/hardwired.toml` genişler: menü 1 `start_phase_2`, `process_dialogs.py:68`'in 15 durumu, animasyonlar (`fill = "kit"`);
  `kit-meta/records/*.toml` `default` sütunu (U6). Test: `crates/uw_decomp/tests/hardwired_t122.rs` (kit ID dosyasıyla konum eşit) +
  yeni `records_default.rs` ("hardwired tablolarda her alanın default'u var"). *(A0-a ile kesişirse yalnız eksik kalan tamamlanır.)*
- [x] **E2** `py/uw_runtime.py`: `fingerprint(entry)`, `expect(lst, ref, hash, origin)`, `results_to_pool(ops, reg, sreg)`; silme işlevi yok.
  Test: `py/test_uw_runtime.py` — aynı kit iki kez aynı hash, alan değişince farklı, `results_to_pool` tetik sonucunu atamaya çevirir.
- [x] **E3** `crates/uw_core/src/native_edit.rs` (yeni): `NativeEdit { target, form: Field|Replace|Wrap{before,after}|Copy|When(cond), expect, origin }`, **Bitti (2026-12-07):** ayrı dosya yerine `lib.rs` `NativeEdit`/`EditChange`; `expect` `native.lock`ta (E8). Test: golden `native_edit_wrap`, `native_edit_owner`; `overrides.rs`.
  `Target = Name|Option|DialogLine{state,n}|Trigger{owner,n}`; K6 sahiplik denetimi. Test: `uw_core/tests/golden/native_edit_*`
  (iki sahip = E4 metni, iki dönüşsüz sarma = zincir sırası).
- [ ] **E4** `uw_core/src/parse.rs` + `ast.rs`: `override_item`, `native_call`, `new … -> … before …`, `on game.X`; eski `menu/screen/extend/talk/reply/disable`
  E3/E7 hata metinleri. Test: U12 kapalı liste sözleşme testi, eski yazım hata metni altın dosyası.
- [ ] **E5** Deney **s68+/pos64+**: `uw_kitrun` ile `str_store_string s70` + `pos70` okunur mu (kit derlemesi + oyun satırı CHECKUP kuyruğuna).
  Sonuç: varsa K9 havuzu orada, yoksa `registers.toml` havuzu. Test: `uw_core/tests/golden/k9_pool_*`.
- [ ] **E6** `uw_core/src/lower/` (B0 sonrası `lower/native.rs`): sarma/kopya ayrımı, K5 kanal inişi (`hooks.toml`), K9 sakla/geri yükle,
  K2 `when` koşulunun seçenekte `(eq,1,0)`/betikte `try_begin` olarak inişi. Test: golden — sarma = prepend/append, kopya + `results_to_pool`,
  `return` → `set_trigger_result`+`reg0`; `uw_sim`: kopya biçiminde `native()` değer döndürür.
- [x] **E7** `uw_core/src/lib.rs:178` (ölü `overrides`, `disable(native…)` yorumu) silinir → `native_edits`; `uw_cli/src/core_build.rs:246` D4b hatası **Bitti (2026-12-07):** `overrides` yalnız betik gövdesi, gerisi `native_edits`. Test: `kit_identity.rs`, `determinism.rs`, `override_tables.rs` (27 tablo, gerçek kit).
  kalkar, `NativeEdit` → `Patch` (`replace_field/replace_body/prepend_ops/append_ops/change_option/insert_before_state` + `expect`).
  Test: `examples/*` kit derlemesi, dokunulmayan çıktılar `native.baseline.json` ile bayt-aynı; iki derleme bayt aynı (U14).
- [x] **E8.2** (2026-12-06) `uw_cli/src/native_guard.rs`: override/sarılan kit betiklerinin parmak izi `native.lock`'a kilitlenir, kit değişirse derleme hiçbir şey kurmadan durur; `uw build --relock <tablo>.<id>` / `--relock all`. Test: `native_guard.rs` + `uw_cli/tests/native_lock.rs`.
- [x] **E8k** (2026-12-06) `native.lock` betik + bütün-kayıt override'ı (ref_tag'li her tablo; tekrar eden ad `ad#n`) + açılış bloğu değişen menüleri kilitler. Kilitlenmeyen: menü metni, seçenek düzenlemesi, `native()` sarması, diyalog satırları. Test: `native_lock_build.rs`.
- [x] **E8k.2** (2026-12-07) Seçenek, diyalog satırı ve tetik kilidi; kayıp lock + önceki derleme = hata (Test: `native_lock_build.rs`, gerçek kitle). Oyunda denenmedi.
- [x] **E9** (2026-12-07) `uw_cli/src/build.rs` (etki raporu `build.rs:243` genişler) K13 raporu + `uw view` diyalog anahtarları (`dialog.<durum>[n]` yanında). Test: rapor altın; `uw_cli/tests/view_dialog.rs`.
- [ ] **E10** **`game_*` dönüşü (eski H2):** `hooks.toml`'daki 49 başlığın her biri için olay + `override script.game_X -> T`; K11 yer tutucu betikleri
  (`base: empty` kitle derleme); W2 uyarısı; Deney 5 (kanal) satırı CHECKUP'a. Test: her kanca için golden (`game_get_troop_wage` demet/kanal çeşitlerinden
  birer); `uw_sim`: iki `on` dinleyici + bir `override` birlikte; kit derlemesi `base: empty` ile 49 betik var.
- [x] **E11.1** (2026-12-06) `override menu.<ad> ("metin")? {…}`, `override menu.<ad>.<seçenek> ("metin")? (when k)? {…}` (`when false` gizler), `override dialog.<durum>[n] …` (Native satırları 0'dan), `override <tür>.<ad> { alanlar }`; adlar atlastan doğrulanır ("did you mean"). Oyunda: menü probu CHECKUP'ta; diyalog oyunda denenmedi. Test: `crates/uw_core/tests/overrides.rs`.
- [x] **E11k.1** (2026-12-06) `override script.x when c { … }` (koşul tutarsa yeni gövde, tutmazsa Native; `-> T` ile de), `override menu.x when c {…}`; `when`+`native()` birlikte hata, `cf_` betikleri hata. Test: `overrides.rs`.
- [x] **E11k.2** (2026-12-07) Seçenek/diyalog/tetikte `if c { … } else { native() }`, `ad#n`, tetik ezme, 27/27 tablo. Test: `override_tables.rs` (gerçek kit).
- [ ] **E11k Kalan:** diyalog ve tetik ezmenin oyun denemesi.
- [ ] **E12** **Krallık araştırması (eski E4)** + `const` aralık kümeleri: `kit-meta/records` ve `module_constants.py` taraması → `kingdoms_begin..end`, `centers_begin..end` ve `game_start`
  (`module_scripts.py`) kurulumunu `docs/bilgi/krallik-araligi.md` belgesine; aralığa üye ekleme yolu üç aday arasında `uw_kitrun` + oyun deneyiyle seçilir
  (a: `_end` kaydırma, b: sarma ile yeni gizli liste, c: yalnız sona ekleyip `kingdoms` kümesini ardışık yapma). Sonuç yazılıp kod: `before <kit_end>` yerleştirme + `x in kingdoms`
  inişi. Test: `uw_core/tests/golden/const_range_*`, `uw_sim` `for k in kingdoms`; kit derlemesi `new faction.x before kingdoms_end` + `game_start` Native bozulmaz.
- [ ] **E13** Eski sınavlar yeni sözdizimine: `examples/menu_demo` (`override menu`/`change option`/`remove option`) → `override … when false` / `new … before …`; oyunda aynı görünüm
  (E2/3 deney 9), sonra `uw_check` ezme yolu kapatılır. Test: `uw_cli/tests/tmp_menu_demo.rs` yeni biçime çevrilir ve `tmp_` önekinden çıkar.
- [ ] **E14 (son adım: emeklilik, E2/2-derleyici §2.13)** Önce **göç testi** `uw_cli/tests/migrate_locks.rs`: aynı proje eski ön yüzle ve yeni ön yüzle derlenir; `[new_troops]`
  ve `mod` kayıtlarının kilitleri **aynı numarayı** alır (E1/10 (c)5; R9). Sonra sırayla: (1) `core_build.rs:282-295` köprü kalkmış mı (C'de yapıldı, grep ile doğrula); (2) ezme yolu
  `uw_core`'da (E7); (3) `tests/golden` girdileri çekirdeğe çevrilir (`uw_cli/tests/golden.rs`, `structured.rs`, `naming.rs`); (4) yalnız-eskide olanlar envanteri: `area`→std, `attempt/require`→`if`,
  `save`→`var`, ham işlem/`$global`→kaçış kapısı `ms { }` (çekirdeği G2, tamamı H2; H gelmediğinden bu kullanıma sahip örnek varsa o örnek `uw_decomp` ile E sonunda eski yolda **dondurulur**, yeni özellik almaz);
  (5) `uw_syntax` ve `uw_lower` çalışma alanından çıkarılır ve silinir **yalnız** `grep -r "uw_syntax::\|uw_lower::" crates` = 0 ise (kalan kullanıcı `uw_decomp`/`roundtrip.rs`/`words.rs` ise
  F/G sonunda "decomp çekirdek sözdizimi" adımına devredilir, DEVIR'e yazılır); (6) `uw_check`'ten yalnız `Patch` IR + şema okuyucu kalır → `crates/uw_patch` (yeni). Test: `cargo build --workspace && cargo test --workspace`, göç testi, `uw coverage` önceki sayıdan düşmez.

**Oyun sınavı** (`E2/8-sinav.md` §3; tuşlar açılış taramasında teyit, A-2 `numpad_4/5` ile çakışmasın):
- **E-1 Başlangıcı ez:** yeni oyun → Native prolog/karakter yaratma yok, kendi 3 soru açılır (`numpad_7` ile soruyu yeniden aç); kaydet-yükle → seçilen cevaplar aynı. (G K L)
- **E-2 Eşya/betik:** kılıç hasarı (`override item.x { thrust_damage }`) envanterde yeni değer; savaş sonu (`override script.game_…`/`native()` sarma) ganimet +1; yükle → hasar aynı. (G K L)
- **E-3 Native değişti:** kit kaydı elle değiştirilmiş kopya → derleme durur (otomatik, `native_lock` testi). (G)
- **H-2 yarısı (parti hızı, `game_*` dönüşü):** `numpad_8`: gece parti yavaş (kanca dönüşü), gündüz Native hızı; yükle → aynı. (G K S)
- Krallık: yeni krallık + lord + şehir Native'e dokunmadan (`numpad_9`: haritada bayrak, lord konuşur); yükle → kayıtta kalır. (K S)
- Menü: bir Native seçeneği `when false` ile gizlenir, `new … before …` ile yenisi araya girer (`menu_demo`).

**Kayıt uyumu.** `native.lock` (yeni, yalnız büyür) anlamı kilitler, kayıt dosyasını değil (kimlik = sıra değişmez); kopya betikler `slots.lock` ailesinde `[new_scripts]`
sonuna; boş tabanda yer tutucular `[new_<tablo>]` ilk sıralarında; `triggers.lock` kararı G6 deneyine (tetik durumu kayda giriyor mu) bağlı. S1 (derle-değiştir-yükle) adımı: E8 sonunda bir
`.sav` alınır, E14 sonunda yeni derlemeyle açılır; **eski/yeni ön yüz kilit numarası aynı** (E14 göç testi).

**Riskler** (hangi deneyle kapanır).
- Sarma/kopya biçimi Native yazmacını bozar → K9-oyun ve s68+ deneyi (E5), `uw_sim` yazmaç ezilme testi.
- `return` kanalı yanlış (iki kez `set_trigger_result`) → Deney 5; sonuç `hooks.toml`'ı daraltır, K5 değişmez.
- Boş tabanda eksik `game_*` çökmesi → I1 (I durağında); E'de yalnız uyarı + kit derlemesi, `required` I'dan sonra.
- Hardwired yer tutucu yetmez → I1-b; yalnız ilgili tabloya `fill = "kit"`.
- Parmak izi `repr` kararsız → E-3 sınavı + iki derleme aynı hash testi (E2/E8).
- Krallık aralığı Native `game_start`'ı bozar → E12 oyun deneyi (yeni oyun + kaydet-yükle); bozarsa aday (b).
- İki ön yüz kilit sırası ayrışır (R9) → E14 göç testi, geçmeden silme yok.

**Bitti ölçüsü.** `cargo test --workspace` yeşil (sayı komut çıktısından); `uw coverage` önceki sayı korunur; `uw build` raporunda her ezme hedefi için biçim/iz durumu satırı; 27 tablonun
hepsinde en az bir ezme golden testi; `grep -rn "Native adı" crates` Rust'ta Native adı = 0 (A0 kapısı bozulmaz); E-1, E-2, H-2(yarı), krallık sınavları oyunda x/N; E-3 otomatik yeşil;
`grep -r "uw_syntax::" crates` = 0 ya da kalan kullanıcı listesi DEVIR'de.

**Bilerek yapılmayan.** `wrap`/`disable`/`mezar taşı`; `on game.X -> T`; metin seçici `dialog.x["…"]`; Native'i toptan dosyalara dökmek (G); `uw migrate` kaynak yeniden yazımı;
`migrate` kelimesi (M4); kaçış kapısı `ms { }` (G2/H2); tabloya özel `override` Rust dalı.

**İş tahmini.** ~10–12 oturum (E1–E4: 3; E5–E9: 4; E10–E11: 2–3; E12: 1–2 + oyun; E13–E14: 2). 14 adım.

---

## D — Zamanda akan kod: `wait`, `start`, akış, `event`/`emit`
<!-- ilerleme: ağırlık=8 kapsam=çekirdek -->

> Kapanan maddeler (4) arşivde (`docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`, ilerleme betiği sayar): D1, D2, D3, D4.

**Amaç.** Sinematik, VN konuşması, görev zinciri gibi zamanla süren işleri düz kod gibi yazmak (`wait 2 seconds`, `wait until c`, `wait olay`, `wait f()`), kendi olayını
tanımlayıp yaymak (`event`/`emit`/`on`). Elle "faz globali + zaman damgası" durum makinesi (E1-03) ortadan kalkar.

**Neden şimdi / sıra gerekçesi.** Pilot modun çekirdeği (babayla veda, D-1) buna bağlı; bugün `after` zinciri = elle durum makinesi (Assembly eziyeti, Anayasa 3).
D, C'nin etkinlik modelini (U2 import, U1 `when`) ve U9 `uwstore` depo kuralını gerektirir; E'den sonra gelir çünkü akış başlatma kancaları (`on game.start`/menü/diyalog) ezme/olay
yüzeyinin oturmuş hâlini kullanır ve `game_*` dönüşlü kancada `wait` yasağı (E-M1-02) E10'a bağlıdır.

**Giriş koşulu.** C bitti (`uwstore_<n>` sütun düzeni, `slot_bases.toml`, `when`, import zinciri, U7 görev şablonu); B0'dan `ty.rs`/`check.rs`/UIR ve `uw_sim`; E10 (kancalı
dinleyici/override yüzeyi) bitti; A0 K2 (`pos63`) kapısı bitti (konum yazmaç havuzu); U8 deneyi sonucu belli.

**Tasarım kararları** (M1 §1 tablosu aynen; kısa):
- Çıkarım: gövdesinde `wait` geçen `fn` akıştır (imzada kelime yok); çağrı **açık**: `start f(..)` (yanında koşar, tutamaç `flow`) ya da akış içinde `wait f(..)`; düz çağrı E-M1-01.
- İkinci başlatma: yer doluysa `none` döner, `--debug` günlüğe "start ignored"; `max N` (1..255, varsayılan 1) tek sınır kelimesi; iptal yöntem: `h.cancel()`, `f.cancel_all()`, okuma `h.running`, `f.count`; `cancel NAME` kalkar.
- Yereller: `wait`'i geçenler (canlılık) örnek çerçevesine, `uwstore` sütun/alan, satır = örnek (U9); metin/konum `wait`'i **geçmez** (E-M1-03); nesne kimliği sayıdır, geçer.
- `after D { B }` = akış şekeri (`anon.cancel_all(); start anon()`); `every` ayrı yapı kalır. `wait <olay>(..) [when c]` var; `event`/`emit`/`on` kullanıcı olayı, dinleyiciler import sırasıyla.
- Saat: `frame`, `seconds`, `minutes` = görev saati (`$uw_clock_ms`); `hours`, `days`, `weeks` = oyun saati; E-M1-04 harita + saniye hatası. Tutamaç: `((kuşak*256)+k)*256+fid`.
- Kapalı liste (U12): girenler `wait until start event emit max after every flow`; çıkanlar `cancel`, `after … as`. U3 ile uyum: madde düzeyi `while` C'de kalktı; `when c { every frame {} }` yeni akışın "adımlayıcı"sıdır.
- Kayıt: tek dosya `flows.lock`; kuşak parmak izi; görev-bağlı örnek görev bitince iptal ("baştan oynar", VISION:42); harita örneği kayda girer. Görev bitişi: `$uw_in_mission` (kitte tek oyunculu bitiş tetiği yok).

**Adımlar** (M1 §7, `D1`…):
- [x] **D1k Kalan:** *(Denetim 2026-12-18: PROGRESS 2026-12-10 — E-M1-07 sert hataları + `after` şekeri + `examples/company` göçü tamam; golden `company_after`.)* E-M1-07 (`cancel NAME` / `after … as` eski biçim hatası) — `after` akış şekeri (D4k) gelip `examples/company` göç edince.
- [x] **D2k Kalan:** E-M1-02 (motora değer döndüren kancada `wait`), E-M1-04 + W-M1-01 (başlatma yeri bağlam analizi), E-M1-05 (`wait f()` döngüsü), E-M1-08; hata konumlarında sütun (`dosya:satır:sütun`). **Bitti (2026-12-07):** E-M1-02 hata; E-M1-04 **uyarı** (hata değil: menü akışı başlatıp sahne açabilir); E-M1-05/08 vardı; konum aralığı hatayla gider. W-M1-01, W1 oyun deneyine bağlı, D8'de. Test: `flows.rs`, golden `flow_map_seconds`.
- [x] **D3k.1** `if`/`for`/`while` içinde `wait`; akışta `break`/`continue`/`return` (2026-12-07): `lower/flow_plan.rs` gövdeyi durum grafiğine böler, saklanan yereller canlılıkla bulunur; `tests/flow_run.rs` üretilen işlemleri çalıştırır. Oyunda çalıştı: sahnede döngü içinde `wait 2 seconds` (sahibi, 2026-12-07); durdurma ve kaydet-yükle de çalıştı; `wait 1 day` yeni oyunda 6 saat erken bitiyordu, düzeltildi, oyunda doğrulanacak (CHECKUP D).
- [x] **D3k.2** `wait f(x)`: beklenen akışın adımları çağıranın içine açılır (2026-12-07). Test: `flow_run.rs`, golden `flow_wait_call`.
- [x] **D3k.3** `let x = wait f()`: akış değer verir (2026-12-07). Test: `flow_run.rs`.
- [x] **D3k.4** Tutamaçta kuşak (`kuşak*65536+fid`): bayat tutamaç yeni koşuyu görmez; `wait` boyunca gölgelenen adlar kendi yerinde (2026-12-07). Test: `flow_run.rs`. Üçü de oyunda denenmedi.
- [ ] **D3k Kalan:** motor nesnelerinde (`for a in agent`) `wait`, `max N > 1` (`uwstore` örnek satırı), görev-bağlı bayrağı + `$uw_in_mission` ile görev bitince iptal, durum parmak izi.
- [x] **D4k Kalan:** `after D {}` akış şekeri + ifade olarak `flow` değeri, kuşak sınaması (D6 ile), `$uw_in_mission`. **Bitti (2026-12-18):** `after` hem deyim hem değer (`h = after 3 days { … }`; golden `company_after`, `crates/uw_core/tests/time.rs::after_schedules_and_cancel_clears`, `crates/uw_core/src/parse.rs::after_as_value_parses_literal_and_const_delays`); `uw report` her akış için `copies`/`gen`/`mission_bound`/`globals`/`start_ops`/`step_ops` satırı ve JSON `flow_costs` basıyor (`crates/uw_cli/src/report.rs::report_flow_lines_carry_states_clocks_and_measured_cost`, `report_json_includes_flow_costs_and_is_valid_and_deterministic`; `2b0f16bf`, `2e8ce7bf`); kuşak: `crates/uw_core/src/flows_lock.rs::body_only_change_keeps_the_gen`, `structure_change_bumps_the_gen_once_and_accepts_the_fingerprint` + `crates/uw_cli/tests/save_effect.rs::row13_wait_shape_change_bumps_generation`; `$uw_in_mission`: `crates/uw_core/tests/flows.rs::a_flow_keeping_an_agent_is_mission_bound`, `crates/uw_core/tests/flow_run.rs::a_mission_bound_flow_is_cancelled_on_the_map_after_the_mission`.
- [x] **D5.1** `event`/`emit`/`on` (2026-12-07): `lower/events.rs`, E-M1-08 çağrı grafiğinden. Oyunda denenmedi. Test: `events.rs`, golden `event_emit`.
- [x] **D5k Kalan:** `wait olay(..) when`, `on x(..) max N`, dinleyici sırası. **Bitti (2026-12-18):** `wait olay(..) when`: `crates/uw_core/tests/flows.rs::wait_for_an_event_gets_a_hidden_listener_and_resumes_with_its_value`, `crates/uw_core/tests/flow_run.rs` (`a_flow_waits_for_a_mission_event`, `a_flow_waits_for_a_game_hook`, `a_flow_waits_for_a_scene_prop_event`, `a_flow_waits_for_a_key_pressed_edge`) + golden `crates/uw_core/tests/golden/wait_event_when`; `on x(..) max N`: `crates/uw_core/tests/events.rs` (`a_waiting_listener_resumes_after_its_wait_and_drops_a_second_emit_while_it_runs`, `a_waiting_listener_with_max_two_runs_two_copies`, `a_waiting_listeners_when_is_tested_before_the_running_mark_is_taken`, `a_listeners_max_is_checked_like_an_fns`, `a_waiting_listener_of_another_files_event_is_a_flow_of_the_listeners_file`, `missing_condition_or_count_after_when_and_max_gives_plain_errors_with_help`) + golden `crates/uw_core/tests/golden/on_max_two_wait` (`2e8ce7bf`); dinleyici sırası: `crates/uw_cli/src/core_build.rs::imported_files`/`dfs_preorder` (testler `diamond_imports_are_built_in_dfs_preorder`, `import_written_order_beats_path_order`).
- **D5 (özgün madde)** Olaylar: `event`/`emit` (sıralı `call_script`, statik yeniden yayın E-M1-08), `wait olay … when` gizli dinleyicisi (U11 olay–tablo eşlemesi), `on x(..) max N` dinleyicide `wait` = adsız akış. Test: iki dinleyicinin import sırası, `when` süzgeci, meşgulken gelen olay `none` kuralı.
- [x] **D6** `uw_cli` kilit modülü (`uw_cli/src/flows_lock.rs`, `slots.rs` yöntemiyle): `flows.lock` oku/yaz/yalnız büyüt, kuşak artışı, `retired`, kayıt etkisi raporu satırı ("N akış yeni koduyla sürer", "states changed → saved copies cancelled on load"). Test: gövde değişince `gen` sabit, durum değişince +1; silinen akış `retired`; iki derleme bayt aynı (U14). **Bitti (2026-12-11):** modül `uw_core`'da (`flows_lock.rs`), fid tahsisi bildirimde kilitten, grow/relock/rapor core_build'de; yükleme-anı iptali (D4k-c) ayrı madde olarak açık.
- [ ] **D7** `uw_sim` (U14): durum makinesi, iki saat, iptal, bayat tutamaç, kuşak iptali, görev bitişi, çok örnek `max N`, `wait olay` + `emit` — oyunsuz. Test: `uw_sim/tests/flow_*.rs`; özellik testi: rastgele akış zinciri `uw_sim` sonucu == Rust'ta referans. *(Denetim 2026-12-18: `crates/uw_sim/tests/flow_run.rs`, `flow_basic.rs`, `flow_copies.rs` var — görev-bağlı akış/iptal, oyun-saati tek kopya `wait 1 hour`, bayat tutamaç/kuşak ve `max 2`; eksik: gerçek `Lowered` → `uw_sim` köprüsü, iki saat matrisinin tamamı, `wait olay` + `emit`, rastgele akış özellik testi — bkz. `crates/uw_sim/README.md` "D7'de eksik kalanlar".)*
- [ ] **D8** Deneyler W1–W5'in oyun kuyruğu `docs/CHECKUP.md`'ye tek sayfa; sonuca göre: W1 olumluysa W-M1-01 kalkar; W2 olumsuzsa görev bitişi = harita adımlayıcısı ilk turu (zaten tasarımda); W3 >%2 düşüş = saatlik dağıtıcıya katlama; W4 kayıt (a) aynı kodla yükle (b) durum ekleyip yükle; W5 D-1 baştan oynar.
- [ ] **D9** Sınav programları yeni biçime: §4.5 `farewell.uw` (`flow fn` → `fn`, `start`), D-2 sinematik yeniden yazımı (`cinema.uw` 35 → ≤18 satır), D-3 görev zinciri (`event quest_done`, `wait 2 days`). Test: üçü de `uw build` + `uw_sim` senaryosu (kamera çağrısı sırası, `vn.open` bekleme, gün bekleme sonra olay).
- [ ] **D10** Derlem kanıtı: bir modun sıralı sahnesi (sinematik/öğretici) UW'de (MADEN M3 dilimi); `UW_KILAVUZU.md` akış bölümü; `CORE-v0.md` `wait/start/event/emit`.

**Oyun sınavı** (`E2/8-sinav.md` §3):
- **D-1 Babayla veda:** köyde sahne başında `numpad_6` (yeniden oynat); kamera döner, baba konuşur, seçim, bekleme, yay elde; görevden çık-gir → baştan oynar (W5); kaydet-yükle (haritada) → olay zinciri sürer. (G K S)
- **D-2 Sinematik yarıya:** aynı görüntü, `cinema.uw` ≤18 satır. (G S)
- **D-3 Görev zinciri:** köye git → konuş → 2 gün bekle → olay (`numpad_9` yerine günü ilerlet); beklerken kaydet-yükle → kalan süre doğru (W4a); kod değiştirip yükle → iptal günlüğü (W4b). (G K S)
- H-1 dalga arenasının `wait` kısmı D'de test edilir (3 dalga, arada `wait`; şablon H'de).

**Kayıt uyumu.** `flows.lock` (yeni, yalnız büyür), `variables.lock` (`after` tek vade globali aynen), `uwstore_*` kilidi (C'den); `fid` asla yeniden verilmez; sütun ekleme serbest. S1 adımı:
haritada `wait 2 days` bekleyen kayıt (a) aynı derlemeyle (b) durum eklenmiş derlemeyle açılır (W4) — D6 sonunda eski kayıt (B0 öncesi `after` bekleyen) yeni derlemede kaybolmaz.

**Riskler.**
- Görevde oyun saati ilerlemez (G5) → W1; W-M1-01 uyarısı bu deneyle kalkar/kalır.
- Basit tetik görevde koşmuyor (G4) → W2; yedek = harita adımlayıcısı ilk turu.
- Harita adımlayıcısı kare maliyeti → W3.
- Kayıt/kuşak yanlış adımdan devam → W4 + `uw_sim` kuşak testi; kural: yanlış adımdan devam asla.
- Yazmaç taşması (akış gövdesi çok yerel) → derleme hatası (U8) + `uw_sim` testi; `pos63` K2 bulgusu A0'da kapalı olmalı.
- Eski `after`/`every` davranışı bozulur → D4'te mevcut testler değişmeden geçme koşulu.
- `emit` döngüsü / `wait` ile yeniden giriş → E-M1-08 + "devam bir sonraki adımda" kuralı için `uw_sim`.

**Bitti ölçüsü.** `cargo test -p uw_core -p uw_sim -p uw_cli` + `cargo test --workspace` yeşil; her E-M1-xx hatası için `tests/` vakası; `flows.lock` iki derlemede bayt aynı; D-1/D-2/D-3 oyunda x/3;
W1–W5 sonucu `docs/KNOWLEDGE.md` [DENEY] satırı; D-2'de satır sayısı komutla (`wc -l`) ≤18.

**Bilerek yapılmayan.** Gerçek çok iş parçacığı; metin/konum'un `wait`'i geçmesi (v1 sınırı); G2 tetik `delay`; düz çağrıyla otomatik başlatma; `restart/ignore` kelimesi; `stop` anahtar kelimesi; tek oyunculu görev bitişi için kit tetiği uydurmak.

**İş tahmini.** ~7–9 oturum (D1–D3: 3; D4: 2; D5–D6: 2; D7: 1; D8–D10: 1–2 + oyun).

## F — Native'i okumak: `uw view` (okunurluk ölçüsü blok tabanlı, ≥ %95 op)
<!-- ilerleme: ağırlık=7 kapsam=v1 -->

**Amaç.** Native'in her kaydı (menü, seçenek, diyalog, betik, tetik, sunum…) çekirdek dilde okunur ve görünüm geri derlenince aynı işlem dizisini verir; `uw view <yol>` bir kaydı
bütün olarak basar. Görünümde kit biçiminde kalan her satır dilin eksik listesidir (Anayasa 3: eksik = dilin değil derleyicinin borcu).

**Neden şimdi / sıra gerekçesi.** G (Native'i dosyalara dökmek) görünüm yazıcısını olduğu gibi kullanır; E ezmek için `uw view` ister (M3 K7: farkı `uw view <yol>` ile görür). B'nin değer
modeli (tür, havuz) ve C'nin kayıt literal'i olmadan "yazılabilir" kavramı tanımsız; bu yüzden F, E'den sonra gelir. Eski ROADMAP yüzdeleri yanlıştı (E1/06 b): gerçek dağılım komut çıktısından:
akış+koşul `try_*/else_try/eq/ge/gt/lt` ≈ %35,6 · atama/aritmetik/`store_*` ≈ %20,9 · `*_slot*` ≈ %7,6 · `call_script` %4,3 · `try_for_*` %1,8 (eski F3 "%12", F4 "%18", F5 "%15" idi). En büyük dilim hiçbir eski F maddesinde değildi.

**Giriş koşulu.** B0+B (`ty.rs`, yazmaç havuzu `registers.toml`), C (U6 kayıt literal'i, U1 `when`), E (E4 `parse.rs` `override`/`new … before`, E9 diyalog anahtarları `dialog.<durum>[n]`) bitti. E14 (emeklilik) F'yi **beklemez**.

**Tasarım kararları.**
- Birim hem **op** hem **blok** (E1/06 d2): `measure()` (`uw_cli/src/view.rs:44`) `Viewer::block()`/`condition()` çağırır (`uw_core/src/view.rs:130,185`); dört ayrı rakam adlandırılır ve
  DEVIR/ROADMAP'te "kapsam" tek başına yazılmaz: **adlandırılan** (sözlükte adı var, bugün 1013/1060) · **lowered** (hatasız iner, 663/663) · **golden kanıtlı** (`uw coverage` başlığı, bugün ops 7/1060) · **oyunda kanıtlı**.
- Yazılamayan Native argümanları (`Arg::Global`, `Arg::Reg`; E1/06 a): `$g_x` → `global.g_x` (okur/yazar), yazmaç → kitin kendi adı (`reg0`, `s5`, `pos3`). U8 yasağı (UW kodunda `s64-67`/`pos63`) yalnız **yazılan** UW kodu içindir; görünüm ve `--verify` testi
  "Native bağlamı" bayrağıyla derler (denetim kapalı, uyarı satırı). Yeni kelime yok: hepsi kit adı.
- Çok çıktılı işlem (`_get_` + birden çok hedef) B3 demetiyle (`let (x, y) = …`); `position_no` hedefli getter türü (E1/06 d5) `ty.rs`'te "konum" (kit parametre adı `position_no` türü belirler); sayı ×1000 görünümde **ham** değil `Num(Scale)` (M4) — Native'in ham tamsayısı `Num(Raw)`, yazım `raw(…)` değil sade sayı ve satır sonunda yorum yok (değer modeli B'den).
- Gidiş-dönüş gerçek tanımı: görünüm satırları `on …{}` içinde yeniden derlenir, **op listesi aynı** (E1/06 d3). `uw roundtrip` (`uw_decomp`, Native-şekilli yapılı metin, blok birimi) **ayrı şeydir**; belgede ayrı adlanır.
- Kit `ops.json` parametre kaydı bozuk (E1/06 c: 30 gerçek boşluk; "açıklama metni parametre sanılmış") → düzeltme F'dedir (`kit_ops()` ayrıştırması), çünkü Viewer kitten türetilir; H1 bunun üstüne kalan op'ları alır.

**Adımlar.**
- **F1** `uw_cli/src/view.rs`: `uw view --help`, `uw view <yol>` (kayıt yolu M3 K8 biçimi: `menu.village`, `dialog.start[3]`, `script.x`; her diyalog satırının yanına anahtarı) — dosya başlığının vaadi (`view.rs:1-3`) gerçekleşir. Test: `uw_cli/tests/view_cmd.rs` (yol → beklenen metin altın; olmayan yol E5 hata metni).
- [x] **F2** `measure()` blok tabanlı + dört rakam: `uw_cli/src/view.rs` ve `coverage.rs` çıktısı "named / lowered / golden / game" satırları; "reachable" sözcüğü yalnız "named" diye çıkar. Test: `uw_cli/tests/view_measure.rs` (küçük atlas, bilinen oran). **Bitti (2026-12-16):** `Viewer::block_measure`, `require_or_chain`, Native global benzersiz-uzay/konu çıkarımı (rol-duyarlı `UniqueSubjects` + `pos{n}` konum atayıcıları), `*_get_position` + `pos0..63`, `view_f7` `OnceLock` önbelleği ve tüm çalıştırılabilir Native tabloları (`presentation`, `mission_template`, `scene_prop`, `item`, `tableau_material`, `simple_trigger`, `trigger`, `menu`, `script`, `dialog`) kapsayan `render_target` ile canlı Native ölçümü **81.416/85.308 op (%95,4 — v1 ≥%95 kapısı aşıldı!)**, tam blok **8.002/9.113 (%87,8)** (`crates/uw_core/tests/view.rs` 15/15, `view_` birim 58/58, `view::tests` 3/3, `view_measure` 1/1).
- **F3** Akış + koşul (≈ %35,6): `try_begin/else_try/try_end` → `if/else if/else`; `eq/ge/gt/lt/is_between` → ifade; `this_or_next`/`neg` → `or`/`not` (A7.4 `cond_not` kuralı aynı tablo). `uw_core/src/view.rs` `block()`+`condition()`. Test: `uw_core/tests/view.rs` genişler (her koşul kalıbı gidiş-dönüş, doğruluk tablosu `and_or_not` altınıyla aynı).
- **F4** Atama/aritmetik (≈ %20,9): `assign`, `val_*`, `store_*` → `let`/`+=`/atama; Native global/yazmaç yazımı (yukarıda). Test: view testlerine her `val_*` işlemi; `uw_sim` ile "görünüm = ham işlem" değer eşitliği (B0 `uw_sim`).
- **F5** `call_script` (%4,3) → `script.<ad>(…)`; dönüş `reg0` ise `let v = script.f(…)` (atlas çıkış kanalı); kit çıkışı yoksa `reg0` açık okunur. Test: 20 gerçek Native çağrısı altın.
- **F6** Slotlar (%7,6) → `x.<slot_adı>` (`slot_bases.toml`/`slots.json`); adsız slot `x.slot[n]` (genel indeks). Test: slot tablosundaki her tür için bir satır.
- **F7** Döngüler (%1,8): `try_for_range` → `for i in a..b`; `try_for_agents/parties/prop_instances/players` → `for a in agents` (kit adı). Test: golden + `uw_sim`.
- **F8** Metin/konum blokları: `str_store_*` → `"{…}"`, `position_*` → `p.x`; `{`/`"` içeren metin kaçışı (E1/06 a yazılamayan). Test: `view_text.rs`.
- **F9** `kit_ops()` ayrıştırma düzeltmesi (30 op) + `probe()`'u `agent` dışı 363 kelimeye genişlet (`coverage.rs`): `ops.json` `params` doğrulama testi ("parametre adı bilinen kit adı mı"). Test: `uw_cli/tests/coverage_params.rs`; sonuç `skipped` 363 → komut çıktısı.
- **F10** Kayıt bütünü: `uw view menu.X` metin + seçenekler + atlamalar tek görünüm; diyalog durumu bütün satırlarıyla (E9'un anahtar yazımını tamamlar). Test: `uw_cli/tests/view_record.rs` (`village` menüsü altın).
- **F11** Gerçek gidiş-dönüş: `uw view --verify` Native + 17 mod `.txt` derlemi (`kit-meta/corpus`) üzerinde her görünüm satırını geri derler, op listesini karşılaştırır; `uw_core/tests/view_corpus.rs` (örnek altküme her `cargo test`te, tam ölçüm elle). Birim: op ve blok. Bugünkü yalnız 5 elle test (`uw_core/tests/view.rs`).
- **F12** Belge: CORE-v0 "Reading Native", `UW_KILAVUZU` "Native'i oku"; ROADMAP/DEVIR'de dört rakam. Test: `docs_map`.

**Oyun sınavı.** F-1 "Köy menüsünü oku" (`E2/8` §3, türü V = görünüm): sahibi `uw view menu.village` çıktısından bir seçeneği (ör. değirmen koşulu) Module System'e bakmadan anlatır; A3 türü bir sorunun kökünü görünümde bulur. Oyun gerekmez; tuş yok.
Gerileme seti A-1 Alex ve A-3 değirmen, F'nin derleyiciye dokunan adımlarından sonra bir kez yeniden oynanır (F derleyiciyi yalnız `ty.rs` türü için değiştirir).

**Kayıt uyumu.** Salt okur: hiçbir `.lock` değişmez. S1: gerek yok. Tek risk "Native bağlamı" bayrağının üretim derlemesine sızması → test: `uw build` U8 denetimi açık.

**Riskler.** (1) %95'e erişilmez (kalan op'lar atlas dışı) → F2 dört rakamı kalan her op için nedeni (liste) basar; ölçüt "≥ %95 **veya** kalan her op nedenle belgeli". (2) Görünüm satırı geri derlenince farklı op (kalıp çakışması) → F11 op listesi karşılaştırması, sapma = görünüm kuralı yanlış, atlama yok. (3) `position_no` türü kit adından çıkmıyor → Deney: `agent.speed` değerini oyunda yazdır (CHECKUP kuyruğu); sonuç sayıysa tür `number`, vektörse demet. (4) 17 mod `.txt`'inde Native'de olmayan op (mod uzantısı) → `corpus` kapsamı "kit op'u" ile sınırlı, dışı sayılmaz.

**Bitti ölçüsü.** `uw view` çıktısı: op birimiyle ≥ %95 (kalan her op nedenli), `cargo test --workspace` + `uw_core/tests/view_corpus.rs` yeşil; `uw coverage` dört rakamı komut çıktısı; sınav F-1 yapıldı (x/N: 1/1).
**Bilerek yapılmayan.** Görünümü düzenlenebilir proje yapmak (G); `uw roundtrip`'i çekirdek görünüme çevirmek (G4); `kit_ops` dışındaki atlas çıkarımı.
**İş tahmini.** 6–8 oturum (F3/F4 ikisi büyük; F9 kit verisi).

---

## G — Native bir UW projesi (`uw new --from native`) ve eski ön yüzün silinmesi
<!-- ilerleme: ağırlık=9 kapsam=v1 -->

**Amaç.** Native'in tamamı klasörlere ayrılmış, okunur, **düzenlenebilir** çekirdek-dil dosyaları olarak dökülür; dökülmüş projeden derlenen oyun Native ile aynı oynar; modcu "istemediğini sil,
istediğini o dosyada değiştir" der. Aynı adımda `uw_decomp` çekirdek sözdizimi üretir ve `uw_syntax` + `uw_lower` çalışma alanından silinir (`grep -r "uw_syntax::\|uw_lower::" crates` = 0).

**Neden şimdi / sıra gerekçesi.** F görünüm yazıcısını ve "yazılamayan = `ms {}`" ihtiyacını verdi. Dökücü bugün eski biçimi üretiyor (`uw new --from native`, `crates/uw_decomp/src/project/mod.rs`: "Export only … not compiled yet"),
bu yüzden eski ön yüz silinemiyor: decomp çekirdek sözdizimi üretmeden iki ön yüz sonsuza dek yaşar (E2/2 §2.13 adım 3; kırmızı çizgi 2: "iki ön yüz v1'e girmez").
E14'te silme `grep = 0` şartına bağlıydı ve kalan kullanıcı decomp/`roundtrip.rs`/`words.rs` ise G'ye devredilmişti; kalan silme burada biter.

**Giriş koşulu.** F bitti (görünüm yazıcısı, `view_corpus`). E14 adımları (1)–(4) ve (6) bitti: köprü kalkmış (`core_build.rs:282-295`), ezme yolu `uw_core`'da, `Patch` IR + şema okuyucu `crates/uw_patch`'te, göç testi `uw_cli/tests/migrate_locks.rs` yeşil, "yalnız-eskide" envanteri (`area`, `attempt/require`, `save`, ham işlem/`$global`) yazılı. C bitti (U6 kayıt literal'i; dökülen kayıt `new <tablo>.<ad> { … }`).

**Tasarım kararları.**
- Dökülen biçim **çekirdek sözdizimidir**: kayıt = U6 `new` literal'i; betik/menü/diyalog/tetik gövdesi = F'nin görünüm yazıcısı; U7 görev şablonu iç içe `entries`; U12 kapalı liste dışında kelime üretilmez. Eski Native-şekilli yapılı metin (`readable_t059…t112` testleri) tarihe karışır.
- **`ms { }` çekirdeği G'de** (H2 tamamlar): dökücü hiçbir işlemi atamaz; görünümde yazılamayan her işlem `ms { (op, args…) }` olarak dökülür. Bu, E14'ün "kaçış kapısı H'ye bağlı" kaydını kapatır (E2/2 §2.13 adım 4; G3 `ms { }` yazmıştı, `native(…)` çağrısıyla çakıştığı için kelime **`ms`** seçilir, E2/1 §218; başkana işaret).
- Klasör düzeni konu başına, okunur ad kimlikten ayrı (`town_6` → `praven` yalnız ad ipucu; kimlik değişmez, `slots.lock` U13): `native/menus/…`, `native/scripts/<küme>/…`, `native/dialogs/<durum>.uw`, `native/troops.uw`… Bağ denetimi (silinen dosyaya bağlılar) `uw graph`/`impact.rs` kapsama bağlı.
- Karışık kip (eski G4): bir dosya dökülmüş, kalanı "Native + fark" — iki kipte de aynı `override`/`new` sözdizimi (M3 K1); dökülmüş kayıt Native kaydının yerine geçer, parmak izi `native.lock` dökülmeyen kayıtlar için sürer (K7).
- Derleme eşitliği ölçüsü bayt değil **kayıt/işlem anlamı**, mümkünse bayt: dökülmüş projeden derlenen `module_*.txt` ↔ Native'in `.txt`'i; kıyas `kit-meta/native.baseline.json` + 32/32 (E2/2 §2.14-4).
- **`.txt` girişli çevirim (kaynaksız modlar), X durağı:** aynı G5 ölçüsüyle derlenmiş `.txt`'ten UW'ye çevirme haritası `docs/bilgi/txt-yol-haritasi.md`'dedir (X0 envanter → X8 çekirdek çıktıya senkron geçiş). G'nin `.py`/atlas girişinin tamamlayıcısıdır; aynı `RawOp`/kayıt ara ürününe iner.

**Adımlar.**
- **G1** Klasör düzeni ve ad kuralı: `uw_decomp/src/project/layout.rs` (var) çekirdek biçime göre güncellenir; `kit-meta/aciklama` okunur adlar. Test: `uw_decomp/tests/layout_*.rs` (27 tablonun dosya yolu belirlenimli; iki dökümde bayt aynı).
- **G2** `ms { }` çekirdeği: `uw_core/src/parse.rs` (`ms_block`), `ast.rs`, `lower/ms.rs` (`(op, argümanlar)` kit adıyla; argüman `:yerel`/`$global`/UW adı çözümlenir, `set_fixed_point_multiplier` yalnız burada serbest). Test: `uw_core/tests/golden/ms_*`, kitle derleme; `uw_sim` ham işlemi yürütür. (H2 uyarıyı/UW bağlamayı ekler.)
- **G3** `uw_decomp` yazıcıları çekirdeğe: `decompile.rs`, `records.rs` (2165 satır), `extract/{menus,dialogs,scripts,triggers,presentations,mission_templates,other}.rs` çıktısı F yazıcısı + U6 literal'i; `uw_decomp/Cargo.toml` `uw_lower` yerine `uw_core` (`to_raw` `lib.rs:105-118` kalkar, kendi `RawOp`). Test: `uw_decomp/tests/*` beklenen metinler yeni biçime (`UW_BLESS=1`, her satır el denetimi: kapsam silinmez).
- **G4** `uw roundtrip` ve araçlar: `uw_cli/src/roundtrip.rs:195` `parse_block` → çekirdek ayrıştırıcı; `words.rs:270` `Item::Fn` → çekirdek AST; `build.rs:374,378` eski ayrıştırma yolu kaldırılır (artık tek yol `core_build.rs`). Test: `uw roundtrip` komutu `TOTAL 9113 blocks structured … failed 0` önceki sayıdan düşmez (komut çıktısı).
- **G5** Geri derleme eşitliği: `uw build` dökülmüş proje → `.txt` ↔ Native `.txt`; `uw_cli/tests/native_project.rs` (iki yönlü: kayıt bazında fark raporu, 27 tablo). Ölçüt 32/32 dosyadan kaçı bayt-aynı; farklar sınıflandırılır (sıra/boşluk/anlam) ve anlam farkı 0 olmalı.
- **G6** Karışık kip: `uw.toml`'da `base = native` + dökülmüş alt küme; dökülmeyen kayıtlar `native()` ile Native'den gelir (M3). Test: bir menü dökülür, kalan Native; derleme `native.baseline.json` ile yalnız o menü farklı.
- **G7** Silme ve bağ denetimi: dosya silinince ona bağlı olanlar derleme hatası ("şunu kullanan 4 yer var", konum listesi); `uw_cli/src/impact.rs`/`graph.rs` kayıt bağ grafiğine bağlanır. Test: turnuva dosyası silinir → beklenen 4+ bağ hatası; silinmiş dosyanın kimliği `slots.lock`'ta yer tutucu olarak kalır (kimlik = sıra, hiçbir kayıt silinmez; M3 §4).
- **G8** Eski test girdileri: `uw_cli/tests/{golden,structured,naming,tmp_menu_demo}.rs` kalan `uw_syntax` girdileri çekirdeğe (E14-3 yapmışsa doğrula; kalan = burada). Test: `grep` ile sıfır.
- **G9** **Silme:** `uw_check` içinde kalan `uw_syntax`/`uw_lower` kullanımı (151 satır) `uw_patch` taşımasının ardından sıfırlanır; `uw_syntax`, `uw_lower` (ve boşalan `uw_check`) çalışma alanından çıkar, dizinler silinir; `Cargo.toml` `members`; `docs/ARCHITECTURE.md`, `docs/HARITA.md` crate listesi aynı commit'te. Test (kapı): `grep -r "uw_syntax::\|uw_lower::" crates` = 0 + `cargo build --workspace` + `cargo test --workspace` + `uw coverage` önceki sayıdan düşmez + iki derleme bayt aynı. Sıfır değilse kalan her kullanıcı satırı tek tek adlanır; silme yapılmaz.
- **G10** Belge + DEVIR: `CORE-v0`, kılavuz "Native'i dosyalara dök"; `docs/KNOWLEDGE.md`'ye "eski ön yüz kaldırıldı, eski golden biçimi yok".

**Oyun sınavı.** G-1 (`E2/8` §3, G K V L): `uw new d --from native && cd d && uw build` → **dökülmüş Native ile** yeni oyun, bir savaş, kaydet/yükle Native gibi (menü `F5`/Native kısayolu; ek tuş yok); sonra turnuva dosyası silinir → bağ hatası (derlemede, oyun yok); sonra bir şehir menüsünü dosyasında değiştir → oyunda yeni seçenek. Yükle: eski `.sav` (G10).

**Kayıt uyumu.** Hedef: Native'in kendi `.sav` dosyası dökülmüş projede açılır (hardwired sıra, kimlik = sıra). Dökülmüş projede `slots.lock [new_<tablo>]` boş başlar (hiç yeni kayıt yok); dosya silinirse kimlik yer tutucu. S1: dökücü ilk çalışmasından sonra `.sav` alınır, G9 sonrası yeni derlemeyle açılır. `base = native`'den dökülmüşe geçiş `.lock` ailesini değiştirmez (test: iki derleme `slots.lock` aynı).

**Riskler.** (1) Dökülmüş çıktı bayt-aynı değil (sıra/boşluk) → G5 farkları sınıflar; anlam farkı bulunan blok `ms { }` ile dökülür (kayıp yok). (2) `uw_check` içindeki 151 kullanım yalnız Patch IR değil → G9 öncesi `uw_patch` taşıması E14-6'da bitmediyse G9 ölçütü sıfır olmaz: **silme ertelenmez, ayrı adım "G9a uw_check ayrıştırma"** DEVIR'e yazılır. (3) `uw_decomp` testlerinin beklenen çıktıları 80+ dosya → toplu `UW_BLESS` yutma riski; her dosya `git diff` ile gözden geçirilir. (4) Okunur ad çakışması (iki `town_6` benzeri) → aynı adlı kayıtlara `_2` eki ve `native.lock`'a yaz; çakışma sayısı raporda.

**Bitti ölçüsü.** `grep -r "uw_syntax::\|uw_lower::" crates` çıktısı boş; `cargo build/test --workspace` yeşil; G5 raporunda anlam farkı 0; sınav G-1 oyunda (1/1).
**Bilerek yapılmayan.** Native'in eski sürüm `.sav`'ları; dökülmüş Native'i ekstra otomatik sadeleştirme (okunurluk iyileştirmesi F'de); `uw_syntax` için uyumluluk kabuğu.
**İş tahmini.** 8–10 oturum (G3 en büyüğü, 2–3 oturum; G9 yarım gün ama yan etkisi geniş).

---

## H — Motorun %100'ü: kalan işlemler, `ti_*` kancaları, kaçış kapısı, presentation
<!-- ilerleme: ağırlık=7 kapsam=v1 -->

**Amaç.** 1060 işlemin her biri, 45 `ti_*` kancası her tabloda (tabloya göre), presentation/overlay/tableau işlemleri UW'den erişilir; yetmeyen yerde `ms { }` ham satır yazılır.
Eski H2 (`game_*` dönüşü) E10'da, eski H6 (görev şablonu) C'de bitti; H onların üstüne kalanı kapatır.

**Neden şimdi / sıra gerekçesi.** Anayasa 3 (sıfır tavan). E–G çıkarken yazılamayan şeyler listesi çıktı (F9 `skipped`, G2 `ms {}` ihtiyacı); I (boş dünya) 27 tablonun tüm tetiklerine ve sunum işlemlerine ihtiyaç duyar. Sıra: F/G → H → I.

**Giriş koşulu.** G bitti (`ms {}` çekirdeği G2'de, F9 `kit_ops` düzeltmesi), E10 (`game_*`), C (`new mission_template`, `ui.bar` std'ye), U11 olay–tablo eşlemesi A0'dan (atlas alanı). `uw_sim` ilk sürümü (B0).

**Tasarım kararları.**
- `ms { }` tek kaçış kapısıdır (G2'de çekirdek): içinde kit işlemleri `(op, a, b)` kit adıyla; UW adları (`let` yerelleri, `x.alan`, `global.x`) argüman olarak bağlanır; derleyici içeriği ayrıştırıp **yazmaç/slot kullanımını sayar** ve U8/K9 çakışmasında uyarı verir; `ops.json`'da UW karşılığı olan işlemde "bunun UW karşılığı var: `agent.speed = …`" uyarısı (U15 sessizlik yasağı: ham satır sessiz kalmaz). Mekanik anlam taşımaz (Anayasa 2).
- `ti_*` kancası = `on <tablo>.<olay>` (U11); tabloya özel Rust yok: atlas "can only be used in" alanı + `kit-meta/records/*.toml` `triggers` alanı tiplenir (bugün `ty="raw"`: items, scene_props, mission_templates, party_templates). Yanlış yerde kanca = hata (A0'da yapıldı, burada 45'in tamamı kapsanır).
- Presentation: `presentation.x` (M3 K10; `screen` kelimesi kitin `screen.*` kolay işlemleriyle çakışır); overlay işlemleri kitten, her sunum tetiği `ti_on_presentation_*`.
- U9/U15: sıcak kancada (`game_get_*`, `ti_on_agent_hit` her ajan) `wait`/sunum işlemi hata (M1 "kanca sıcak yol"); `--debug` kip sayaç (E2/3 §4).
- Anlam kanıtı kuralı: H'de op "lowered" ≠ "doğru"; her op sınıfı için `uw_sim` ya da kit derlemesi + gerektiğinde oyun satırı (CHECKUP). Kapsam sayısı dört rakamla (F2) yazılır; "1060/1060" yalnız **adlandırılan** için.

**Adımlar.**
- **H1** Kalan işlemler: F9 sonrası `skipped` listesi (komut çıktısı; ilk ölçümde 47'den 17'si akış/koşul sözdizimiyle karşılanıyor, 30'u gerçek boşluk — F9 bunları kapatır); her kalan op: genel kurala bağlanır ya da nedeni `kit-meta/engine-facts.toml`'a ([DENEY] etiketi) yazılır (çok oyunculu, yalnız `ms`). Test: `uw_cli/tests/coverage_ops.rs` ("her op: lowered ∨ nedenli"); `uw coverage` 1060 adlandırılan veya nedenli.
- **H2** Kaçış kapısı tamamlanır: UW adı bağlama, yazmaç/slot sayımı, "UW karşılığı var" uyarısı (`ops.json`→kelime eşlemesi), `ms` içinde `try_begin` bloğu. Dosya: `uw_core/src/lower/ms.rs`, `parse.rs`. Test: `golden/ms_bind_*`, `uw_sim`; sınav H-2 ikinci yarısı.
- **H3** `ti_*` kancaları, tablo tablo: 45 kancanın her biri için hangi tabloda geçerli (atlas), `on item.<ad>.weapon_attack`, `on scene_prop.<ad>.use`, `on mission_template.<ad>.agent_hit`, harita ikonu, parti şablonu. Test: `uw_core/tests/golden/ti_<kanca>`(45 dosya) + `uw coverage` hooks satırı 45/45 silver; `uw_sim` olay tetikler.
- **H4** Presentation tam: `ops.json` overlay/presentation grubunun hepsi (liste kutusu, kaydırma, giriş kutusu, `overlay_set_*`), tableau (`new tableau_material.x { … }` + view %70,9 zemin), `ti_on_presentation_*`. `crates/uw_core/src/lower` sunum yolu; `ui.bar` std'ye taşınmıştır (C). Test: golden + kit derlemesi `examples/…/presentation`.
- **H5** `uw_sim` kapsamı: simülatörün işlem sınıfları listesi (bugünkü ~120 → kapsanan sınıflar `kit-meta/core`'da etiketli); simüle edilemeyenler "oyun gerekir" etiketi (`uw sim --list`). Test: `uw_sim` bulanık (rastgele ifade) kalıbı kalan sınıflara genişler. **Yapıldı (2026-12-13):** sınıflar `uw_sim::op_classes()` içinde tek kaynak (12 sınıf, 192 ad + 1 sim-only `str_store_result_string`); `uw sim --list` bunları JSON basar (`supported_ops` 193); `coverage_classes.rs` envanteri kütüphane listelerini sınıf senaryolarıyla çapraz pinler. Ayrıca `kit-meta/core` etiketi tutulmaz: etiketin kaynağı kodun kendisi, dışa yansıması `--list` çıktısıdır.
- **H6** Sıcak yol sayaç/maliyet raporu: `uw build --debug` `game_get_*` ve `ti_*` kancalarına çağrı sayacı; `time::report` satırı (E2/3 §4). Test: rapor altın; oyunda 200 ajan karesi M'de ölçülür.
- **H7** Belge: `CORE-v0` "Escape hatch" ve "Events by table", kılavuz "ms ne zaman"; `docs/bilgi/engine-facts` [DENEY] sonuçları.

**Oyun sınavı.** H-1 Dalga arenası (`E2/8` §3; G K S L; **C'nin görev şablonu + D'nin `wait`'ine dayanır**): kendi `new mission_template.arena` 3 dalga, dalgalar arası `wait`; `numpad_6` ile gir, her dalgada düşman sayısı artar, kaydet-yükle sonrası yeniden başlar (görev kayıtta yok, VISION:42). H-2 Parti hızı/`ms{}` (G K S): `numpad_8` gece parti yavaş (E10 kancası, E sınavında yarım) + bir işlem **yalnız** `ms { (…) }` ile (ör. kit işlemi UW karşılığı olmayan bir getter çıktısı ekranda). Ek: kendi tableau'lu bir ekran (sancak/portre), `numpad_0` ile aç, Esc kapatır.

**Kayıt uyumu.** `ms` içindeki global/slot kullanımı derleyici tarafından `variables.lock`/`slots.lock`'a işlenir (gizli slot sızmaz); `ti_*` kancası eklemek tetik listelerini büyütür: G6 deneyi (tetik durumu kayda giriyor mu) sonucuna göre `triggers.lock` (E'de açıldıysa burada sıra kuralı). Presentation durumu kayda girmez. S1: H3 sonunda `.sav` alınır, H7 sonrası açılır.

**Riskler.** (1) `ms` içinde Native yazmaç/`pos63` kullanımı (K2 pos63 blokları aralarda tutuyor) → H2 sayımı uyarı verir, hata değil; `s64-67`/`pos63` yazımı hata (U8) — Deney s68+/pos64+ sonucuna göre pencere. (2) Sıcak yoldaki kanca UW maliyeti kareyi düşürür → H6 sayaç, M'de 200 ajan ölçümü. (3) Bazı işlemler motorda belgesiz davranış (çok oyunculu) → `engine-facts.toml` "[DENEY gerekli]", kapsam yüzdesinden çıkarmak yok, "nedenli" sayılır. (4) 45 kancanın tablo eşlemesi kit yorumundan eksik çıkar → `header_triggers.py` taraması + oyun satırı; eksik = A0 verisine ek.

**Bitti ölçüsü.** `uw coverage` adlandırılan op 1060/1060 veya her istisna nedenli; hooks satırı 45/45 silver; `ms {}` testleri yeşil; sınav H-1, H-2, tableau ekranı (3/3).
**Bilerek yapılmayan.** Çok oyunculu işlemlerin oyun doğrulaması; derleyicide presentation şablonu ("liste ekranı" gibi) — onlar K'nın std'si; `ms { }` adı.
**İş tahmini.** 6–8 oturum (H3 ve H4 ikişer; H1 komut çıktısına göre).

---

## I — Sıfırdan dünya: `base: empty`
<!-- ilerleme: ağırlık=8 kapsam=v1 -->

**Amaç.** Modcu boş tabanla başlar: şehrini, krallığını, kültürünü, lordunu, eşyasını, görev şablonunu, sunumunu kendisi `like`'sız tanımlar; motorun konumsal kurallarını (hardwired 61 kayıt, `game_*` dönüşleri) derleyici
yer tutucuyla doldurur; Native'in hiçbir betik kuralı (kültür, şehir sahibi) derleyiciye girmez (Anayasa 2, 4).

**Neden şimdi / sıra gerekçesi.** 27 tablo `new` ile yazılabilir (C kayıt literal'i) ve H bütün işlem/kanca/ekranı verdi; boş tabanın artık eksik parçası yoktur, yalnız motor ön koşulları kalmıştır. I1 deneyi (kodsuz) **A'nın deney turunda yapılmış sayılır**; I'nın girişi onun sonucudur.

**Giriş koşulu.** **I1 sonucu yazılı:** `docs/bilgi/bos-taban.md` — R1 (eksik `game_*` çökme/yanlış mı; hangi kanca `required = true`), R2 (items hardwired sınırı 17 mi 125 mi), R3 (haritasız/1 düğümlü harita açılıyor mu), R4 (`start` diyalog durumu, `close` sabiti), yer tutucuyla `start_phase_2`/15 diyalog durumu açılışı (I1-b). Yoksa **I başlamaz**, adım I0 olarak oyun turuna eklenir. E (K11–K12 uygulama: `hooks.toml` `required`, hardwired `fill`), E12 `const` aralık kümeleri, C (U6, U7, U9), H bitti.

**Tasarım kararları.**
- **Taban seçimi:** `uw.toml` `base = "native" | "empty"`; **kayıt açıldıktan sonra değiştirilemez** (kayıt uyumu: tablolar tamamen farklı; değişirse `.lock` varlığı hata, U13). `uw new --empty` iskeleti (E2/4 eksik adım).
- **Yer tutucu = asgari geçerli kayıt** (M3 K12): `kit-meta/records/*.toml` `default` sütunu (E1'de eklendi) + `hardwired.toml` 61 kayıt; modcu aynı kit adıyla `new troop.player { … }` tanımlarsa yer tutucunun yerine geçer; tanımlamazsa bilgi satırı. Animasyonlar `fill = "kit"` (tek istisna). Native kopyası **değil**.
- Eksik `game_*` = boş gövde + W2 uyarı (K11), `required = true` olanlar zorunlu; `native()` boş tabanda E6 hatası.
- **Aralık/küme** (`E3/4-sorgu` B3): boş tabanda `*_begin/_end` yok; `const lords = [troop.a, troop.b]` (ya da kendi kayıtlarından `const` aralık) modcu bildirir; `new troop.x before …`, `x in lords`, `for l in lords`; iniş aralık ya da gizli liste (`uwstore`, U9a), `slots.lock` sırasıyla çakışırsa liste yoluna düşer (R5 testi). Native tabanda aynı yapı kit aralığıdır (E12).
- Modcunun ilişkileri = modcunun alanları (`var town.lord: troop`, `var faction.culture: faction`; U9b taban); kayıt gövdesinde şema dışı ad = o `var` alanının başlangıcı (`game.start`'a yazılır). Okunur ad çakışması: modcunun `new` adı atlas takma adından üstün, çakışma bilgi satırı (E3/4 A3).
- 256 bit yüz kodu ve float harita koordinatı ayrı **literal türleri** (`bits`/`coord`); ×1000 sayı modeline sığmaz (E2/4 R8); şema türü kitten.
- Tabloya özel kod yok; 27 tablo (atlas, E1/04: "28" sayısı yanlış — belgelerde 27'ye çevrilir, `docs/arsiv/dil/DIL_TAMAMLAMA_TEFTISI.md` ve `AGENTS.md`'deki "28" ifadesi kitten sayılmış tablo listesine düzeltilir).

**Adımlar.**
- **I1** I1 sonuçlarını koda bağla: `hooks.toml` `required = true` (deney kanıtı satırıyla), `hardwired.toml` `fill = "kit"` yalnız kanıtlı tablolarda, items sınırı (R2) hardwired'e; `docs/KNOWLEDGE.md`'ye [DENEY]. Test: `uw_decomp/tests/hardwired_t122.rs` genişler, `kit-meta` tutarlılık testi (`required` olanın betiği yazılmamışsa hata).
- [x] **I2** `base: empty` derleme yolu: `uw_cli/src/core_build.rs` tablo listelerini Native yerine yer tutucu listesiyle kurar (`py/uw_runtime.py` `empty_base(table)`: HW kayıtları şema default'larıyla; silme işlevi yok, Native listesi yüklenmez); `uw new --empty` iskeleti. **Bitti (2026-12-16):** `core_build_empty.rs` (`uw.toml`, `base.lock`, `SeedPlan`, `with_seeds`, `check_patches`) hem `uw build` hem `uw check` yoluna bağlı (`core_build_empty::tests` 12/12).
- [x] **I3** Yer tutucu üretimi ve ezme: 61 hardwired kayıt sırasıyla `[new_<tablo>]`'in ilk sıralarında, modcu aynı adla tanımlarsa yerine geçer (`uw_core/src/lower` konum kuralı, tabloya özel Rust yok). **Bitti (2026-12-16):** `core_build_hardwired.rs` (`HARDWIRED_PLACEHOLDERS` 61 kayıt + `plan.without(&replaced)` kullanıcı ezmesi; `core_build_hardwired::tests` 22/22).
- [x] **I4** Boş tabanda `game_*` ve `native()`: E10 yer tutucu betikleri; `native()` hatası; W2 raporu. **Bitti (2026-12-16):** `core_build_native_empty.rs` (49 kanca tohumu, 30 kanallı W2 uyarısı, 19 kanalsız sessiz, `native()` reddi) hem `uw build` hem `uw check` yolunda aktif (`core_build_native_empty::tests` 10/10, `crates/uw_cli/tests/empty_hooks.rs` 3/3).
- [x] **I5** `raw` alanların tiplenmesi tamamlanır (C'de yapılmayan): faction `relations`, scene `terrain_code`, party `initial_coordinates`, mission_template `spawn_records`/`triggers`, triggers/scripts/strings `raw`. **Bitti (2026-12-13, doğrulandı 2026-12-16):** raw 60→40 (asset-adı/dosya alanları `text`, listeler `list:`, `spawn_records` sabit tuple) — kalanlar `crates/uw_cli/tests/records_raw_count.rs` pininde gerekçeli (1/1); roundtrip 12.815/12.815 exact.
- [x] **I6** 27 tablonun her biri sıfırdan `new` (like'sız): `ref_tag`'siz tablolar (`info_pages`, `postfx_params`, `skins`, `dialogs`, `triggers`, `simple_triggers`) dahil; `music`/`track` takma adı `declare.rs`'de destekli. **Bitti (2026-12-16):** `crates/uw_cli/tests/new_all_tables.rs` (1/1) 27/27 tablonun tamamını `like`'sız `uw_core::parse` → `lower` → `uw check` hattından uçtan uca kanıtlar.
- **I7** Adlı küme boş tabanda (`const` liste/aralık) + 3 kademe × 6 kültür = 18 asker üreten dosya düzeyi `for` (C'de yazıldı) ile birlikte; R5 testi: iki sürüm derle, kimlikler sabit. Test: `golden/const_set_empty_*`.
- **I8** Dünya ilişkileri ve bağ denetimi: şehir → krallık, lord → krallık/şehir, kültür → asker ağacı; sahipsiz şehir hatası iki yeri gösterir ("lord_aldric ardan'a bağlı ama ardan tanımsız; en yakın: faction.arden"); `uw graph` kayıtlar arası. Test: `uw_cli/tests/world_links.rs`.
- **I9** Karakter ve parti tanımı: yüz kodu `bits`, `skills = { … }` (bits parçaları ifade), envanter listesi, `new party_template`, `ai_behavior` kitten; lordun haritada dolaşması modcunun kodudur (Native'in `script_npc_decision` kuralı derleyiciye girmez; isterse G'nin dökümünden `import`). Test: golden + kit derlemesi.
- [x] **I10** Harita ön ayarı ve proje ön ayarları: `uw new <dir> --preset native|empty` (ve `--empty` kısayolu) `uw.toml` + `main.uw` + `features/` iskeletlerini kurar, boş taban Native `map.txt`'yi motor verisi olarak kopyalar. **Bitti (2026-12-16):** `crates/uw_cli/src/new.rs` + `crates/uw_cli/tests/presets.rs` (2/2) + `crates/uw_cli/tests/new.rs` (4/4).
- **I11** Belge: `CORE-v0` "Empty base", kılavuz "10 dakikada boş dünya"; `docs/VISION.md` bitiş çizgisi maddesi için sahibine bildirim.

**Oyun sınavı.** I-1 Küçük dünya (`E2/8` §4.6; G K S L): `numpad_1` oyun açılır → tek şehir/krallık/lord, oyuncu şehirde; lord haritada dolaşır (`numpad_2` ile konumunu yaz), konuşulur (`start` durumu), 3 kademeli asker ağacı bir seviye yükseltilir; kaydet-yükle → her şey yerinde. Gerileme seti A-1, C-1, D-1 bu tabanda değil `native`'de oynanır (taban değişimi yasak).

**Kayıt uyumu.** `[new_<tablo>]` yer tutucular ilk sıralarda ve kilitli; `base` değişimi hata (yukarıda); yeni sürümde eklenen lord eski kayıtta yok (E1/13 N10; R9) → `migrate` U13 kapsamı M'de; I'da yalnız "yeni üye `slots.lock` sonuna" kuralı test edilir. S1: I10 sonunda `.sav`, I11 sonrası açılır.

**Riskler.** (1) Eksik `game_*`/hardwired yer tutucusu motoru çökertir (I1 sonucu olmadan) → giriş koşulu zorunlu; çökerse o kayıt `fill = "kit"` ya da `required` (K11/K12 kuralı, kanıt satırıyla). (2) `const` aralık kümesi ↔ `slots.lock` çatışması (R5) → I7 iki sürüm testi. (3) Haritasız oyun açılmaz (R3) → I10 yedeği. (4) Şema `default`'ları kitten tam okunamaz (E2/4 R6) → okunamayan alan zorunlu alan olur, hata metni alanı söyler; `uw new --from native` taraması 27 tabloyu sayar. (5) Tablo sayısı belgelerde 28 geçiyor → I6/I11 düzeltir. (6) `mission_templates.toml` `spawn_records` tipli değil → I5.

**Bitti ölçüsü.** `uw new --empty && uw build` boş mod oyunda açılıyor (I1 sonucuyla aynı); `new_all_tables` 27/27; `records_raw_count` her raw nedenli; `cargo test --workspace` yeşil; sınav I-1 oyunda (1/1).
**Bilerek yapılmayan.** Gerçek harita/arazi/ses/model (J); Native lord/ekonomi AI'sını derleyiciye eklemek; `migrate` (M); `native haritası içi boş` dışındaki ön ayarlar.
**İş tahmini.** 7–9 oturum (I2, I5, I6 büyük; I1 sonucu iyi çıkarsa alt sınır).

## J — Varlıklar ve harita: dosyayı koy, UW halletsin
<!-- ilerleme: ağırlık=4.5 kapsam=v1 -->

**Amaç.** Modcu model, doku, ses, müzik, harita dosyasını `assets/` altına koyar; kodda adıyla kullanır. `module.ini`, `.brf`
kaydı, tablo girdisi (`meshes`, `sounds`, `music`, `skins`…) ve dosyanın çıktı klasörüne kopyası derleyicinin işidir.
**Neden şimdi.** I ile kendi dünyası olan modcunun ilk duvarı varlıktır (`E2/4-sifirdan.md:173`: boş tabanda mesh adları atlas'ta yok → J).
Native üstü modda da gerekir (kendi kılıcın). J, K'dan önce: std bileşenlerinin ses/doku istemesi (K) varlık yoluna dayanır.
**Giriş koşulu.** I bitti (`base: empty` oyunda, I1 sınavı), C bitti (U6 `new <tablo>.<ad>`: `mesh = …` alanı yazılabilsin).
Deney **J-D1** (aşağı) A/I turunda yapılmış olmalı.

**Tasarım kararları.**
- J-K1 Varlık kelimesi yok (U12): `assets/` klasör taraması; dosya adı = kimlik (`assets/meshes/kendi_kilicim.brf` → `mesh.kendi_kilicim`),
  başka tablo alanı gibi kitten şemadan (`kit-meta/records/*.toml`, `meshes`/`sounds`/`music`/`skins`) türeyen yol (`mesh.*` kimlik
  türü derleme zamanlıdır; eksik dosya = derleme hatası, "did you mean" ile).
- J-K2 Derleyici yalnız KOPYALAR ve KAYDEDER; `.brf` içeriğini çözmez ve 3B araç yazmaz. `.brf` içindeki mesh adları dosyadan okunur
  (başlık ayrıştırıcısı yalnız adları sayar) → kitin `module_meshes`'inin dosyadan üretilen eşi.
- J-K3 Harita (J4–J5): iki katman. (a) **Hazır sahne dosyası**: `assets/scenes/x.sco` + `new scene.x { terrain_code = … }` (kopya, v1 çekirdek);
  (b) **koddan sahne nesnesi** `scene.spawn_prop` zaten kit işlemi (`prop_instance_*`, görev içi) = modcu kodu. Editörsüz sahne
  yazımı **v1 dışı** (bkz. Bilerek yapılmayan); yükseklik haritası → arazi kodu üretimi Deney J-D2 sonucuna bağlı.
- J-K4 Kayıt: varlık adı → kimlik numarası `slots.lock` ailesine değil `assets.lock`'a (TOML, yalnız büyür, U13); kayda giren yalnız
  kimlik, dosya içeriği değil.
- J-K5 Çok dilli mod (eski "bekleyen havuz"): metinler `languages/<kod>/` dosyalarına, `quick_strings.lock` anahtarlarıyla; J6 sonrası kanıtlanır.

**Adımlar** (kaba: 3–4 oturum + 1 deney oturumu).
- J0 **Deney J-D1** (oyunda): elle `.brf` + `.dds` + `module.ini` `[resources]` ile Warband'ın Native'e eklenen bir mesh/doku/ses'i yükleme sırası ve
  adlandırma kuralı (kit klasörüne yazılmaz; staging'de). Sonuç `docs/KNOWLEDGE.md` [DENEY]. Test: kayıt `uw tries` kuyruğunda.
- J1 `crates/uw_cli/src/assets.rs` (yeni): `assets/` taraması, ad doğrulama (küçük harf `a-z0-9_`, çakışma = hata), `assets.lock`. Test:
  `crates/uw_cli/tests/assets_scan.rs` (çift ad, eksik dosya, yeniden sıralama numarayı oynatmaz = `slots_lock.rs` kalıbı).
- J2 `.brf` ad okuyucusu `crates/uw_emit` yanına (`brf_names.rs`): dosyadaki mesh adlarını listeler; `mesh.<ad>` kimlikleri üretir. Test: altın dosya
  (küçük örnek `.brf` fixture, telif yok, kendi ürettiğimiz).
- J3 Kayıt şemalarında varlık yolu alanları: `kit-meta/records/*.toml`'da `kind = "asset"` işaretli alanlar (mesh adı, ses dosyası, doku adı) `mesh.x`
  gibi UW ifadesini kabul eder, sayı/metin yazılırsa hata. Test: `crates/uw_core/tests/assets.rs` (`item … { mesh = mesh.kendi_kilicim }` derlenir, kitten
  gelen `mesh_xxx` adı da çalışır).
- J4 `sounds`/`music` tabloları dosyadan: `assets/sounds/*.wav|ogg`, `assets/music/*.ogg` → `new sound.x`/`new music.x` otomatik değil, **yalnız
  başvurulan** dosya kaydedilir (kullanılmayan atılır, K5 ile aynı kural). Test: kit derlemesi (`module_sounds.py`/`module_music.py` çıktısında satır).
- J5 Harita dosyası kopyası + `new scene.x` / `new party_template`'ten sahneye bağlama (`scenes` tablosu, I'nın `base: empty` yolu). Test: kit derlemesi + `uw_sim`
  değil (sahne oyunda), sınav J-3.
- J6 Çıktı klasörü: `uw build` varlıkları `Modules/<mod>/Resource|SceneObj|Sounds|Music`'e kopyalar; hash yoksa kopyalamaz (hız). Test:
  `crates/uw_cli/tests/build_assets.rs` (ikinci derleme dosya yazmaz).
- J7 Yükseklik haritası → arazi kodu (**yalnız J-D2 olumluysa**): `uw terrain png2code` küçük araç; olumsuzsa `[-]` ve "harita editörle, dosya yerleşir".

**Oyun sınavı** (E2/8 J-1 + eski J6; hepsi oyunda).
- J-1 Kendi modelli kılıç: `uw build` → Warband → Native yeni oyun → konsol/`reg` değil, **mağaza menüsü** (köyde "kılıcı al" seçeneği, A-3 değirmen kalıbı) →
  eşya envanterde kendi modelinle görünür; kaydet-yükle sonrası aynı.
- J-2 Kendi müziğin menüde: menü açılınca `music.kendi_muzigim` çalar, çıkınca durur; yükle → menü yine çalar.
- J-3 Kendi çizdiğin küçük harita: dosya klasöre konur, menü seçeneğiyle girilir; çıkış menüsü çalışır.

**Kayıt uyumu.** `assets.lock` (yeni, yalnız büyür; silinen dosya = uyarı "kilitte duruyor"). Varlık yeniden adlandırma = **KAYIT KIRAR**
uyarısı (E2/6 §2b yeniden adlandırma satırı); `uw rename` varlık adını da döner. S1 adımı: derle → kaydet → yeni mesh ekle → derle → yükle.

**Riskler.**
- Eşya kimliğine bağlı kayıt `.brf` sırasına bağlı olabilir → J-D1 + `assets.lock` testi.
- Kit `module_meshes`'in `.brf` adlarını sabit sırayla ister → J0 deneyi, sonuca göre `mesh` kimliği "listeye sona eklenir".
- Telifli dosya sızar (Native/TaleWorlds varlığı depoya) → `.gitignore` kuralı + `uw build` Native dosya hash'iyle uyarır; sınav varlıkları kendi ürettiğimiz küçük fixture.

**Bitti ölçüsü.** `cargo test -p uw_core -p uw_cli assets` yeşil; J-1/J-2/J-3 oyunda geçti; `assets.lock` testi; sınav x/N tabloya (`E2/8` J satırı).
**Bilerek yapılmayan.** 3B modelleme/doku çizimi (modcu Blender kullanır); editörsüz sahne nesnesi yerleştirme (`.sco` yazıcı) v1 dışı; `.brf` yazma/dönüştürme.

---

## K — std: UW ile yazılmış standart kütüphane (D9)
<!-- ilerleme: ağırlık=4.5 kapsam=v1 -->

**Amaç.** Herkesin yeniden yazdığı genel parçalar `std/*.uw` olarak UW'yle yazılır, derleyici onları adıyla tanımaz. Std, dilin kendi sınavıdır:
std'yi yazarken dilde eksik çıkan bir şey L'den önce kapanır.
**Neden şimdi.** B–J dilin bütün yapılarını ve varlık yolunu verdi; std ilk büyük kütüphane. **C ile ayrım:** `ui.bar`/`ui.text`'in Rust'tan
std'ye taşınması ve `STD` sabitinin dizin taramasına dönmesi C'ye çekildi (C: çatışma tablosu M5, E2/7 #1, #17); **K yalnız kalan bileşenleri ve `std/` dizin kuralını** yazar.
**Giriş koşulu.** C bitti (`std/ui.uw` içinde `fn bar(...)`, `STD` sabiti kalktı, `import std.ui` çalışıyor); H bitti (kancalar tam); J bitti
(ses/doku adı std'de kullanılabilir).

**Tasarım kararları.**
- K-K1 `std/` kuralı (E2/7 #17): `crates/uw_core/std/*.uw` **dizin taraması** (`include_dir`/`build.rs` ile gömülür; `lower/mod.rs:224` listesi yok). Std dosyası
  `import std.<ad>` ile gelir, otomatik içe alma yok; açık `prelude` dosyası (`std/prelude.uw`) isteğe bağlıdır ve **yalnız** `import` satırı (`pub` yok, DIL_V1 §9) taşır.
- K-K2 Derleyici std'yi tanımaz: Rust'ta `std` adı, `ui`, `cooldown`, `bar` kelimesi geçmez; sözleşme testi (O ölçüsü) "Rust'ta Native/mekanik adı = 0" + `tests/kit_vocab.rs`.
- K-K3 Modcu dosyası std'yi gölgeler: `features/ui.uw` aynı ad = projenin kendisi kazanır (bugünkü davranış korunur; uyarı "std.ui gölgelendi").
- K-K4 Yalnız-std listesi (E2/7): `cooldown, timer, bar, progress, label, button, list_view, table, slider, checkbox, anchor adları, sprint,
  stamina, stealth, teleport, heal, respawn, spawn_wave, cutscene, camera_pan, fade, quest_chain, reputation, lord, kingdom, camp, sort, shuffle,
  format_number, pad, split`. Ölçüt: tasarım kararı (varsayılan, eşik, düzen) taşıyorsa ya da kitte tek işlemi yoksa std/modcu. **K'nın kapsamı** bunların
  kütüphane/ekran/genel olanları (`list, text, time, ui`); `sprint, stealth, teleport, heal, respawn, spawn_wave, quest_chain, reputation, lord, kingdom, camp, cutscene`
  **modcu/örnek kodudur** (`examples/*/features`), std'ye girmez (Anayasa 2). Std'ye yalnız birden çok modun kullandığı **genel yapı** girer.
- K-K5 Kullanılmayan atılır; kitin kuramadığı yalnız çağrılırsa hata (bugünkü kural); std sürümü `std/VERSION` + CORE-v1 sürümüne bağlı (O1).

**Adımlar** (kaba: 4–5 oturum).
- [x] **K1** `std/list.uw`: `sort_asc`, `sort_desc`, `shuffle`, `shuffle_seeded`, `swap`, `fill`, `copy`, `count_eq`, `average`, `sum`, `max`, `min`, `contains`, `index_of`, `reverse` + birinci sınıf `fn` değerli üst-düzey fonksiyonlar (`apply`, `count_where`, `any_where`, `all_where`, `find_where`, `sum_by`) (saf UW, sıfır derleyici kelimesi; ayrıca `std/rand.uw` ve `std/curve.uw` otomatik keşifle eklendi). **Bitti (2026-12-16):** `crates/uw_core/tests/std_stdlib.rs` `uw_sim` VM kanıtı 5/5 yeşil.
- K2 `std/text.uw`: `format_number`, `pad_left/pad_right`, `split`, `join`, `lower`/`upper` (kitte yoksa yazılmaz, öneri hata). Test: altın test `crates/uw_core/tests/std_text.rs`;
  metin havuzu taşması (B metin modeli) sınır testi.
- [x] **K3** `std/time.uw`: `class Timer max 32` (`start_hours/start_days/elapsed_hours/remaining_hours/is_done/stop`), `fn cooldown(hours) -> Timer`, `cooldown_ready`, `deadline_hours/days`, `progress`, `mission_b_*` (saf UW, sıfır derleyici kelimesi). **Bitti (2026-12-16):** `crates/uw_core/tests/std_stdlib.rs` `uw_sim` VM kanıtı yeşil.
- K4 `std/ui.uw` kalan bileşenler (bar/text C'de bitti): `label`, `button`, `list_view`, `table`, `slider`, `checkbox`, `progress`, 9 çapa sabiti. Her biri iki UW satırlı ilkelden (`presentation`/overlay,
  `E1/08`) kurulur; "ham metin/Rust" dalı eklenmez. Gerekli genel Rust ilkeleri C'de bitmiş olmalı (HUD'a asılı overlay + canlı bağlı değer); eksikse **K0** adımı: eksik ilkel adı ve
  testi C'ye geri bildirilir, Rust'ta yeni "button" kelimesi eklenmez. Test: kit derlemesi `std_ui_components.uw` + `uw_sim` ekran bağlama.
- [x] **K5** `std/settings.uw`: kalıcı mod ayarları (`class ModOption max 64`, `make_toggle`, `make_slider`, `configure/set/get/toggle/increment/decrement/reset`, `uwstore` ile kayıtta kalır; sıfır derleyici kelimesi). **Bitti (2026-12-16):** `crates/uw_core/tests/std_stdlib.rs` `uw_sim` VM kanıtı yeşil.
- [x] **K6** Dizin taraması sözleşme testi: `crates/uw_core/tests/std_dir.rs` (yeni dosya `std/x.uw` bırak → `import std.x` çalışır, Rust'a dokunulmaz); Rust'ta `ui`/`std` dize sabiti yok (grep testi). **Bitti (2026-12-16, v0.4.0):** `crates/uw_core/build.rs` `std/*.uw` dizinini otomatik tarar (tarihî temp sırası korunur); `crates/uw_core/std/geo.uw` sıfır Rust dokunuşuyla keşfedildi (`tests/std_dir.rs` + `tests/std_geo.rs` `uw_sim` VM kanıtlı).
- K7 Eski 3 sınavı std'ye taşı: `examples/alex/features/*` içinde en uzun 3'ü (sıralama/sayı biçimi/cooldown kullanan) std ile **kısalır**; satır sayısı önce/sonra `uw coverage` yanında basılır.
- K8 Belge: `docs/kilavuz/UW_KILAVUZU.md` std bölümü; `docs/dil/CORE-v1` std sürümü.

**Oyun sınavı.** K-1 (E2/8): **Ayar ekranı** — köyde menü "Mod ayarları" → iki kaydırıcı + bir onay kutusu; değiştir, çık; kaydet-yükle sonrası değerler aynı. **Sıralı envanter tablosu**:
menü → "Envanter (fiyata göre)" → std `table` + `sort` ile liste, ilk satır en pahalı; satıra tıkla (ya da numpad) seçilir. Tuşlar `F5`/`F9` oyun kısayolunu **ezmez** (test: çakışma tablosu `docs/CHECKUP.md`).
**Kayıt uyumu.** Yeni `var`lar `slots.lock`'a girer (yalnız büyür). std'de alan ekleme eski kaydı bozmaz; alan **silme** uyarı. `settings.uw` kayıt sözleşmesi: `$uw_save_schema` (M2) yazılınca ayar sürümlü.
**Riskler.** (1) `uwstore` sütunu üstünde `sort` yavaş → Deney K-D1: 100 elemanda tick maliyeti (`uw_sim` sayar, oyunda ölçülür), >2 ms ise `sort` "her karede çağrılmaz" uyarısı. (2) Std'nin
bileşenleri Anayasa'yı delerse (varsayılan renk Rust'a kaçar) → `kit_vocab.rs` + "Rust'ta Native adı = 0" testi. (3) std sürümü kırıcı değişir → O1 dondurur, K5 sürüm alanı.
**Bitti ölçüsü.** `cargo test -p uw_core std_` yeşil; K-1 oyunda; eski sınavlardan 3'ü std'ye geçti ve satır sayısı kısaldı (sayılar `wc -l` çıktısıyla PROGRESS'e).
**Bilerek yapılmayan.** Mekanik std'si (sprint/stealth/quest_chain kütüphanesi: örnek kod, std değil); std paket yöneticisi (N4); Rust'ta bileşen.

---

## L — Araçlar: LSP, VS Code, `uw report`, LLM tanıtım dosyası
<!-- ilerleme: ağırlık=5.5 kapsam=v1 -->

**Amaç.** Yazarken tamamlama/hata/ipucu; oyunda hatayı bulmak; bir LLM'in UW'yi tek dosyadan öğrenmesi.
**Neden şimdi.** Dil K ile sabitlendi; araç dilin üstüne bir kez kurulur. **Önemli:** `uw build --debug`, `uw log`, hata biçimi (dosya:satır:sütun + öneri + "ne yapmalı") **A'nın ilk adımında** yapıldı (E2/5 §2.9, E1/12 A2/A4);
L onları **kullanır**, yeniden yapmaz. L'nin kendi işi: LSP, VS Code, `uw report`, `uw why`, `uw tried/tries`, LLM dosyası, akış şeması.
**Giriş koşulu.** K bitti; A'dan `uw log` ve `--debug`; E'den `native.lock`/olay–tablo eşlemesi (hover açıklaması için).

**Tasarım kararları.**
- L-K1 LSP sunucusu `crates/uw_lsp` (yeni, `tower-lsp`): `uw_core` ayrıştırıcı + `uw check` hata çekirdeği; ayrı hata yolu yok. Kod tamamlama kitten (`uw words --core` ile aynı kaynak, `kit-meta/easy`), okunur adlar `names.uw` (E2/7 #14).
- L-K2 `uw why <şey>` statik: "bu seçenek şu koşulla görünür, şu global'i Native şu girişinde atar" (E2/5 §2.9); koşul bir **dilin yan etkisiz ifadesi** (U1) olduğundan parçalar `--debug`'daki gibi listelenir.
- L-K3 `uw tried <ad> pass|fail "<not>"` → `docs/CHECKUP.md` kuyruğuna biçimli satır; `uw tries` bekleyen sınavları "tuş, nerede, ne görülmeli" ile basar (E2/5 §2.9; ROADMAP A5'in araç hâli). Kuyruk dosyası sahibinin elle yazdığı bölümü bozmaz (yalnız satır ekler; veri kaybı kuralı 1: test).
- L-K4 `uw report`: hata + ilgili kaynak + son `rgl_log` satırları + `slots.lock` özeti **tek metin**; LLM'e yapıştırılır. Kişisel yol temizlenir (public repo kuralı).
- L-K5 LLM tanıtım dosyası `docs/LLM.md` (ya da `uw llm` çıktısı): kapalı kelime listesi (U12) + 10 örnek + sık hata; **üretilir** (elle yazılmaz; liste `kit_vocab` testiyle aynı kaynaktan), sürümlenir.

**Adımlar** (kaba: 5–6 oturum).
- [x] **L1** `crates/uw_lsp`: `initialize`, `publishDiagnostics` (`uw check --json` yolu), kaydedince. Test: `crates/uw_lsp/tests/diag.rs` (hatalı dosya → beklenen aralık). **Bitti (2026-12-14):** `uw lsp` olarak `uw_cli` içinde (ayrı crate + tower-lsp yerine el yapımı stdio JSON-RPC; aynı çerçeveleme, sıfır yeni bağımlılık): didOpen/didSave tam `uw check --json`, didChange arabellek parse'ı; testler `lsp::tests` (çerçeveli senaryo) + gerçek binary duman koşusu. Kalan: L2 hover/tamamlama.
- [x] **L2** Tamamlama + hover: `town_6` → "Praven", diyalog satırı adı, `player.` yönleri, `kit-meta/aciklama` metni. Test: `tests/complete.rs` altın JSON. **Bitti (2026-12-14):** hover + tamamlama `uw lsp` ile indi (hover: `uw explain` metni; tamamlama: proje kelimeleri `words::collect` + çekirdek sözlük `uw words --core`, parça filtresi + tam aralık değiştirme; oyun adları çıplak, `kind.ad` ve yazılı kit biçimiyle — `party.town_6` detayı "oyun adı: Praven"). Kanıt: çerçeveli testler + gerçek binary dumanı (display./pla/party.town_ parçaları). 45x oldu.
- [x] **L3k** (2026-12-06) kit tuzak notu bütün hata yollarında (`build`, `check`, `log` opcode→işlem adı, VS Code hover "Kit tuzağı"); 51 tuzaktan 17'si bir ada bağlı.
- [x] **L3** Tanıma git (`textDocument/definition`), anahat (`textDocument/documentSymbol`) ve referanslar (`textDocument/references`) + "kit işleminin UW adı ne?" (`uw explain <ad>`). **Bitti (2026-12-16, v0.5.0):** `crates/uw_cli/src/lsp.rs` `definition`/`documentSymbol`/`references` eklendi (`lsp::tests` 11/11), UW Studio Monaco editörüne canlı tamamlama + `uw explain` hover + `Ctrl+Shift+O` anahat + `F12`/`Ctrl+Tık` tanıma gitme bağlandı.
- [ ] **L4** *(Denetim 2026-12-18: sürüm uyuşmazlığı kapandı — eklenti `0.3.1`, README sürüm yazmıyor; `uw install-editor` ve paketli istemci kanıtlı — `crates/uw_cli/tests/install_editor.rs` paketlenen VSIX'te `extension/vendor/languageclient.js` istemcisini, `extension.js` yedeğini ve eski `.vsix`lerin paketlenmemesini denetliyor; VS Code LSP istemcisi `c64201ea`, paketli istemci + `editors/vscode/build-vendor.mjs` + `THIRD_PARTY_NOTICES.md` + Check/Fix imports/Build komutları `2e8ce7bf`, testler `editors/vscode/test/{commands,vendor,lsp}.test.js` ve `package.json` `0.3.1`. Kalan: elle vsix sınavı — CHECKUP "L4 VS Code eklentisi".)* `editors/vscode`: renklendirme (mevcut) + LSP istemcisi; **belge/kod uyuşmazlığı kapanır** (README `0.1.0` diyor, vsix `0.2.0`: E1/12 A3); `pack.py` → CI'ya bağlı olmayan tek komut `uw install-editor`. Test: vsix kurulumu elle (L7 sınavı).
- [x] **L5** *(Denetim 2026-12-18: `uw why`/`uw tries`/`uw tried` komutları `main.rs`'te; testler `tests/why_cmd.rs`, `tests/tried_write.rs`.)* `uw why` (L-K2) + `uw tried/tries` (L-K3). Test: `crates/uw_cli/tests/why.rs`, `tests/tries.rs` (CHECKUP kopyasında; asıl dosyaya yazma testi `tempdir`).
- [x] **L6** `uw report` + `docs/LLM.md` üretici (`uw llm`). Test: `report_no_personal_paths.rs` (çıktıda kişisel ev yolu — örn. kullanıcı profili altında mutlak yol — yok). **Bitti (2026-12-11):** `uw report` + `uw llm` komutları (no-personal-paths testiyle), `docs/LLM.md` üretildi.
- [x] **L7** `uw graph` yeni dile bağlanır (eski L6): modun + Native'in menü/diyalog/betik grafiği; `ulaşılamayan aşama` bulucu (hikâye grafiği) buraya. Test: `uw graph --json` altın (`flow_json.rs`). **Bitti (2026-12-11):** `uw graph --project` çekirdek projeyi indirip akışı çizer, ulaşılamayanlar işaretli; Native yolu aynen duruyor.
- [x] **L8** Oyun içi hata ayıklama yardımcıları (`std/debug.uw`, saf UW, sıfır derleyici kelimesi): 16 kalıcı sayaç (`counter_inc/get/reset`), `assert_eq`, `assert_true`, `summary`. **Bitti (2026-12-16):** `crates/uw_core/tests/std_stdlib.rs` `uw_sim` VM kanıtı yeşil.
- [ ] **L9** **LLM ölçümü:** `docs/LLM.md` ile üç model (Claude, ChatGPT, Antigravity/Gemini) aynı üç görevde (A-1 Alex benzeri, A-3 değirmen, D-1 veda) derlenen kod üretir mi; sonuç `uw tried`.

**Oyun sınavı.** L-1 (E2/8): sahibi editörle, belgeye bakmadan yeni bir sınav yazar (kendi seçtiği); `uw build` → oyunda çalışır. L-2: `--debug` ile "seçenek neden görünmüyor" tek satırda
(A-3 değirmen, mesaj oyunda görünür); `uw log` aynı hatayı dosya:satırla verir. **Kayıt uyumu:** L yeni `.lock` yaratmaz; `uw tried` CHECKUP dışında dosya yazmaz. S1 adımı yok (araç).
**Riskler.** (1) LSP `uw_core` iç kararlılığına bağlı → hata çekirdeği tek yol; (2) `tower-lsp` bağımlılığı (derleme süresi) → ayrı crate, `cargo build -p uw_cli` etkilenmez; (3) LLM ölçümü modele bağlı, tekrarlanamaz → 3 deneme/ort., sonuç tarihli.
**Bitti ölçüsü.** `cargo test -p uw_lsp -p uw_cli` yeşil; L-1 sahibi geçti; L9 oranları kayıtlı (hedef: derlenen çıktı ≥ 2/3 görev × 3 model; sayı kayıttan, tahmin değil).
**Bilerek yapılmayan.** Kendi editör (UW Studio/TurboUW → v1 sonrası); canlı menü önizlemesi; çok dilli hata metni (yalnız `uw explain E… --tr`).

---

## M — Sağlamlık: kayıt uyumu tam, `.lock` ailesi, tick maliyeti, belirlenimcilik, bulanık test
<!-- ilerleme: ağırlık=5.5 kapsam=v1 -->

**Amaç.** Büyük mod UW'de yazılınca da derleme hızlı, oyun akıcı, eski kayıt açılır; kırıcı değişiklik **söylenir**.
**Neden şimdi.** Dil donmadan (O1) önce sözleşmeler sınanır; her durakta S1 gerileme adımı (derle-değiştir-yükle) zaten var, M uzun sürüm sıçramasına ve 200 ajana kalır.
**Giriş koşulu.** L bitti; D bitti (`flows.lock`), E bitti (`native.lock`), A0 bitti (`slot_bases`).
**Sözleşme (E2/6 §2b, U13).** (S) tek sürümde kayıt bozulmaz (çakışma = hata); (E) eski kayıt yeni sürümde **söylenir**, engellemez: her derleme "kayıt etkisi" raporu; kırıcı değişiklik `KAYIT KIRAR`, `uw build --save-break-ok` olmadan kurulmaz.

**Tasarım kararları.**
- M-K1 `.lock` ailesi: `slots.lock`, `variables.lock`, `quick_strings.lock` (bugün) + `flows.lock` (D), `native.lock` (E), `assets.lock` (J), `slots.lock` kuşakları, `uwstore.lock` (U9 sütun düzeni; A0/C'de doğar), `triggers.lock` (**yalnız Deney M-D1 "basit tetik sırası kayıtta mı" olumluysa**; olumsuzsa yok). Hepsi TOML, yalnız büyür, `.lock` yoksa ama önceki derleme varsa hata, git'ten geri getirme önerisi.
- M-K2 Kayıt etkisi tablosu = E2/6 §2b'nin 16 satırı; her satır bir **altın test** (`crates/uw_cli/tests/save_effect.rs`, tablo sürücülü).
- M-K3 `$uw_save_schema` global'i (kilitli, `game_start`'ta yazılır, kitten `$bug_fix_version` deyimiyle birlikte): kayıt hangi kilit sürümünden → `migrate to N { }` (**M-D2'ye bağlı**: kayıtta sürüm görünüyorsa kelime listesine girer U12 + meclis; görünmüyorsa `migrate` yok, `KAYIT KIRAR` raporu yeter — E3/6 sorgu).
- M-K4 Belirlenimcilik: aynı girdi → **bayt aynı** çıktı (iki derleme `cmp`); `HashMap` sırası/zaman damgası/mutlak yol çıktıya sızmaz.
- M-K5 Tick maliyeti (eski D2): her zamanlı kod için çağrı-başı işlem sayısı derleme raporunda (`uw build` "tick: ≈N işlem/kare" statik üst sınır), `uw_sim` ölçer, oyunda `uw log --tick` ölçü ile karşılaştırılır; pahalı döngü uyarısı (`while … max N` büyük).
- M-K6 Bulanık test: ayrıştırıcı + `.lock` okuyucu + `uw_sim` için `proptest`/`cargo fuzz` (çalışma süresi sınırlı); çökme/panik = hata.

**Adımlar** (kaba: 5–6 oturum).
- M1 `save_effect.rs`: tablonun 16 satırı (alan ekle/sil/yeniden adlandır, liste büyüt/küçült, tür değişimi, `class` alanı, kayıt sil/sırala, `override`, `wait` gövdesi, kit tohumu, `.lock` silinmesi, troop tabanı). Test = kendisi; eksik satır `uw rename` önerir.
- M2 `$uw_save_schema` yazımı (`lower/` içinde `game_start` zinciri; ham kit gereği `bug_fix_version`) + S1 deneyi oyunda: derle → kaydet → alan+liste+kayıt+`wait` ekle → derle → yükle. Sonuç KNOWLEDGE [DENEY]. (M-D2)
- M3 `merge_variables` testi (E1/10 (c)4 eksikti): kit tohumu değişince `variables.lock` kayması **hata**; test `crates/uw_core/tests/merge_variables.rs`.
- M4 Kayıt etkisi raporu + `--save-break-ok` (`crates/uw_cli/src/build.rs`): her derleme sonu 3 satır; `install` engeli. Test: altın çıktı.
- M5 Belirlenimcilik testi: `cargo test -p uw_cli deterministic_build` (iki derleme `cmp -s`); çıktı klasöründe mutlak yol grep = 0.
- M6 Tick raporu (M-K5): `crates/uw_core/src/lower/` içinde çağrı grafiği maliyeti; `uw build` satırı; `uw_sim` işlem sayacı. Test: `uw_sim` senaryosu (`tick_budget.toml`).
- M7 Bulanık test: `crates/uw_core/fuzz/` hedefleri (`parse`, `lock_toml`); CI kapısı değil, `cargo test --features fuzz-smoke` 10 sn.
- M8 Ölçek: derlemden 3 gerçek sistem (MADEN M3 çevirisi: ör. bir ticaret, bir lord, bir görev sistemi) tek projede; derleme süresi `uw build --time` ile kaydedilir (sayı komuttan).
- M9 `migrate` (**yalnız M-D2 olumlu**): `migrate to N { }` ayrıştırıcı + `$uw_save_schema` karşılaştırması + `uw_sim` göç senaryosu; olumsuzsa `[-]`.

**Oyun sınavı** (E2/8 M-1). M-1a: v(A) sürümünde kaydedilen oyun (A-2 yarış listesi + A-3 değirmen günü) v(şimdi) sürümünde açılır, listeler ve değirmen aynı. M-1b: büyük savaş (200 ajan, bütün sınavlar açık) kare hızı `uw log --tick`
ile kayıtlı; eşik **ölçüye göre** konur (varsayılan 30 FPS altı = hata; sayıyı deney belirler, uydurulmaz). M-1c: `.lock` bilerek silinince derleme hata verir.
**Kayıt uyumu.** M durağın kendisidir: bütün `.lock` dosyaları için "yalnız büyüdü mü" testi `tests/lock_growth.rs` (önceki sürümün `.lock`'u fixture; yeni derleme ile `diff` yalnız satır eklemeli).
**Riskler.** M-D1 (basit tetik sırası kayıtta mı → `triggers.lock` gerek mi), M-D2 (kayıtta sürüm okunur mu → `migrate`), M-D3 (200 ajanda tick eşiği), M-D4 (`uwstore` sütun büyütmesi eski kayıtta güvenli mi, risk R9 ile). Her biri oyunda tek deney, adı sonuçla birlikte KNOWLEDGE'a.
**Bitti ölçüsü.** `cargo test --workspace` yeşil, `save_effect` 16/16, `deterministic_build` geçer; M-1a/b/c oyunda; derleme süresi kayıtlı.
**Bilerek yapılmayan.** Native'in eski sürümlerinin kayıt dosyalarıyla uyum; saniye başına ayrıntılı profil (yalnız statik üst sınır + ölçüm); çok oyunculu.

---

## N — Pilot mod ve öğretim
<!-- ilerleme: ağırlık=4.5 kapsam=v1 -->

**Amaç.** Sahibinin kendi hikâyesinin dilimi UW ile yazılır (VISION his ölçüsü); öğretim gösterimli; paket paylaşımı.
**Neden şimdi.** M ile sözleşmeler sağlam; dili donduran O'dan önce gerçek bir kullanıcı (sahibi + dışarıdan biri) onu sınar. Eksik çıkan her şey O'dan önce kapanır.
**Giriş koşulu.** M bitti (kayıt güvenilir); L bitti (editör + LLM dosyası); sahibinin pilot hikâyesinin yazılı özeti (VISION'dan).

**Tasarım kararları.**
- N-K1 Pilot dilim: köy → oduncu genç → avcı baba → kraliyet muhafızları → **babayla veda** (diyalog + kamera + `wait`), **tek `main.uw` + ≤ 5 özellik dosyası**; sahibi kendisi yazar, Claude yalnız yardım eder; kaç satır, kaç hata, kaç `uw why`/`uw log` çağrısı **sayılır** (his ölçüsü sayıya dökülür).
- N-K2 Her yeni kavram için çalışan örnek + ekran görüntüsü (video/gösterim: sahibi görsel öğrenir): `docs/ogretici/*` (HARITA'ya eklenir) — **tek örnek = tek `.uw` + beklenen oyun görüntüsü + tek komut**.
- N-K3 Örnek modlar: `examples/` altı "aç, çalıştır, kodu oku" (Alex + sınav galerisi); her örnek `cargo test` altında derlenir (`tests/examples_build.rs`).
- N-K4 Paket paylaşımı (eski N4): `import` zinciri (U2) + `uw.toml` içinde `[deps] ad = { git = "…", rev = "…" }`; `rev` zorunlu (tekrarlanabilir). Kelime yok (`extern`/`package` kapalı listeye girmez; Deney N-D1: manifest yetmezse küçük meclis).
- N-K5 Öğretim gösterisinin doğruluğu: ekran görüntüleri `uw tried` ile üretilmiş sınavlardan; kimliksiz/kişisel bilgi taraması.

**Adımlar** (kaba: 4–5 oturum + sahibi süresi).
- N1 Pilot hikâye taslağı (sahibi + Claude: diyalog/kamera/bekleme listesi); `examples/pilot/` iskeleti `uw new` ile. Test: `uw check examples/pilot` yeşil.
- N2 Pilot yazımı (sahibi): her hata/eksik **sınıflandırılır** (dilde eksik/araçta eksik/öğretimde eksik) `docs/CHECKUP.md`'ye; dilde eksik ise O'dan önce kapanır (öncelik 1).
- N3 `examples/pilot` oyunda: tam akış, kaydet-yükle (veda ortasında kaydet → "baştan oynar", M1-wait §8).
- N4 `docs/ogretici/` 8 kavram (menü, diyalog, `when`, `wait`, `class`, `override`, std, varlık): her biri çalışan örnek + görüntü; `tests/tutorials_build.rs` derler.
- N5 Paket: `uw.toml` `[deps]` çözümü (`crates/uw_cli/src/deps.rs`, git klonu `--rev`); Test: yerel git fixture, sürüm sabitleme, `rev` yoksa hata. Kütüphane dosyası olay dinlemez (U2) kuralı pakette de geçerli.
- N6 **Dış kullanıcı sınavı:** öğreticiyi bir arkadaşa/LLM'e ver; 1 saatte bir sınav yazılır mı. Ölçü: derlenen sınav sayısı, takıldığı yer (`uw report` paketleri).

**Oyun sınavı** (E2/8 N-1): pilot dilim sırayla: köy ekranı → oduncu genç konuşur → avcı baba (yaya/ok) → kraliyet muhafızları geliş → veda sahnesi (kamera döner, baba konuşur, seçim, yay) → kaydet-yükle (veda ortası: baştan oynar). N-2: dış kişi 1 saatte sınav yazdı mı (evet/hayır + takıldığı yer).
**Kayıt uyumu.** Pilot kendi `slots.lock`'ını taşır; paket bağımlılığı eklenince `.lock`'a **paket sürümü** satırı (çözülen `rev`). S1 adımı: pilot kaydını alıp bir `var` ekleyerek yeniden derle, aç.
**Riskler.** Sahibi yazarken kelimeyi hatırlayamaz → N-K1 sayım, L (LSP) ölçüsü; `rev` sabitleme ve paket çakışması (iki paket aynı `new troop.x`) → `import` hata "ad iki dosyada"; öğretici zamanla eskir → `tests/tutorials_build.rs` onu CI'da yakalar. Deney N-D1: manifest paket için yeterli mi.
**Bitti ölçüsü.** N-1 oyunda; N-2 sonucu kayıtlı; `cargo test -p uw_cli tutorials examples` yeşil; dilde-eksik bulguları kapalı.
**Bilerek yapılmayan.** Paket deposu/merkezî mağaza; çok oyunculu; sahibinin hikâyesinin tamamı (yalnız dilim).

---

## O — v1 kapısı: dilin donması
<!-- ilerleme: ağırlık=3 kapsam=v1 -->

**MS eşitlik kapısı (sahibi, 2026-12-05: "v1 bitince editörü açıp istediğim modu yapamazsam emeğim boşa gider").** v1, aşağıdakilerin
hepsi geçmeden ilan edilemez; her durak sonu taramasında `uw coverage` çalıştırılır ve "MS eşitliği %" PROGRESS kaydına yazılır.
- [ ] **O0.1 Motorun tamamı yazılabilir.** `uw coverage`: kitin 1.060 işleminin, 45 `ti_*` + 49 `game_*` kancasının ve 27 tablonun her biri UW'den (kolay katman ya da ham kaçış kapısıyla) yazılabilir; eksik = 0. Test: `crates/uw_cli/tests/coverage.rs` %100 eşiği.
- [~] **O0.2 Gerçek modlar UW ile yazılır.** 17 açık kaynak moddan en az 3'ünün (biri Diplomacy) temsilî sistemleri (menü + slot + tetik + sunum + diyalog) UW'de yeniden yazılır, kit derlemesi aynı davranışı verir, UW satırı MS satırından az. Test: `examples/parite_*` kit derleme testleri. *(2026-12-16: 3/3 parite dilimi tamamlandı — `examples/parite_1` Diplomacy [oran ~0,58], `examples/parite_2` Freelancer [oran ~0,30], `examples/parite_3` Floris/Bannerpage [oran ~0,28]; `crates/uw_core/tests/parity_suite.rs` 3/3 indirme + `uw_sim` VM davranış kanıtı yeşil; oyunda kit-derleme turu CHECKUP'ta.)*
- [ ] **O0.3 Sıfırdan tam dönüşüm.** `base: empty` ile 27 tablonun hepsini tanımlayan küçük bir mod derlenir ve oyunda açılır (I durağı sonucu). Test: kit derlemesi + CHECKUP oyun denemesi.
- [ ] **O0.4 Editörde yazılır.** VS Code ve Zed dil paketi: renklendirme, hata satırı, tamamlama, `uw explain`; sahibi editörü açıp tek başına yeni bir mod yazar (CHECKUP oyun sınavı). Test: `crates/uw_cli/tests/vscode_grammar.rs` + Zed eşi.
- [ ] **O0.5 Kaçış kapısı her yerde.** Kolay katmanın yetmediği her yerde modcu dilden çıkmadan ham işlem bloğu yazabilir; MS'de yazılıp UW'de yazılamayan bilinen tek örnek kalmaz (MADEN boşluk listesi boş). Test: golden `raw_escape_*`.


**Amaç.** Dili dondur (`docs/meclis/v2/DIL_V1.md` → **CORE-v1**), ölçüleri tabloya yaz, yayınla, `finalForm`'u yenile.
**Neden şimdi.** Tüm yapı, std, araç, kayıt, pilot sınandı; dondurma önce değil sonra olur (pilot dilde eksik buldu mu O1 bekler). **Kapıdan önce hiçbir dil kelimesi eklenmez.**
**Giriş koşulu.** N bitti; açık dilde-eksik bulgu yok; son deney turu için sahibi hazır.

**Tasarım kararları.**
- O-K1 Dondurma = gramer (`DIL_V1.md` EBNF) + anlam + **kapalı kelime listesi (U12, DIL_V1 §2: 54 kelime + 6 birim)** + sürüm numarası `1.0.0` + değişiklik kuralı (geri uyum: yeni kelime = minör, kaldırma = majör; std ayrı sürüm).
- O-K2 **Kapı ölçüleri** (hepsi komut çıktısı):

| Ölçü | Komut | v1 eşiği |
|---|---|---|
| Rust'ta Native adı | `cargo test -p uw_core native_names` (kaynakta `module_*` adı/Native kimliği tarar) | **0** |
| UW ataması Native aralığında | `cargo test -p uw_core slot_native_range` (A0) | **0** |
| Kapalı kelime listesi | `cargo test -p uw_core kit_vocab` | lex/parse = liste |
| `uw coverage` — **adlandırılan** (kitte adı olan işlem) | `uw coverage --all --json` | 1060/1060 (yazılamayana neden belgeli) |
| **indirilen** (UW'den kitle derlenen) | `uw coverage` | tüm yazılabilir işlemler derlenir |
| **altın kanıtlı** (altın test ya da `uw_sim`) | `uw coverage --golden` | rakam raporda; hedef ≥ 900/1060 (%85; üst tabloyla aynı) |
| **oyunda kanıtlı** (sınavda geçen) | `uw tries --done` | rakam raporda; bütün sınavların kullandığı işlemler; kalanı "kanıtsız" olarak **dürüst** yazılır |

  Dört rakam ayrı ayrı yazılır (adlandırılan ≥ indirilen ≥ altın ≥ oyunda); karıştırılmaz (E2/7 §2C). Rakamları **ezberden değil**, komuttan.
- O-K3 Sınav rakamı: `E2/8` tablosu ≈50 sınav; bölen = gerçek sayı (komut: `uw tries`), x/N.
- O-K4 Yayın: sürüm ikilisi, README, kurulum (`uw new` her şeyi bağlar), lisans, kişisel bilgi/yol taraması (`.gitignore`, `uw report` paketi dâhil).

**Adımlar** (kaba: 3 oturum + sahibi süresi).
- O1 `DIL_V1.md` → `docs/dil/CORE-v1.md` (gramer + anlam; `CORE-v0.md` arşive `git mv`; HARITA satırı aynı commit). Test: `tests/kit_vocab.rs` listeyi CORE-v1'deki tabloyla karşılaştırır.
- O2 Ölçü komutları: `uw coverage` dört rakamı basar (`crates/uw_cli/src/coverage.rs` genişler), `native_names` + `slot_native_range` testleri; hepsi yeşil. Test: kendisi.
- O3 Son büyük tarama: **bütün sınavlar tek deney turunda** (`uw tries` sırayla, sahibi oynar); bulgu = küçük o an, büyük = v1.0.x.
- O4 Yayın: `uw --version 1.0.0`, README (1 satır → MS görselleri), kurulum betiği, lisans, `cargo test --workspace` + `cargo clippy` uyarı sayısı, kişisel bilgi taraması.
- O5 `finalForm` sözleşmesi sahibinin onayıyla yenilenir (`.evrim/config.json`); VISION bitiş çizgisi işaretlenir; `KARAR: BITTI` yalnız ölçüler tabloya yazıldıktan sonra.

**Oyun sınavı.** O-1 (E2/8): tam tur — gerileme seti (A-1, A-2, A-3, C-1, D-1) + her durağın kendi sınavı tek turda; hepsi geçmeli; geçmeyenin kökü derleyicide aranır.
**Kayıt uyumu.** v1.0.0 `.lock` biçimi **dondurulur** (sürüm satırı `format = 1`); sonraki sürüm yalnız ekler. S1 adımı: v1.0.0 derlemesinin kaydı v1.0.1 ile açılır (M ile aynı fixture).
**Riskler.** Dondurmadan sonra bulunan tasarım hatası → minör sürümde kaldırma yok, `deprecated` uyarısı; ölçü rakamı şişirilir → dört rakam ayrı + komut çıktısı; sınav sayısı bölen kayar → `uw tries` tek kaynak.
**Bitti ölçüsü.** O2 komutları eşiği geçer; O-1 tam tur geçer; CORE-v1 yayınlanır; `cargo test --workspace` yeşil; `finalForm` yenilenir.
**Bilerek yapılmayan.** Multiplayer; WSE2 çekirdekte; kitin `process_*.py` yeniden yazımı; Native girdisi silme/mezar taşı; var olan modu toptan çevirip dağıtma.


## P — Kör sınav: Light & Darkness Chapter I (mühürlü v1 ile)
<!-- ilerleme: ağırlık=3 kapsam=v1 -->

**Amaç (sahibi, 2026-11-30).** "Dilimiz yetiyor mu?" sorusunun son cevabı: O'da donan v1 **kısa süre mühürlenir** ve bir
yapay zekâ, *Light & Darkness: Heroes of Calradia* Chapter I'i **birebir** (aynı davranış) UW ile yeniden yapmaya çalışır.
**Girdi (yalnız bunlar).** Yerel anlatı atlası `_yerel/stres-testi/ligh and darkness bastan sona tum hikaye/`
(depoya girmez: `README.md` → `RAPOR.md`, kronoloji, dallanmalar, 13 sahne kartı, karakterler, mekânlar, belirsizlikler);
dil için yalnız `docs/dil/CORE-v1.md`, `docs/guide.md`, std ve kit verisi (`kit-meta/`). Eski mekanik envanteri
(`light-and-darkness-report/`) S1'in girdisiydi; P'de kullanılmaz.
**Kurallar.** (1) Sınav süresince derleyiciye ve dil belgelerine **dokunulmaz**; bulunan eksik yamalanmaz, yazılır.
(2) Kör: sınavı yapan, derleyicinin kaynak kodunu ve S1/S2 çalışmalarını okumaz; dili belgelerinden öğrenir.
(3) Kit adları uydurulmaz. (4) Atlasın belirsiz bıraktığı yerde (`08_BELIRSIZLIKLAR.md`) tek seçim yapılır ve yazılır.
**Ölçü.** `09_KOR_SINAV_KONTROLU.md` maddeleri tek tek: *yapıldı / kısmen (neden) / dil yetmedi (hangi yapı) / motor
sınırı (kit kanıtı) / atlas yetersiz*; oyunda sahibi denetler. Sonuç sayısı komut ya da tablodan, x/N.
**Genişleme (sahibi, 2026-11-30).** L&D ilk sınavdır; ardından **birden çok mod** seçilir, araştırılır ve her biri ayrı bir
ucuz ajana (Sonnet/DeepSeek) verilir. Ajanlar yalnız `.uw` yazar (derleyici mühürlü), boşluk listesi tutar. Ağır model gerekmez.
**Sonrası.** Bütün boşluk listeleri Q'ya gider; P'de hiçbir şey yamalanmaz.

## Q — Büyük meclis: kök nedenler (yama yok)
<!-- ilerleme: ağırlık=1.5 kapsam=v1 -->

**Amaç (sahibi).** P'nin bulduğu eksiklere tek tek yama yapılmaz. Meclis boşlukları kümeler, **ortak kökü** bulur, çözümü
genel dil kurallarına (Anayasa: özellik deposu değil saf dil) bağlı tasarlar; tek mekaniğe kelime eklemek reddedilir.
**Çıktı.** DIL_V1'e meclis kararıyla işlenen değişiklik listesi + uygulama sırası; sonra derleyicide yapılır ve P'nin
geçemeyen maddeleri yeniden koşulur. **Ölçü:** her boşluk satırı bir kök karara bağlanmış ya da "motor sınırı" (kit kanıtı).

## R — Kalıcı mühür ve Codex (v1'in bitişi)
<!-- ilerleme: ağırlık=1.5 kapsam=v1 -->

**Mühür.** Dil yapısı (gramer + anlam + kapalı kelime listesi) kalıcı mühürlenir. Yalnız optimizasyon ve yapıyı değiştirmeyen
kolaylaştırıcılar eklenebilir.
**Codex (sahibi).** Onlarca ajan dili derinlemesine inceler; yüzlerce sayfalık, ekran görüntüsü ve görsellerle desteklenmiş
öğrenme kaynağı yazılır ("dili nereden öğreneceğim?" cevabı). Her örnek derlenir; her görsel gerçek oyundan.
**Bitti ölçüsü.** Sağlam derleyici + Codex = **UW v1 kararlı sürüm**. Sonra **v2 = TurboUW** (saf Rust, milisaniyelerde
derleme, Python yok): `docs/bilgi/VIZYON_YOL_HARITASI_V2.md`.

---

## Kalıcı hat: MADEN (17 açık kaynak mod)

Her durağın tarama adımı 6 bu hattan beslenir: M1 [x] derlem envanteri · M2 sistem okuması (durak başına ihtiyaç olan
sistemler, Claude, küçük dilimler) · M3 UW'ye çeviri (durak sınavlarının derlem eşi) · M4 derlenmiş dosya sınavı (F) ·
M5 motor gerçekleri veritabanı (`kit-meta/engine-facts.toml`, [DENEY] sonuçlarıyla) · M6 her tasarım sorusunda önce
derlemde ara. Mod kodu kopyalanmaz, yalnız davranış incelenir.

## Bekleyen havuz (durak sonu taramasında yerleştirilir)

- **[ÖNCELİKLİ ADAY] Gözlü test: yapay zekâ oyunu kendisi çalıştırıp sınar (sahibi, 2026-12-05; gerçekçi, üç katman).** Sahibi her zaman
  oyun deneyi yapamıyor. (1) **`uw_sim`** (B0.7): üretilen işlemleri oyunsuz yürüten benzetici; mantık hatalarının çoğu oyuna gerek
  kalmadan yakalanır. (2) **Oyun içi test koşucusu:** `uw test --game` modu, oyun açılınca test menüsünü kendiliğinden başlatıp her
  sınavın sonucunu motor günlüğüne (`rgl_log.txt`) yazar; ajan günlüğü okur. Araştır: Warband komut satırı/otomatik başlatma,
  `mb_warband_dedicated.exe` (görüntüsüz sunucu, çok oyunculu görevler), WSE gibi motor eklentilerinin 1.174 desteği ve dosyaya
  yazma işlemleri, 17 moddaki test/hata ayıklama kalıpları (MADEN). (3) **Ekran görüntüsü:** bilgisayar kontrolü aracıyla oyunu
  açıp ekranı görerek görsel sınav (sunum, menü). Önce (1) ve (2): ucuz ve tekrarlanabilir. İlk adım tek oturumluk araştırma.

- "1 satır → MS" görselleri (README; `uw explain-build`?) → L adayı.
- UW Studio / TurboUW (kendi editör, canlı menü önizlemesi) → v1 sonrası; L2 VS Code ile yetinilir.
- Hikâye grafiği (ulaşılamayan aşamayı bulur) → L ile.
- Esnek adlar ölçüsü (atlas adlarının kaçı türler arasında çakışıyor; öneksiz ad) → B ya da F.
- Modun çok dilli olması (çeviri dosyaları) → J ya da N.
- Modun yüzü (sahibi, 2026-11-30): launcher resmi (`main.bmp`), yükleme ekranı ve ana menü arka planı (`Textures/loadscreen.dds`, `main_menu_nord.dds` aynı adla), ana menü yazıları (`languages/*/ui.csv`), `module.ini` anahtarları; modcu `main.uw`/`uw.toml`'da dosya yolunu yazar, `uw build` kopyalar. Ana menüden düğme kaldırma/taşıma: önce motor sınırı mı diye deney → J.
- Kalıtım, arayüz, genel türler (generics), kapanış (closure): v1 dışı; derlemde ihtiyaç görülmedi (DIL_V1 §8).
- Serbest bırakılmış `class` örneği için kuşak sütunu (`_gen`): yalnız S1 + C-3 bayat tutamaç gösterirse (M4 §6).

- **2026-11-30 beyin fırtınası (sahibi + Claude; karar değil, ilgili durağın açılış taramasında tartılır):**
  - P ajan protokolü: düşünerek yazılan günlük (VISION 7) + her boşluk için **en küçük örnek `.uw`** (5-10 satır) + kaç derleme
    denemesi, hangi hatada takıldı; ucuz ajanın takıldığı yer = dil mi, hata mesajı mı, belge mi (üçü ayrı sayılır).
  - P iki test türü: *anlatıdan yazma* (L&D gibi: dil yetiyor mu) ve *kaynaktan çevirme* (17 açık kaynak mod: Module System
    kodu UW'ye; iki derleme davranışça karşılaştırılır). Modlar farklı alanlardan: diplomasi/dünya, savaş/AI, ağır arayüz,
    hikâye/diyalog, tam dönüşüm.
  - Q ölçüsü: bir çözüm en az 3 ayrı boşluğu kapatmıyorsa yama sayılır. Kırmızı takım: "dil mi eksik, belge mi?"; belge
    eksiği Codex'e gider, dile değil.
  - R mühür: Rust "edition" modeli (v1 donar; uzak gelecekte gerekirse açıkça seçilen yeni edisyon, eski kod hiç bozulmaz).
  - Codex: her kod örneği testte derlenir; her görsel gerçek oyundan (oyunu açıp ekran görüntüsü alan otomasyon gerekir:
    altyapı araştırması); başvuru bölümü `kit-meta/anlam/` verisinden otomatik üretilir; kanıtlar `py/anlam_check.py`
    kalıbıyla betik + bağımsız yapay zekâ ile denetlenir; Türkçe + İngilizce. Ayrıca bakımcı kitabı (derleyici nasıl işler).
  - Kurulum: Python 2.7'nin resmi "gömülebilir zip"i yok; adaylar (a) resmi kurulum dosyasını kullanıcının makinesinde yönetici
    olmadan açma, (b) taşınabilir PyPy 2.7; ikisi de kitle denenmeli. Module System: resmi bağlantıdan indirme + sağlama
    toplamı. TurboUW gelince Python tamamen kalkar; kit verisi yine gerekebilir.
  - Olmazsa olmaz adayları: hata mesajı kalitesi ölçülü bir durak; oyun içi hata ayıklama (değer izleme); kayıt uyumu
    (mod güncellenince oyuncunun kaydı bozulmaz; M); GitHub CI + sürüm yayını; UW ile yazılmış, yayımlanmış bir **amiral
    gemisi mod** (en büyük kanıt; N pilotunun büyümüşü); modların çok dilli olması; bakımın sahibine bağımlı kalmaması;
    TurboUW sonrası tarayıcıda dene (WebAssembly oyun alanı).

## Yapılmayacaklar

- Var olan bir modu toptan UW'ye çevirip dağıtmak (modlar yalnız incelenir, sınav olarak kullanılır).
- Native'in eski sürümlerinin kayıt dosyalarıyla uyum (UW projesinin kendi kayıt uyumu `.lock` ailesiyle korunur).
- Multiplayer (sahibinin kararı; fork'a açık).
- WSE2 çekirdekte (ileride isteğe bağlı hedef profili).
- Kitin `process_*.py` dosyalarını yeniden yazmak.
- Native kaydını listeden silmek / mezar taşı (kimlik = sıra; kapatma `override … when false`).
- Mekaniğe özgü kelime (`sprint`, `stealth`, `cooldown`, `teleport`…) derleyicide; mekanikler modcunun ya da std'nin UW kodudur.
- Uydurma motor olayı (`on load`, `on save`, genel `on mission_end`): kitte yoksa dilde yok.
- Aynı iş için ikinci sözdizimi (eski kısa yazımlar `menu`/`talk`/`screen`/`extend` geri gelmez).
