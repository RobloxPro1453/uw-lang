# Devir (`2026-12-06` öğlen: yeni oturum buradan başlar)

## EN SON (2026-12-06 gece): sahibinin iki endişesi — İLK İŞ
1. **Bilgi unutulmasın (temel sağlam, baştan temel kurulmasın):** sıradaki kod işi **kit anlamını `uw explain`'e bağlamak** (`kit-meta/anlam/{tuzaklar,kancalar,slotlar,globaller,betikler}` şu an hiçbir kodda okunmuyor; altın değerinde). Bir ad sorulunca anlamı + tuzağı kendiliğinden çıksın; ardından derleyici hata/uyarılarında ilgili tuzak satırı. Önce `docs/BILGI_DIZINI.md` oku.
2. **claudevolution evrimi:** verim döngüsü kuruldu (`py/verim.py`, KARARNAME "Verim döngüsü", `.evrim/otonom/VERIM.md`). Her iş turu sonunda `kaydet` (ölçülmüş 5s puanı), 4 turda bir `analiz`, en verimli yöntem varsayılan, denenmemiş birini dene. İlk analiz: probe-dongusu 0,94 en iyi. Kalan: guard kancasının sürekli yanlış "kota" uyarısı (paket ayarı), DERSLER 49→≤40, KARARNAMELER etkin özet.
README ilerleme: v1 %16,7, çekirdek %40,7 (ROADMAP E kutulu).
**Amiral gemisi:** `docs/amiral-gemisi/ON_RAPOR.md` (tüccarlık modu; §3a sahibinin düşünme tarzı "milimetrik hesaplarla kilometrelerce yol", §3b ayrıntılar). Orta-küçük meclis sahibiyle birlikte toplanacak; önce derleyici/temizlik.
Sahibi kararları (2026-12-06): `lib/` olay dinleyebilir (SORULAR kapandı). `crates/uw_start` → arşive taşınacak (sahibi "sen karar ver"; uw_cli kullanmıyor; `git mv` + workspace üyeliğinden çıkar, testleri koş).

## (2026-12-06 akşam): BÜYÜK TEMİZLİK yarıda — kalanlar
Sahibi istedi: belgeler/klasörler "çorba", eski bilgi unutuluyor, README yenilensin. Üç denetim raporu: `docs/arsiv/temizlik-2026-12-06/` (audit_docs, audit_knowledge, audit_layout).
**Yapıldı:** canlı belge 507 → 53 (`docs/tasks`, meclis-v2 çalışma, graph_viewer, bilgi denetim/stres/altyapı ham → `docs/arsiv/`); yerel çöp `_yerel/` (git dışı); deneme modları `examples/probes/`; **`docs/BILGI_DIZINI.md`** (her oturum okur, AGENTS'ta bağlı). `override` 3. deneme oyunda çalıştı.
**Kalan (sırayla):**
1. README baştan (sahibi: büyük güncelleme = README yeniden tasarım + "baştan bugüne ne yapıldı" görünümü; test sayısı 878 → güncel `cargo test` çıktısından; bugünkü kazanımlar: `on game.*`, `override`, yaratmasız başlangıç).
2. DEVIR'i ~50 satıra indir (eski "EN ÖNCE/EN SON" blokları arşive), PROGRESS'i tarih sırasına koy + şablon satırını sil + 2026-11 kayıtları `docs/arsiv/progress-2026-11.md`'ye.
3. ROADMAP (1374 satır) böl: A0 tamamı + A–D kapanan maddeler → `docs/arsiv/roadmap-2026-12-a0-a-b-c-d.md`; biçim kuralları → DEVELOPMENT; E durağına bugünkü işler işlendi.
4. CHECKUP kapanan deneyleri → `docs/arsiv/checkup-2026-12.md`; KNOWLEDGE "Oyun deneyi turu" blokları → `docs/arsiv/knowledge-2026-12.md`.
5. ARCHITECTURE + kılavuz (`docs/kilavuz/UW_KILAVUZU.md`, `docs/guide.md`): `on game.*`, `override`, `native_lock.rs`, kit okuyucuları.
6. DERSLER 49 → ≤40 (plan audit_knowledge §3), KARARNAMELER başına 15 satırlık "ETKİN ÖZET".
7. Metrik düzeltmeleri (audit_knowledge §3): çevrim commit sayısı `git rev-list`, "Değdi" yerine sayı ([DENEY] sayısı, kapanan madde, test farkı), tur 19 kapat; guard uyarısı yalnız ölçülen 5s ≥%85'te (paket ayarı: `cv lesson --evensel` ya da paket önerisi, `.evrim` paket dosyası elle değil).
8. Açık soru sahibine: `crates/uw_start` (uw_cli kullanmıyor) yaşıyor mu? `py/` tek seferlik betikler → `py/arsiv/`.

## EN SON (2026-12-06 öğleden sonra): E durağı açıldı, master = origin/main = `d5a6250`
- Biten: `override script.x` (değiştir / `when false` / `native()` sarma / `-> number` kanca cevabı, `crates/uw_core/tests/overrides.rs`), kanca parametre türü kitin yorumundan (`Hook::param_kind`), cevap `reg0`'a da yazılır; 25 kit okuyucusu (`foreign_getters.rs`); `native_lock.rs` + `py/uw_runtime.py` `fingerprint/expect/results_to_pool` (henüz derlemeye BAĞLI DEĞİL); `docs/bilgi/krallik-araligi.md` (öneri c, oyunsuz).
- A2.2 kapandı (oyunda): yaratmasız başlangıç = menü 0 → harita + `on game.character_screen_requested { game.trigger_result = 1; kendi screen }` (`examples/probes/start_probe`). Motorun karakter ekranı menüden açılmıyor (3 yol, KNOWLEDGE).
- **Bekleyen oyun denemesi:** CHECKUP "`override` 3. deneme: ücret" (override_probe kurulu).
- **Sıradaki büyük adımlar:** E11 `override` menü/seçenek/diyalog/kayıt (eski `uw_check` arka ucunda `ChangeOption`/`ReplaceRecord` hazır, köprü işi), E8 kilidi `core_build`'e bağlama + `--relock`, E10 kalan kanallar (`reg0`/`s0`/`result_string`). Yöntem işe yaradı: 2–3 worktree alt ajanı ayrık dosyalarda + Claude çekirdek; her adım küçük oyun denemesiyle.

## EN SON (2026-12-06 öğlen, otonom çevrim)
- `fb59b60`: `on game.<hook>` artık her motor kancasında (49 kit + motorun 6 ek kancası `kit-meta/engine_hooks.toml`); her dinleyici kendi `try` bloğunda (eski hata: tutmayan `when` sonraki dinleyicileri atlıyordu). Test 886 geçti.
- **Sahibinin denemesi bekleniyor:** CHECKUP "Motorun gizli kancaları" (`examples/probes/hook_probe`, C tuşu). C kancası çağrılıyorsa A2.2 deneyi: kancada `change_screen_map`/kendi ekranımız → karakter yaratmasız başlangıç.
- Bilinen küçük not: kit, bağlı parametreli dinleyicide "store_script_param_1 is used more than once" uyarısı veriyor (Native de 1. parametreyi okuyor; zararsız).
- Sıradaki: E10 kalanı (`override script.game_X -> T`, `s0` saklama), C3.2k, B2.3k, C3.3k, D1k–D4k.

## OYUNDAN YENİ KANIT (2026-12-06, sahibinin log_probe denemesi, CHECKUP)
- **log_probe:** `rgl_log.txt`'de beklenen iki `SCRIPT ERROR` satırı YOK (sahibi Praven tüccar görevine kadar oynadı). Kök neden araştırılacak: deneme kodu hiç koştu mu, motor bu hataları başka yere mi yazıyor; `uw log` buna göre düzelecek (A1.3/A1.4).
- **Büyük ipucu:** günlükte `WARNING: UNABLE TO MAP GAME SCRIPT CODE: game_character_screen_requested` (ve `game_check_party_sees_party`, `game_get_party_speed_multiplier`, `game_missile_launch`, `game_troop_upgrades_button_clicked` …). Motor 1.174 C tuşunda bu betiği arıyor: tanımlarsak C ekranını yakalama yolu olabilir → karakter yaratmasız başlangıç (A2, `docs/bilgi/motor-siniri-yollari.md`) için ilk deney. Bu kancalar UW'nin `game_*` listesine (kit 1.171'de yok, motorda var) eklenmeli.
- `--debug` (#2): sahibi "display_message ile yes/no satırları çıktı" dedi → A1.1 oyunda kanıtlandı sayılabilir.
- Sahibinin commit'siz dosyaları karara bağlandı: CHECKUP + steve denemesi commit'lendi, alex kilitlerindeki `--debug` artıkları geri alındı, kit_identity yeniden kaydedildi.

## SAHİBİNİN YÖNÜ (2026-12-06 sabah, kalıcı)
- **Modcu felsefesi:** amaç araçtan önce gelir. Çinli modcular Warband'da yalnız Module System ile Black Myth Wukong, CS 1.6, LoL, birebir görsel roman yaptı. Bir şey "yoksa" eğip bükerek elde edilir (ön kapı → arka → çatı → tünel). "Motor sınırı" son karardır: en az 3 dolambaçlı yol kanıtla denenmeden yazılmaz (KARARNAMELER).
- **Süre:** 1–2 yıl olabilir; ama sonunda ek geliştirme süreci olmadan çalışmalı (v1 = gerçekten kullanılabilir).
- **Yatırım 1:** motor sınırı denen her şeyi modcu gözüyle yeniden incele (`docs/bilgi/motor-siniri-yollari.md`, karakter yaratmasız başlangıç dahil).
- **Yatırım 2:** oyun içi deneme darboğazı: otomatik/yapay zekâ ile oyun testi (`yardimciolabilir/` repoları, `docs/bilgi/otomatik-oyun-testi.md`).
- **Kararlar Claude'da:** aşırı kritik değilse sahibine sorulmaz; karar verilip rapor edilir.

## EN ÖNCE (2026-12-06 gece, alt ajan turu)
- master (yerel, **push edilmedi**; origin/main = ebb973b): B2.3, C3.3, C1.2k–C1.5, D1–D4 kısmi, A2.1 birleşti. Test 878 geçti; tek kırmızı `kit_identity` = sahibinin commit'siz alex/steve dosyaları.
- **Alt ajan tuzağı:** worktree ajanları origin/main'den açılıyor; önce push et ya da brief'e `git merge --ff-only master` yaz.
- **Sıradaki:** C3.2k yeniden (eski `f4fc119`), B2.3k, C3.3k, D1k–D4k, D5–D10 (event/emit, flows.lock, uw_sim); A2 oyun deneyleri `docs/bilgi/baslangic-akisi.md`; CHECKUP üstünde `wait` denemesi.
- CHECKUP: sahibinin commit'siz dosyası; ajan eklemeleri elle içine kondu (commit'lenmedi).


## EN ÖNCE (2026-12-05 gece sonu): bütün dallar birleşti

İlerleme v2: test edilmiş % başlık, iddia % yanında (docs/ILERLEME.md)
- **İlerleme standardı (sahibi):** yüzde artık yalnız `ilerleme.cmd` / `docs/ILERLEME.md` ile hesaplanır (ROADMAP kutuları + durak
  ağırlıkları; P–R de dahil). Ölçüm: v1 %10,1, çekirdek %24,6. Durak eklerken başlık altına `<!-- ilerleme: … -->` satırı yaz.
- **master = origin/main** (`git log -1`): B2.6 `[x]`, B3.4/C2.2/C2.5 `[x]`; B1.3, B2.1, B2.4, B2.5, B3.3, C1.1, C1.2, C2.4, C3.2
  kapatıldı ve kalanları `<ID>k Kalan` maddelerine bölündü (kararname "Madde ya kapanır ya bölünür"). İlerleme v1 %10,7, çekirdek
  %24,6 (`assets/readme/make-progress.ps1`). Tam test 837 geçti; tek kırmızı `kit_identity` = sahibinin commit'siz alex/steve dosyaları.
- **CodeRabbit borcu:** 2. dalganın üç dalı incelemesiz girdi: `coderabbit review --agent --committed --base-commit 152f44c --gate major`
  (büyükse `--dir crates/uw_core`).
- **Sıradaki:** (1) CodeRabbit borcu, (1b) "gözlü test" araştırması (ROADMAP > Bekleyen havuz: yapay zekâ oyunu kendisi sınar;
  `uw_sim` + `rgl_log.txt` okuyan oyun içi test koşucusu + ekran görüntüsü), (2) Zed dil paketi (`editors/zed`, sahibi istedi), (3) `k` maddeleri + C3.3, C1.3–C1.5, D.
  Yöntem: 2–3 paralel worktree ajanı, her biri maddeyi kapatır ya da kalanını `k` maddesine yazar.

## EN SON (2026-12-05 gece, /goal turu bitti, sahibi hedefi kapattı): önce bunu oku

### Durum
- **master = origin/main = `e06ad7e`.** `cargo test --workspace` en son tam koşuda 816 geçti, 0 hata (o andan sonra yalnız ayrıştırıcıya
  `import … as` + 1 test eklendi; `uw_core` testleri yeşil). Limit: 5 saatlik pencere %87'de bırakıldı (18:30'da yenilenir).
- **Bu turda biten (dil):** B3.3–B3.5 (türlü/varsayılan/adlı argüman, `-> bool`, `inline fn`), B2.4 liste parametresi, B1.3 `true`=1000,
  C2.1 `when` blokları + `every … when`, C2.4 `every frame`, B3.2 madde düzeyi `while` uyarısı, C1 `lib/` + `uw fix imports` + döngüsel
  import hatası, C1.2 `import lib.x as y`, C3.1–C3.2 `class` (`crates/uw_core/src/lower/class.rs`), `call.script(sayı)` kit çökmesi.
- **Bu turda biten (derleyici/araç):** B0.1/B0.2 altın ağ (`crates/uw_core/tests/golden`, 52 vaka, `UW_BLESS=1`) + kit özdeşliği
  (`crates/uw_cli/tests/kit_identity.rs`), B0.3 bölme (`lower/` 17 dosya, `mod.rs` ~1400 satır), `py/round_compare.py` (5 saatlik
  pencereleri karşılaştırır; ders + kararname yazıldı), README zaman çizelgesi + ROADMAP "Yapılanlar (baştan bugüne)" (`0608c52`).
- Testler: `crates/uw_core/tests/{functions,when_blocks,classes}.rs`, `crates/uw_cli/src/fix.rs` içi testler.
- İlerleme (README grafiği, `assets/readme/make-progress.ps1`): v1 %8, kullanılabilir çekirdek %19. ROADMAP 30 bitti / 70 açık (+ kısmi notlar).

### Commit'lenmemiş, sahibine ait (dokunma, sor)
- `docs/CHECKUP.md`: ~890 satırlık değişiklik başka bir oturumdan/sahibinden (mod denemeleri). İçine benim 3 maddelik
  "CodeRabbit'in bıraktığı küçük bulgular" notum da karıştı (inline hata dosya adı, `every count when` ayrıştırma, iç içe `when` testi).
- `examples/alex/quick_strings.lock`, `variables.lock`: birinin `uw build --debug` derlemesinden `uw_dbg_*` girdileri. Bu yüzden
  `kit_identity` testi çalışma alanında **kırmızı** (derleyici hatası değil; kilitler temizken yeşil). Sahibine sor: commit mi, geri al mı.

### Açık soru (SORULAR.md)
- `lib/` dosyası olay dinleyebilir mi? ROADMAP C1.3 "dinleyemez", DIL_V1 §9 "dinleyebilir"; şimdilik DIL_V1 uygulandı.

### Temizlik (sahibine sorup yap)
- Birleşmiş dallar/worktree'ler silinebilir: `claude/b0-golden-net-693565`, `claude/b0-3-lower-split-bdd9a3`, `claude/b2-tuples-*`,
  `claude/b3-*` (`.claude/worktrees/` altında), `wip/c1-lib-imports` (master'a kiraz toplandı). Eski `cv/T-*` dalları ve
  `C:/Users/yasink/cv-calisma/universal_warband/lane-*` worktree'leri DeepSeek döneminden; ayrı karar.
- Bağlı oturumlar boşta: golden-net, lower-split, verim-incelemesi, readme-roadmap (arşivlenebilir).

### ÖNCELİKLİ: motor akışını kontrol (sahibi 2026-12-05, steve denemesi)
- Menü 0 `change_screen_map` karakter yaratmayı yalnız erteliyor: C tuşunda yaratma kipi, kayıt sorusu, yüz editörü, `start_phase_2`,
  tüccar prologu geri geldi (kanıt `docs/bilgi/baslangic-akisi.md`, ROADMAP A8.7). Sahibi "tam kontrol" istiyor; SORULAR'da meclis
  sorusu. Önerilen sıra: A2.1 (17 mod derleminde yaratmasız başlangıç + "yaratma bitti" koşulu, alt oturumda ucuz), A2.2 deney modu
  (`set_player_troop` + kendi `start_phase_2`), sonra küçük "motor akışları" meclisi. Sahibinin modcu örneği: "karakteri kod verir,
  Praven hanının üst katındaki odada başlar (kit: `town_6_tavern`, `town_6_room`), C'de ad yazma/yaratma ekranı asla çıkmaz".

### İLK İŞ: verim incelemesini doğru turla yenile (sahibi 2026-12-05: önceki analiz yanlış turu seçti)
- Sahibinin hatırladığı ucuz tur **bugünkü (2026-12-05) sabah turu**: ~2 saat aralıksız, 2–3 alt ajan, limitin %30–40'ı; tur 16–18,
  B3.1/B3.7 + B2.7 + B3.8 üç paralel alt oturumda (`claude/b3-loops-ops-*`, `claude/b2-tuples-*`, `claude/b3-aggregates-*`) + A1.1/A1.2.
  `python -I py/round_compare.py` + o oturumların dökümleri ile bu turu akşam /goal turuyla karşılaştır (biten madde / limit %, ana
  oturum bağlamı, alt oturum payı, CodeRabbit tur sayısı). KARARNAMELER'deki "Tur verimi" kararını bulguya göre güncelle; gerekirse
  `py/round_compare.py`'a tur→oturum eşlemesi ekle. Limiti az yiyerek (alt oturumda, Sonnet yeter).

### Sıradaki dil işleri (yol haritası sırası)
1. **C3.3** `class` metin/konum/liste alanları; C3.2 kalanı (`--debug` günlük, bırakılmış örneğe erişim uyarısı).
2. **C1.2 kalanı** (`uw_<modül-yolu>_<ad>` adlandırma, ad çakışması), **C1.3** (SORULAR cevabına göre), **C1.4–C1.5** (`std/`).
3. **B2.1/B2.6** metin ve konum değerleri (parametre/dönüş; şimdi hata veriyor), **B3.3 kalanı** (tür uyuşmazlığı "did you mean",
   özyineleme denetimi), **B3.4/C2.2** koşulda yan etki denetimi, **C2.5** sessiz dinleyici uyarısı (başlanmadı).
4. Sonra **D** (`wait`, akış) → E. B0.4–B0.9 (tür denetimi `check.rs`, UIR, `uw_sim`, EBNF) altın ağ sayesinde artık güvenle yapılabilir.

### Çalışma yöntemi (bu turdan ders)
- Ana oturumun bağlamı büyüdükçe her adım pahalılaşır: büyük işleri **alt oturumlara (worktree)** ver, ana oturum yalnız
  planla/incele/birleştir; bağlam ~%40'ı geçince turu yeni oturumda sürdür. Verim ölçüsü: `py/round_compare.py`.
- CodeRabbit: 8000 satırlık saf taşıma gibi işleri incelemeye sokma; `--dir` ve dar `--base-commit` ile böl. En çok 2 düzeltme turu.
- Paylaşılan klasörde çalışan oturum dal değiştirmez/stash yapmaz; temiz doğrulama gerekirse geçici `git worktree add --detach`
  (kit klasörü orada olmadığı için kit testleri atlanır, kanıt sayılmaz).

## Sahibinin kuralları (2026-12-05)

- **Önce derleyici ve dil;** mikro (sınav kodu) hataları CHECKUP "Ertelenen mikro hatalar"da bekler, onlara CodeRabbit harcanmaz.
- **Tek fren 5 saatlik plan limiti** (`get_usage`); `cv guard` haftalık KOTA_FRENI/UYARI işi durdurmaz (KARARNAMELER).
- Her turda büyük derleyici adımları; alt oturum serbest (sahibi 2026-12-05); CodeRabbit en sonda birleşik işe; bitince sade özet.
- Belge düzeni (hafıza `doc-update-cadence`): büyük güncellemede README yeniden tasarım + tüm belgeler; küçükte yalnız README yol haritası; belgeler tur sonunda bir kez.
- **Free Company = test modu;** amiral gemisi ekonomi/tüccarlık modu (kapsam henüz konuşulmadı, kod yazılmaz).

## Yeni oturum: ilk işler (sahibi CHECKUP'a deneme sonuçlarını yazıp "merhaba" diyecek)

1. `git status` → CHECKUP'taki **Sonuç:** satırlarını oku (sahibinin elle yazdıkları; ezme). İki yeni deneme:
   - **#1 `log_probe`:** gelen gerçek `rgl_log.txt` satırlarıyla `crates/uw_cli/tests/fixtures/rgl_log_sample.txt` ve
     `rgl_log_expected.txt` yenilenir; KNOWLEDGE'taki "doğrulanmadı" (`LINE NO` tabanı, `At script` sırası) kanıtla düzeltilir;
     `uw log` gerçek kayıtla çalıştırılıp sahibine sonucu gösterilir. Biçim tahminden farklıysa `crates/uw_cli/src/log.rs` düzeltilir.
   - **#2 `--debug`:** satırlar beklendiği gibiyse A1.1 oyunda kanıtlandı (ROADMAP/KNOWLEDGE'a [DENEY]); değilse kök neden.
   - Her bulguyu mikro (sınav kodu) / makro (dil/derleyici) diye ayır; mikro ertelenir.
2. Makro hata: `call.script(<sayı>)` kiti çökertiyor (CHECKUP "Henüz düzelmeyenler"); küçük, ilk turda düzelt (derleme hatası ya da doğru biçim).
3. Sonra yol haritası: **S3 sadeleştirme meclisi** (`docs/meclis/v2/S3_GUNDEM.md`) ya da **B'nin kalanları** (B1 bool/none, B2.4 liste her tür,
   B3.3–B3.6 fonksiyon tam) → C (`class`, `when`) → D (`wait`). Amiral gemisi ekonomi modu B–D'ye dayanır.
4. Temizlik (sahibine sor): yerel `claude/b3-*`, `claude/b2-tuples-*` dalları master'da, silinebilir. `examples/alex/quick_strings.lock`
   eski bir derlemeden kirli; sorulmadan commit edilmez.

## İlerleme ölçüsü (README'deki, 2026-12-05)

`assets/readme/make-progress.ps1 -Out <tam yol>\assets\readme\progress.svg` üretir: her durak ROADMAP'teki oturum tahmininin
ortası kadar ağırlık, dolu kısım işaretli madde oranı. Sonuç: **kullanılabilir çekirdek (S..D) %13, v1 bütünü (S..O) %6.**
Bir önceki konuşmada sahibine söylenen "%23" yalnız madde listesi olan ilk durakların madde sayısıydı; yanıltıcı, kullanılmaz.
Durak bitince betikteki `d` değerlerini güncelle, yeniden üret, README'deki "Done / Next" satırını eşitle.

## Nerede kaldık (2026-12-05 sonu)

- **Bugün biten:** üç dil dalı (B3.1 `while … max N`/`break`/`continue`, B3.7 `% & | ^ << >>`, B3.8 `count/any/all/sum/min/max`,
  B2.7 demet) birleşti; A1.3 `uw log` (`crates/uw_cli/src/log.rs`, `uw build` `sourcemap.json` yazar) + A1.4 `examples/log_probe/`.
  Daha önce aynı gün A1.1 `--debug`, A1.2 zengin hata biçimi. Hepsi `origin/main`'de.
- **Test:** `cargo test --workspace` 758 geçti, 0 hata (uw-log oturumu, 2026-12-05). CodeRabbit'in ertelenen bulguları CHECKUP'ta.
- **Oyunda denenmedi:** `uw log` (gerçek kayıt yok), `--debug` → CHECKUP #1, #2.

## Yol haritası gerçeği (sahibine söylenen, tutarlı kal)

- ROADMAP'te 77 açık / 23 bitmiş madde (2026-12-05 akşam; sabah 83/18); durak tahminleri toplamı ~58 oturum, tahminsiz duraklarla **60–90 oturum**; haftalık limit ≈ 3–4 oturum → **4–6 ay** (kısa konuşma yöntemiyle 1,5–2× hızlanma beklenir; tahmin %30–50 sapabilir).
- Kullanılabilir çekirdek hedefi: **A, B0, B, C, D, E ≈ 35–40 oturum ≈ 2–3 ay**. En ağır bölge **D–E–G** (G3 tek başına 2–3 oturum); sonra F/H/I orta-ağır, J–R hafif ama **P kör sınavı** sürpriz çıkarabilir.
- Sahibi "somut, görünür ilerleme" istiyor: her turda ona oyunda deneyeceği kısa liste (`CHECKUP.md`) bırak; yalnız "temel" işlerle uzun gitme.

## Amiral gemisi: ekonomi/tüccarlık modu (sahibi 2026-12-05 seçti; kapsam henüz konuşulmadı)

**Masa başı tarzı oyun / aşırı detaylı ticaret modu:** gerçek bir tüccar gibi oynanan, kapsamlı ve karmaşık ama kullanıcıya doğal gelen bir ticaret sistemi; menülerde oyun içi görselleri (mesh/doku) kullanma; gerçekten oynanabilir bir mod. Free Company'den (savaşçı/bölük) farklı eksen: ekonomi, ticaret rotaları, fiyat simülasyonu, envanter/kervan, belki masa başı hissi (menü/ekran ağırlıklı). **Sahibiyle ilerde konuşulacak** (kapsam, ana döngü, hangi Native sistemlerine dayanacağı, hangi dil yeteneklerini sınayacağı: uzun akışlar `wait` D, kayıt/liste B, ekranlar). Şimdilik yalnız not; bu fikir için kod yazılmaz, önce Free Company 3. tur ve S3.

## Çalışma düzeni ve notlar

- **CodeRabbit CLI** (kalıcı ekip üyesi): kod dosyası değişen her turun sonunda `coderabbit review --agent --committed --base-commit <başlangıç> --gate major` (kota: `coderabbit usage`, saatte 10); `.md`/belge turlarında çalıştırma. Karar matrisi `AGENTS.md`; `.coderabbit.yaml` esnek/ucu açık. Antigravity **kendi kotasını okuyamaz**, CodeRabbit kotası okunur.
- **Okuma sırası (gerekirse):** `docs/meclis/v2/SABAH.md` → `KARAR.md` → `DIL_V1.md` → `docs/ROADMAP.md` → `SINAVLAR.md`. Belge haritası `docs/HARITA.md`; haritasız belge `cargo test`'i kırar.
- **Dokunma:** `examples/alex/*.uw` (sahibinin dosyaları), `docs/VISION.md`, `.evrim/config.json`, `scripts/`, `Module_system 1.171/`, L&D atlas klasörü (P kör sınavı).
- **Depo ve push:** `origin` = `github.com/RobloxPro1453/uw-lang`, yerel `master` → uzak `main`; testler yeşilken `git push origin master:main`. Yeni oturum önce `git status` (CHECKUP'ta sahibinin elle yazdığı sonuç satırları olabilir; ezme).
