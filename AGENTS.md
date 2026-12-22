# Yapay zekâ ajanları için rehber

universal_warband (UW): Mount & Blade: Warband 1.174 için Rust ile yazılan **genel amaçlı modlama dili ve derleyicisidir**; Module System 1.171'in yapabildiği her şeyi Module System bilmeden, daha kolay ve hatasız yapmak için (birincil kullanıcı sahibinin kendisi, sonra açık kaynak). Bir sonraki oturum önce [docs/meclis/DEVIR.md](docs/meclis/DEVIR.md), sonra **[docs/BILGI_DIZINI.md](docs/BILGI_DIZINI.md)** okur (projede neyin nerede olduğu: kitin anlam/tuzak dosyaları, eski araştırmalar, dersler, `uw explain/words/graph` komutları, oyun deneme döngüsü; bir şeyi yeniden araştırmadan/yapmadan önce orada bak). Başlamadan önce [docs/VISION.md](docs/VISION.md) dosyasını okuyun. Sahibi Türkçe konuşur; teknik bilmeyebilir, sade anlatın.

## Perspektif Anayasası (Assembly → Python — Asla Şaşma!)

Geçmişte proje 3 kez yön değiştirmek zorunda kaldı çünkü yapay zekâ modelleri UW'yi ya "küçük Native yamacısı" ya da "hazır mekanik/özellik paketi" sandı. **Bu hatayı asla tekrarlama:**

1. **Module System = Assembly, UW = Python:** Python dilinin içinde yerleşik "gizlilik", "koşma (sprint)", "dayanıklılık çubuğu" veya "diyalog menüsü" diye hazır özellikler yoktur; ama Python genel amaçlı yapı taşlarını (`fn`, `if`, `for`, `var`, `class`, olaylar, veri yapıları) eksiksiz sunduğu için Python bilen biri bunların hepsini 20-30 satırda kendisi yazar. UW tam olarak budur.
2. **Özellik deposu değil, saf dil:** Derleyiciye asla mekaniğe özgü kelime, eşik ya da şablon (`sprint`, `stealth`, `cooldown`, `teleport`, `disable(native.character_creation)` vb.) eklenmez. Mekanikler dilin özelliği değil, modcunun `features/*.uw` içinde UW ile yazdığı normal kullanıcı kodudur.
3. **Sıfır tavan (%100 Module System gücü):** Dilin motor kelimeleri uydurulmaz; doğrudan kitten (`kit-meta/easy/ops.json`, sabitler, kayıt şemaları) gelir. Kolay katman yetmediğinde modcu dilden çıkmadan motorun 1.060 işlemine, ~94 tetik/betik kancasına (45 `ti_*` + 49 `game_*`) ve 27 tablosuna eksiksiz erişir; Assembly eziyeti (`reg0`, slot çakışması, sabit nokta `×1000`, `try_begin` ham bayrakları) derleyicinin işidir.
4. **Hem Native üstüne mod hem sıfırdan tam dönüşüm:** UW yalnız "Native üstüne küçük yama" aracı değildir; hem Native dünyasını genişletmeyi/değiştirmeyi hem de tüm tabloları tanımlamayı kapsar (`docs/meclis/v2/DIL_V1.md`).

## Kalıcı yön (her oturum, her platform; DEVIR'den bağımsız)

- **Okuma sırası:** `docs/meclis/DEVIR.md` → `docs/BILGI_DIZINI.md` (neyin nerede olduğu: kit anlam/tuzak dosyaları, eski araştırmalar, dersler, komutlar). Temel sağlamdır: bir şeyi yeniden araştırmadan/kurmadan önce orada ve `kit-meta/anlam/`'da ara; baştan temel kurma.
- **İşin yönü (sahibi, 2026-12-22):** derleyiciyi ve ekosistemi geliştirmek (dil, editör, deneme araçları, hazır parçalar ve paylaşımı, öğretim). Başkalarının modlarını çevirmek/decompile etmek iş değildir; Native'i açmak bitmiş temeldir, yalnız bozulursa onarılır. Tur seçerken sor: "Bunu yapınca modcu yeni ne yapabilecek?"
- **v1 bitişi (sahibi, 2026-12-06; iş sırasını belirlemez):** Module System ile yapılabilen her şey = şimdiye kadar yapılmış bütün modları **saf UW** ile yazabilmek (ölçü: `warband-opensource-mods/` derlemi, `uw corpus`/`uw roundtrip`).
- **Amiral gemisi:** topluluk için gövde gösterisi tüccarlık modu, prototip değil, dopdolu ve ince işlenmiş; sahibinin düşünme tarzı "milimetrik hesaplarla kilometrelerce yol". Tek kaynak: `docs/amiral-gemisi/ON_RAPOR.md` (§3a–3b bağlayıcı); ayrıntılı tasarım orta-küçük mecliste, sahibiyle.
- **Evrim (verim döngüsü):** her iş turu sonunda `python py/verim.py kaydet …`, 4 turda bir `analiz`; yöntemler ölçülür, en verimlisi varsayılan, denenmemiş biri denenir (KARARNAMELER "Verim döngüsü", `.evrim/otonom/VERIM.md`). Amaç aynı işin kota maliyetini tur tur düşürmek.
- **Sahibiyle iletişim:** iç teknik kararlar Claude'da; sahibine yalnız genel sorular (yön, hedef, modcunun/oyuncunun deneyimi). Push'u ajan kendisi yapar, sahibine yaptırmaz. Oyunda deneme: tek adımlık, 2 dakikalık, sade (CHECKUP).
- **Tek fren 5 saatlik pencere** (`get_usage`, ~%90); kota bekçisinin haftalık/kalibre uyarıları işi durdurmaz (KARARNAMELER).

## Oturumun ilk işi

- `.evrim/config.json` > `kurulum` `"bekliyor"` ise sahibinin ilk mesajı ne olursa olsun ("merhaba" bile) `cv-init` becerisini uygula: sessiz tarama, başmimar sohbeti, `finalForm` sözleşmesi, sonunda kendi platformunun gerçek başlatma yolunu söyle (**Antigravity**'de `"başla"`, `/goal` veya `/schedule` — `/loop` yoktur; **Claude Code**'da `/loop başla`; **Codex**'te `"başla"`).
- **Site işi önceliklidir:** çalışma klasörü `site/` ise ya da sahibi web sitesinden söz ediyorsa, aşağıdakileri değil `site/AGENTS.md`'yi uygula (yerel, `.gitignore`'da).
- Kurulum tamamsa: selama `durum` becerisiyle kısa durum ve bulunulan platforma uygun otonom başlatma yolu. `"başla"`, `"otonom başla"`, Antigravity'de `/goal` / `/schedule` / `.agent/workflows/loop.md` veya Claude Code'da `/loop başla` = `otonom` becerisiyle çevrim; `finalForm` tamamlanınca `KARAR: BITTI` döngüyü durdurur.

## claudevolution

Bu proje **claudevolution** düzeniyle çalışır (`Claude`, `Codex`, `Antigravity` uyumlu). Sistemin tamamı paketin README'sindedir: paketin yeri `.evrim/local.json` > `packageHome` (`<packageHome>/README.md`). Kısaca:

- `cv` = `.evrim\cv.cmd` (Windows) ya da `.evrim/cv`. Ayarlar `.evrim/config.json` (`licensePolicy`, `finalForm`, `delegate`, `autonomy`), otonom hafıza `.evrim/otonom/` (`KARARNAMELER.md` dahil).
- Beceriler (`.claude/skills/`, `.codex/skills/`, `.agent/skills/`): `durum` ("neredeyiz"), `calis` ("çalış": bir tur iş), `otonom` (gözetimsiz tek çevrim; `TEMPO`, `OFIS_MUHAKEMESI`, `KARAR: BITTI`), `damit` ("damıt"), `cv-init` (kurulum, VISION). Zor kararlar ve maliyet tartımı için `cv council` (Meclis) kullanılabilir.
- **Ders ve kararname kuralı, her oturumda (döngü dışında da):** tekrar eden ya da pahalıya patlayan bir şey öğrendiğin an tek satır yaz. Yalnız bu projeye özgüyse `cv lesson "<ders>"` (`.evrim/otonom/DERSLER.md`); projeye özgü kalıcı yöntem/mimari kuralı için `.evrim/otonom/KARARNAMELER.md`. Proje adı çıkınca da doğruysa `cv lesson "<genelleştirilmiş ders>" --evrensel`: ders hemen bütün projelere gider (geliştirici makinesinde pakete: ölçülür, GitHub'a push edilir; diğer makinelerde bu makinenin evrensel katmanına, `~/.claudevrim/evrensel/`); damıtmayı bekleme. Bu projenin gördüğü evrensel dersler (paket + bu makine, birleşik): `.evrim/evrensel.md`. Ciddi hata kalıbı: `--hata`.
- **Push (sahibi, 2026-11-15):** proje deposu GitHub'da: `origin` = github.com/RobloxPro1453/uw-lang, yerel ana dal `main` (tam iç geçmiş, 2026-12-18); uzak `main` **filtreli yayın geçmişidir**, yerel `main` ona doğrudan push edilmez. Derleme ve testler yeşilken, anlamlı bir iş bitince filtreli yayın yordamıyla yayınlanır (`docs/meclis/DEVIR.md` > "Dal ve yayın") (anahtar, kişisel bilgi ve TaleWorlds dosyası asla gitmez; `.gitignore`). Paketin push'unu yalnız `cv lesson --evrensel` ve `cv evolve` yapar. Paket yeni sürüm aldıysa: `claudevrim guncelle` (ya da `cv update --apply`).

## Nereye bakmalı

**Bütün belgelerin tek haritası: [docs/HARITA.md](docs/HARITA.md)** (ne, durum, ne zaman okunur). Haritada olmayan belge
eklemek ya da bir belgeyi taşımak `cargo test`'i kırar; kural `.evrim/otonom/KARARNAMELER.md` > "Belge yaşam döngüsü".
`docs/arsiv/` varsayılan olarak okunmaz. Kısa yol:

| Soru | Belge |
|---|---|
| Şu an neredeyiz, sıradaki ne? | `docs/meclis/DEVIR.md` (kısa, her oturum baştan yazılır) |
| Ne isteniyor, hangi kararlar alındı? | `docs/VISION.md` |
| Sistem nasıl işliyor? | `docs/ARCHITECTURE.md` |
| Derleme, test, özellik ekleme? | `docs/DEVELOPMENT.md` |
| Denenerek öğrenilmiş bilgiler, tuzaklar? | `docs/KNOWLEDGE.md` |
| En son ne yapıldı? | `docs/PROGRESS.md` (yalnız en üstteki kayıt) |
| Sırada ne var? | `docs/ROADMAP.md` (yalnız açık maddeler) |
| Bilinen hata, elle denenecekler? | `docs/CHECKUP.md` |
| Kendi başına sürekli çalışma? | `docs/WORKER.md`; gözetimsiz döngü: `otonom` becerisi |
| Eski ucuz model tarifleri? | `docs/tasks/` (tarihçe; artık kullanılmıyor) |
| Gözetimsiz döngünün hafızası, kararnameler, sahibinin notları? | `.evrim/otonom/` (DERSLER, GUNLUK, HATALAR, KARARNAMELER, OZET, SORULAR, NOTLAR) |

Belgeleri baştan sona okumayın: tablodaki "yalnız" notlarına uyun, gerisini `grep` ile arayın.

## Kesin kurallar

<!-- Bu projeye özgü, pazarlıksız kurallar. Her kural tek cümle ve denetlenebilir olsun. Örnekler:
     "Üretilmiş dosya `build/generated/*` elle düzenlenmez."  "Sunucu bağımlılığı eklenmez." -->

1. Veri kaybı en ağır hata türüdür: kaydetme, silme ve taşıma akışları test edilmeden değiştirilmez.
2. `.evrim/config.json` > `forbiddenWrite` içindeki yollara görev verilen hiçbir ajan (alt ajan dahil) yazamaz; bu listeyi yalnız sahibi daraltır.
3. Anahtar, parola, kişisel bilgi hiçbir dosyaya, loga ya da commit'e yazılmaz; anahtarlar yalnız ortam değişkeninden okunur.
4. Kit klasörüne (`Module_system 1.171/`) asla yazılmaz; kitin Python 2.7'si yalnız `-B -E -s` ile, her derlemede yeniden kurulan staging kopyasında çalışır. Native'e ait hiçbir ad (menü, diyalog, kişi, işlem, slot) tahmin edilmez ya da uydurulmaz: kitten/atlas'tan alınır.
5. Mimari `docs/ARCHITECTURE.md` + `.evrim/otonom/KARARNAMELER.md`'dir; onları değiştiren karar meclis olmadan alınmaz. Motor davranışına dayanan her şey oyun deneyiyle (`docs/CHECKUP.md` kuyruğu) kanıtlanmadan kesin sayılmaz.
6. Commit messages (subject and body) are written in English; never in Turkish.

## Her değişiklikten sonra (Hibrit 3 Katmanlı Test Düzeni — Hafif Yerelde, Ağır Bulutta)

> **Donanım / Bulut kuralı (sahibi, 2026-12-15):** Sahibinin yerel PC'si tam workspace test ve release derlemelerinde aşırı ısınıyor/zorlanıyor. Bu nedenle **hafif, hedefli kontroller yerelde**, **ağır tam kapı testleri (`cargo test --workspace`, `uw coverage`, release `.exe` derlemeleri) GitHub Actions bulutunda** çalıştırılır. Yerel PC'de gereksiz yere tekrarlı `cargo test --workspace` veya `cargo build --release` koşturma!

Kaliteden ödün vermeden yerel PC'yi korumak için her adımda etki alanına göre doğru test katmanı seçilir (`docs/DEVELOPMENT.md` > "3 Katmanlı Test Sistemi"):

- **Katman 1 — Yerel hedefli hızlı döngü (~1–3 sn, YERELDE):** Kod yazarken yalnız dokunulan tek paket veya tek test (`cargo check -p <paket>`, `cargo test -p uw_core --test <ad>`, `cargo test --test docs_map -p uw_cli`, Studio için `npx tsc --noEmit`).
- **Katman 2 — Yerel etkilenen paketler (~5–15 sn, YERELDE):** Paketler arası değişiklikte yalnız dokunulan 1–2 paketin birim testleri (`cargo test -p uw_cli --bin uw` vb. — tüm workspace'i açma).
- **Katman 3 — Ağır tam kapı (BULUTTA — GitHub Actions):** Tam doğrulama (`cargo build --workspace`, `cargo test --workspace`, `uw coverage`, `uw.exe` / `uw-studio.exe` release derlemeleri) yerel PC yerine **GitHub Actions** (`ci.yml` / `release.yml`) üzerinde koşturulur; patlayan adım ve loglar doğrudan Actions çıktısından (veya `gh run view --log-failed` / GitHub API) okunur. *(Yerelde Katman 3 yalnız bulut erişilemezse ve sahibinin açık bilgisiyle koşulur.)*

*(Yalnız `.md` belgeleri değiştiyse yerelde `cargo test --test docs_map -p uw_cli` yeterlidir.)*

- Yeni davranış için test ekleyin; her zaman doğru dönen kontrol test değildir.
- Testin geçmesi gerçek kullanımı kanıtlamaz: sahibinin göreceği akışı bir kez gerçekten deneyin.
- **Verim kaydı (her iş turunun sonu, zorunlu):** `python py/verim.py kaydet …` (ölçülmüş 5 saatlik kota puanı + çıktılar + yöntem etiketleri); `durum` "ANALIZ_ZAMANI" derse `analiz` (`.evrim/otonom/VERIM.md`). Kural: KARARNAMELER "Verim döngüsü".
- Raporladığınız her sayıyı (test sayısı, satır, maliyet) bir komutun çıktısından alın; ezberden sayı yazmayın.

## CodeRabbit CLI (Kritik Noktalarda Seçici Kod Denetimi — Sınırlı Kota)

> **Güncel kota kuralı (sahibi, 2026-12-15):** CodeRabbit Advanced üyeliği sona erdi; artık **en fazla 150 dosya** ve **3 saatlik pencere** sınırı vardır. Bu nedenle CodeRabbit **her küçük turda otomatik çalıştırılmaz** — yalnız **çok önemli/yüksek riskli dönemeçlerde** (çekirdek derleyici bellek/kayıt güvenliği, büyük mimari/refactor birleştirmeleri, durak kapanışı, release öncesi) ve `--dir` ile daraltılmış olarak kullanılır. Küçük düzeltmeler, arayüz cilaları, tek-dosya yamaları veya belge turları için kota harcanmaz.

`.coderabbit.yaml` otomatik okunur; ağır arşiv/üretilmiş klasörleri (`docs/arsiv/`, `kit-meta/`, `.evrim/`, fixture, lock) dışlar ama yaşayan bağlam belgelerini (`README.md`, `docs/VISION.md`, `docs/ARCHITECTURE.md` vb.) açık bırakır.

- **Komut yolu:** `coderabbit` PATH'tedir (Windows'ta PATH'te yoksa `$env:LOCALAPPDATA\Programs\coderabbit\coderabbit.exe`). Rapor dosyası üretme; `--agent` NDJSON çıktısını (`finding`, `severity`, `fileName`, `startLine`, `codegenInstructions`) doğrudan terminalden oku.
- **Git tabanlı akış ve sıkı kota disiplini (≤150 dosya, 3 saatlik pencere):**
  1. Kritik bir iş birimine başlamadan önce başlangıç noktasını kaydet: `$startCommit = git rev-parse HEAD`
  2. Önce yerel testleri (`cargo test`) yeşil yapıp temiz bir commit at (kırık/test geçmeyen koda inceleme hakkı harcama).
  3. Yalnız kritik/yüksek riskli dönemeçte, değişen dosya sayısını kontrol ederek (`git diff --name-only $startCommit..HEAD | Measure-Object`) 150 dosya altında kalacak biçimde tara:
     ```powershell
     coderabbit review --agent --committed --base-commit $startCommit --gate major
     ```
     *(Büyük diff'lerde 150 dosya sınırını aşmamak için mutlaka `--dir crates/uw_core`, `--dir crates/uw_cli`, `--dir studio/src-tauri/src` diye kritik alt klasörü hedefle. Kayıtlı son bulguları kota harcamadan okumak için `coderabbit review findings`, kota kontrolü için `coderabbit usage`. Oran sınırına girilirse kör döngü yapma, `--use-credits` izinsiz kullanma; 3 saatlik pencere açılınca devam et.)*
  4. **Diff yokken tam kod taraması gerekirse (yalnız nadiren, ör. durak sonu):** `main` tarihçesine sahte boş commit **atma**. Geçici bir orphan dalda boş commit → anlık kopya commit oluşturup `--committed --base-commit <bos-commit> --dir <klasor>` ile tara, bitince `main`'e dönüp geçici dalı sil (`docs/DEVELOPMENT.md`).
- **Doğrulama şartı:** `Unverified finding`, yanlış pozitif veya Perspektif Anayasası / Python 2.7 uyumuyla çelişen öneri körü körüne uygulanmaz; geçerli bulgulara göre karar tablosu işler:

| CodeRabbit sonucu (geçerli bulgu) | Karar ("yerimizde saymadan ilerle") |
|---|---|
| **Temiz / Hafif** (`exit 0`; `0` critical, `0` major; yalnız `minor`/`trivial`) | Yararlı `minor`'ları hızlıca düzelt (kozmetikse geç) → **hemen sıradaki ROADMAP adımına devam et** (tekrar inceleme gerekmez). |
| **Normal** (`exit 2`; `1–3` `major` veya `1` açık `critical`) | Bulguları düzelt, testle, commit et → **sıradaki ROADMAP adımına devam et** (veri kaybı / bellek akışındaysa tek `--fresh --gate major` doğrula). |
| **Yüksek Hata / Duraklat** (`exit 2`; `≥ 4` `major` veya `≥ 2` `critical` veya veri kaybı / Native bellek çakışması) | **Yeni ROADMAP işini durdur.** Önce tüm `critical`/`major` hataları kök nedenleriyle düzelt, testle, commit et ve `--fresh --gate major` ile **tekrar doğrula**; temizlenince devam et. |
| **Patinaj freni** | Aynı diff/dosyada **en fazla 2** düzeltme-inceleme döngüsü. Kalan belirsiz bulguyu `docs/CHECKUP.md`'ye (mimariyse `.evrim/otonom/SORULAR.md`'ye) yaz ve ROADMAP'e devam et. |

## İş bölümü

2026-11-28'den beri ucuz model (DeepSeek) yok: Claude düşünür, planlar, kodu kendisi yazar, denetler ve belgeler; haftalık kota haftaya yayılır. Alt ajanlar (Sonnet/Haiku) yalnız okuma, denetim ve mekanik belge düzenlemesi içindir; derleyicinin kodunu Claude yazar. **Ekstra özen isteyenler:** veri kaybı riski olan akışlar, staging/derleme zinciri ve `uw_runtime` (Native'i bozma riski), atlas çıkarımı, sözdizimi ve IR tasarımı, Native ile birleştirme kuralları.

## Projeyi ilerletme

Sahibi her adımı tarif etmek istemiyor; hedef `docs/VISION.md` içindedir, kararı siz verin.

- Belirli bir görev verildiyse önce onu yapın. "Çalış", "devam et" gibi genel sözde `docs/WORKER.md` uygulanır.
- İşler yerel `main` dalına commit edilir; testler yeşilken filtreli yayın yordamıyla `origin`'e çıkar. Başka uzak depo eklenmez.
- Yanından geçtiğiniz küçük hatayı düzeltin; büyükse `docs/CHECKUP.md`'ye yazıp göreve devam edin.
- Yol haritasının sırası kanıta göre değişebilir; nedenini kayda yazın.

## Proje hafızası

Amaç: gelen her ajan öncekinin kaldığı yerden devam etsin. Her değişiklik her belgeye yazılmaz.

| Olay | Yazılacak yer |
|---|---|
| Küçük düzeltme (yazım, renk, tek satır) | Yalnız commit mesajı |
| Kullanıcının göreceği özellik ya da hata düzeltmesi | `CHANGELOG.md`; yol haritası maddesi bittiyse işaretleyin |
| Oturumda anlamlı iş bitti | `docs/PROGRESS.md` en üste tek kayıt (≤5 satır; 10'u geçince eskiler `docs/arsiv/`) + `docs/meclis/DEVIR.md` baştan yazılır |
| Yeni belge açıldı / belge taşındı ya da yerini yenisine bıraktı | `docs/HARITA.md` satırı aynı commit'te; eskisi `git mv` ile `docs/arsiv/` |
| Koddan görülemeyen tuzak, denenip bırakılan yol | `docs/KNOWLEDGE.md` |
| Düzeltilmeden bildirilen ya da elle denenecek hata | `docs/CHECKUP.md` |
| Mimari, klasör ya da akış değişti | `docs/ARCHITECTURE.md` ya da `docs/DEVELOPMENT.md` |
| Hedef ya da sahibinin kararı değişti | `docs/VISION.md` (yalnız sahibinin sözüyle) |
| Tekrar eden ya da pahalıya patlayan durum | `cv lesson "<ders>"` (yerel) ya da `cv lesson "<genelleştirilmiş ders>" --evrensel` (pakete); bkz. § claudevolution |

**Belge diyeti:** bir turda yazılan yalnız CHANGELOG satırları, ROADMAP işaretleri ve PROGRESS'e tek kısa kayıttır. KNOWLEDGE ve CHECKUP yalnız gerçekten yeni bulgu varsa, birkaç satır. Yeni plan ya da rapor belgesi açılmaz. Eski ya da yanlış bilgi görürseniz o an düzeltin; doğrulanmamışı doğrulanmış gibi yazmayın.
