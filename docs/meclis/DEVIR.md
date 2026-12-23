# Devir (2026-12-23; release alınmadı)

Okuma sırası: bu dosya → `docs/BILGI_DIZINI.md`. Ölçüm standardı: `docs/bilgi/ilerleme-yuzdesi.md`.

## Şu an (2026-12-23; sahibi "dur" dedi, yarım iş yok)

Yedi Opus cephesi yerel `main`'de birleşti; çalışan ajan yok. **İkinci dalga (ekran, editör 2, hız) ve bulut düzeltmesi HENÜZ YAYINLANMADI**
(sahibi "kaydet, sonra yayınlarız" dedi). GitHub'daki son yayın `650d12d6`, bulutu kırmızı: tek neden `no_native_names` (`traps.rs`'te elle yazılmış ad), yerelde düzeldi.
Birleşmiş hâlin testleri yerelde yeşil (uw_core, uw_decomp, uw_sim, uw_cli, editör JS, clippy; Native 12.815 aynı). **İlk iş:** filtreli yayın (`py/yayin.py`; geçici klasör önceden var olmalı), sonra bulutun sonucu.

| Cephe | Kod | Açık kalan |
|---|---|---|
| Görev, konuşma | `uw_core/src/pascal/quests.rs`, `uw_decomp/src/project/talk.rs`, parçalar `inn`/`guildjob`/`companion` | |
| Tuzaklar, kayıt bozma, `--with` | `kit-meta/traps.toml`, `uw_core/src/native/traps.rs`, `uw_cli/src/traps.rs`, `uw_decomp/src/merge.rs` | gerçek büyük iki modla denenmedi |
| Yaşayan taklit | `uw_cli/src/play/{map,fight}.rs`, `uw_sim/src/fidelity.rs` | hız, görüş, hasar kaba tahmin; robot savaşı oynamıyor; kaçma, `release`, `answer`, takviye testsiz |
| Editör | `uw_cli/src/lsp/{complete,index,mend,nav,code}.rs`, `tests/lsp_pascal.rs` | VS Code ve Zed'de elle denenmedi; `column`/`row`/`page`/`by`/`under`/`empty` önerilmiyor (`screens.rs` `BLOCKS`) |
| Ekran | `uw_core/src/pascal/screens.rs`, parça `ledger` | çerçeve, başlık sözü, uzun yazıyı sarma ve kaydırma yok; ekran açıkken bayat kalanlar: `{}`'siz fonksiyon etiketi, işaret kutusunun yazısı, `tip`, `color`, `at`, değişkene bağlı resim |
| Hız | `UW_PACE=1` her adımın süresini yazar | kazanç küçük (build 6,6 → 6,3 sn). "Anında" için: disk önbelleği (atlas, kayıt başına derleme), `extract::all`'ı paylaşmak |

Ayrıca: `var motto: text;` kayıtta kalır (`uw_text_<ad>` adlı gizli askerin adı, `project/source.rs`); `if Fonksiyon(x)` gerçekten sorar
(`native/read/own.rs` `asked`); `key.x` ile sorulan tuş doğru işleme gider (`key_asked`); UW'nin kendi sözleri `kit-meta/easy/language.txt`,
işlemlerin İngilizcesi `kit-meta/easy/op-meanings.txt`. Bir mod yeni kayıt ekleyince eski numaralar yerinde kalır (`load.rs` `last_order`, `order.lock`).

**Oyunda sınanacak varsayımlar** (`examples/tryout`, CHECKUP'ın başı): menü yazısı seçenekten sonra tazeleniyor mu; dinlenince menü geri geliyor mu;
ekranda iki kaydırmalı liste (üç listeli eski deneme sayfası oyunu çökertmişti, nedeni bilinmiyor; üçüncüsü hata veriyor).

**Sıradaki büyük adımlar:** (1) sahibinin tek oturumluk denemesi (en büyük borç); (2) derleme önbelleği; (3) savaşan robot; (4) ekranın kalanı ve editörde ekran sözleri;
(5) `uw explain`'in uçbirimde hâlâ Türkçe olan kit notları.

## Buradan devam (2026-12-22 gecesi, limit sıfırlanınca ilk oturum)

**Yön (sahibi, bu gece, kesin):** "biz tercüman mıyız … derleyiciyi, ekosistemi geliştirmek … her şeyi yapacağız". Başkasının modunu
çevirmek/decompile etmek **iş değil**, önerme de. `uw new` (Native yazısı) bitmiş temel; yalnız bozulursa onar. Her turdan önce sor:
"Bunu yapınca modcu yeni ne yapabilecek?" Kaynak: `docs/VISION.md` son bölüm.

**En verimli yöntem (bu gece kanıtlandı):** UW ile küçük, gerçek bir parça yaz (`pieces/`), dilin takıldığı yeri derleyicide kapat, parçayı
`.play` testiyle bırak. Üç küçük parça dört dil eksiği ve iki gerçek hata buldurdu.

Bu gece bitenler: `uw add` (`uw_cli/src/add.rs`: hazır parça, klasör, git), parçalar `bank`/`trainer`/`courier`/`ferry`, adlı liste (`const ports = [...]`,
`native/read.rs` `parse`), `every 7 days`/`2 minutes` (`records/form.rs` `trigger`), menü etiketlerinin değerleri çakışmıyor
(`readable.rs` `on_screen`), `uw play` modun `var`'larını tanıyor (`play.rs` `own_var`), `uw explain` modun içinde (`whereis.rs`), `Player.gold := 500` (`able`), `for x in [A, B]`.

**Geliştirme planı (sahibi, 2026-12-22 gece: "eklenecek şeylerin planını yap … mükemmele yaklaşalım her açıdan … durma").** Tek konuya
saplanma; her başlıktan sırayla bir adım. "Bitti" = parçası ya da testi var.

| # | Açı | Yapılacak | Bitti sayılması |
|---|---|---|---|
| 1 | Ekran | `screen`/`hud` (yazıldı: `pascal/screens.rs`, `play/drawn.rs`); taşan/üst üste binen parça hata (`Screen::fits`); sonra: iki sütun, sekme | `investor` parçası, uyarı testi, oyunda deneme |
| 2 | Görev | `CarryLetter.start(…)`, `.finish`, `.fail`; görev kartında `on start/finish/fail` | `courier` böyle yazılır |
| 3 | Hata mesajı | modcunun sık yanlışlarını topla (eksik `end`, `=`/`:=`, yanlış ad, yanlış tür), her biri satır + ne yazmalı | yanlış örneklerin listesi test olur |
| 4 | Hazır parça | `caravan`, `challenge` yazıldı; sırada han, lonca işi, yoldaş sohbeti (konuşma ağacı) | her biri `.play` ile geçer |
| 5 | Editör | kalıplar yeni dille yazıldı (21, testte derlenir); sırada `uw add`/`uw explain` bilgisi, `Player.` sonrası modun kendi yordamları, kaydedilmemiş dosyadaki adlar | sunucu testi |
| 6 | Öğretim | `docs/guide.md` yeni dille yazıldı (testte derlenir), eskisi `guide-classic.md`; Türkçesi `docs/kilavuz/REHBER.md` (`py/kilavuz.py`); sırada liste satırları, diziler, `.play` dili bölümleri | örnekler testte derlenir |
| 7 | Taklit | `uw play` kovalama ve savaşı da oynasın | kervan parçası baştan sona denenir |
| 8 | Hız | büyük modda `uw build` ve editör süresi ölçülüp en yavaş adım düşürülür | önce/sonra sayısı |

**Dış inceleme (sahibinin ChatGPT'ye yaptırdığı, 2026-12-22; koda bakılarak tartıldı):**

| Madde | Karar |
|---|---|
| `uw test` bilmediği işlemi söylemiyor | doğru, daha da fazlası: tanınmayanlar da kayboluyordu. **Yapıldı** ("Not verified", `robot.rs` `not_verified`) |
| Kapsam ölçüsü | doğru. **Yapıldı** (kaç seçenek/konuşma/yordam); koşulun iki yanı ve birden çok tohum açık |
| Yeni kayıt türleri oyunda denenmedi | doğru, en büyük borç. Tek bir deneme modu hazırlanır, sahibi tek oturumda oynar |
| Simülatörde işlemin sadakat sınıfı | doğru. **Yapıldı** (`uw sim --list`: exact 469, rough 271, no_effect 321) |
| Motor tuzakları derlerken söylensin | doğru; `kit-meta/anlam/tuzaklar` -> uyarı, önce yalnız çökme kanıtı olanlar. **Yapıldı** (`traps.toml`) |
| Kayıt kırılınca hangi kayıt, ne bozulur | doğru; `build.rs` `KAYIT KIRAR` raporu ayrıntılansın. **Yapıldı** (kayıt, satır, ne yapmalı) |
| `--with` gerçek mod çiftleriyle denensin | kısmen; başkalarının modunu çevirmek iş değil. Çatışmada sessiz kalmasın, yeter. **Yapıldı** |
| Kalan 245 ham satırı sınıfla | hayır: Native yazısı bitmiş temel |

Oyun denemeleri (`docs/CHECKUP.md`) sahibinin işi; hiçbiri geçti sayılmaz.

Yürütme notları: yayın `py/yayin.py` ile (yerel `main` doğrudan push edilmez), sonra bulut testini bekle. `docs/CHECKUP.md` ve
`examples/merchant/main.uw` sahibinin elindedir, commit'lenmez. Haftalık gerçek limit yalnız `get_usage`'dan okunur; kanca uyarısı yanlış.

Kod yerleri: `uw_sim/src/{known,ready,globals,slots,shared}.rs` (blok bir kez hazırlanır; işlemin adı enum), `uw_cli/src/play/{robot,balance}.rs`, `uw_cli/src/{compare,source,fields,uw_names}.rs`, `uw_core/src/native/read/own.rs`, `uw_core/src/pascal/fields.rs`.

Dilin önceki eki: yazı veren fonksiyon (`function Rank(x: Troop): text;`; plain metinde `rank_to_s0`, `native::text_answer`, `Things::text_script`), türlerin anlamı (`place: Town` -> plain `var place = party`), `pascal/loops.rs` (`while`, `repeat`, `case`, `break`, `exit`, `inc`), hata satırları (`pascal::read_lines`, `Extended::reads`). Döngüden çıkış Native'in kendi yolunu kullanır; oyunda denenmedi.

## En son (2026-12-22): kitsiz derleme, mod açma ve birleştirme, `extend`, kendi kart türü

- Pascal projesi kiti kullanmaz: `uw_decomp/src/txt/write.rs`. Karşılaştırmak için `UW_WITH_KIT=1`.
- `uw new x --from A --with B`: `uw_cli/src/base.rs` (`.base/` tablolar, `from.txt` mod klasörleri, birleşik `module.ini`; ikinci modun dosyaları kurulumda gelir), `uw_decomp/src/merge.rs` (Native'e göre üç yönlü; çakışan yerde ilk mod kalır ve söylenir). İki mod aynı yeni slot numarasını kullanırsa uyarı yok.
- `extend <kart> Ad;` düz metinde, okumadan önce yerine konur; hatalar modcunun satırına çevrilir (`Extended::said`). `card Tür(a, b := 1);` Pascal metninde açılır (`pascal/cards.rs`), satırları `Extended::lay` ile tarife bağlıdır. Editör sunucusu ikisini de bilir.
- Değişen kaydın yazmaç denetimi `native/read.rs` `settled`: menünün seçeneklerine bıraktığı adlar (`Exact::kept`) yerinde kalır. Deneme yolu: her menü/betiğe `extend` ile satır ekleyip `uw new --check .` (827/827).
- `uw play`: `uw_cli/src/play.rs`, `uw_sim/src/host.rs`; oyundakiyle aynı olduğu kanıtlı değil.

## Son biten iş (2026-12-22): Pascal ve kartlar

- Tasarım ve plan: `docs/DIL_PASCAL.md` (sahibi onayladı, tam yetki verdi). P1–P4 kodu bitti, P5 (yüz kodu dışında) ve P6'nın şehir/kale/köy/yoldaş kartları da; hiçbiri oyunda denenmedi. **Sıradaki:** kalan kart türleri (asker, eşya, görev, savaş), yüz kodu, bilinmeyen bağ uyarısı. `--empty` bırakıldı.
- Resim ve ayar: `project/extras.rs` (yazıdan ayırır), `uw_cli/src/extras.rs` (doku, BRF, `module.ini`, `.sco` kopyası).
- `*.uw` (Pascal) → `project/source.rs` düz metne çevirir → kanıtlı arka uç. `.uw/native.things` çıplak adların türünü tutar.
- Kart: `project/cards.rs` (`take` alanı olmayan satırları ayırır, `partners` sıralı listeler, `start` başlangıç değerleri, `of_native` Native kartlarına yazar), `project/place.rs` (grup içine yerleştirme, kayan numaralar). Yeni bağ eklemek = `kit-meta/links.toml` satırı.
- Karttaki değer Native'inkiyle aynıysa kart susar, betikte yapılan değişiklik geçer; farklıysa kart kazanır.
- **Açık (P4):** kitapta olmayan bağ için uyarı yok; modcunun kendi kart türü; numaralı yazmaç artıkları (reg 659, s 2299, pos 1050).
- Kapsam tabanı (1.734 grup, `py/silent_links.py`) ve sıralı liste taraması (`py/parallel_lists.py`) yeniden üretilebilir.

## Önceki iş (2026-12-20): yazı Module System'e benzemiyor

- `uw new` artık `native_text = 3` yazar: konuşma ağacı (`project/talk.rs`), numarasız harita olayları (`project/moments.rs`), UW adları (`uw_atlas/src/speech.rs`), `fn`/`mission` (`project::kind_said`), `spawn` satırları (`records/form.rs`). Kanonik metin ve `.uw/native.sums` eski adlarla (`script …`) kalır.
- Sürüm 2 projeler değişmeden okunur; yeni kelimeler yalnız `Atlas::speaks()` iken ayrılmıştır.
- 32/32, kitin kendi derlemesiyle karşılaştırıldı. Hâlâ numaralı yazmaç ataması: 4080, `require`: 1014 (kısaltılabilir).
- Konum yazmaçları: `ui(x).position = (10, 700)` (718 satır; `write.rs` `placed`/`place_free`, okuyucu `read.rs` `place_at` boş `pos53..59`'u kurar). Bloğun kendi kurduğu konum adlı, betiklerde de: `tidy::Registers` konumları izler (`reads_first` eksen eksen, `needs`, `touches`, `after`; numarası hesapla bulunan konum varsa ad verilmez), `shape::nicknames` ad verir. Kalan `posN` 1.302: iki kod parçasının birbirine verdiği konumlar, gerçek anlaşma; motorun okuduğu `game_*` betikleri dahil. `==0/1` kalanları gerçek sayı (`cheat_mode` 2 ve 3 de olur). **Sıradaki dil işi:** betiğin konum döndürmesini/almasını adla söylemek (`fn` parametresi gibi), `require` (yaklaşık 1.000).
- Projenin eklediği kayıt birbirini adla gösterir: numara yerine `form::own_ref` durur, `load.rs` sonda koyar; var mı diye `readable.rs` `record` bakar. Yalnız bitlerin en altındaki parça (`icon`) böyle olabilir.
- Sahibinin PATH'indeki `uw` (`%LOCALAPPDATA%\UW\bin\uw.exe`) release alınmadığı için kendiliğinden yenilenmez: dil değişince yerel derlemeyi terminal paneliyle oraya kopyala (eskisi yanında `uw-0.3.1-yedek.exe`).
- `examples/merchant/main.uw` ve `docs/.assets/` bu işin değil, commit'leme.

## Şu an durum (2026-12-20: odak derleyici)

- **Studio rafta** (VISION 2026-12-19): `studio/` klasörüne dokunulmaz. Son hâli `a7c4c1df` (5 sayfa, eski editörler
  silindi); kalan hatalar CHECKUP'ta.
- **Yayın:** Studio değişiklikleri GitHub'a gitmez. Sonraki filtreli yayında `studio/` yerelden değil, `origin/main`'deki
  hâlinden alınır (bulut CI o klasörü derliyor). Son yayından beri yerelde kalan Studio commit'leri bu yüzden yayınlanmaz.
- **İlk öncelik (sahibi):** Native'in tamamı okunaklı UW, modcu yerinde değiştirir (VISION 2026-12-19).
- **Akış:** `uw new <mod>` → klasörde Native'in tamamı → Zed/VS Code'da değiştir → `uw build`. N2–N7 bitti (N1'in hız kısmı açık).
  Kod: `uw_core/src/native/` (dil), `uw_decomp/src/records/form.rs` (kayıt biçimi), `uw_cli/src/readable.rs` (yaz, kanıtla,
  oku). `uw.toml` `native_text = 3` (önceki: 2) yeni yazıyı belirtir; eski dökümler eski okuyucuyla derlenir. Ölçü: `uw view --measure`.
- **Sıradaki iş:** sahibinin oyun denemesi (CHECKUP üstü), sonra N8 (eski ön yüzü silme), başka modları bu yazıya çevirme.
  Silinen kayıt listede yer tutar, kullananlar satırıyla söylenir (`project/removed.rs`). Birleşik satırlar: `native/tidy.rs`.
  Editör: `lsp/native_text.rs` + `editors/tree-sitter-uw`. Yayın ağacı artık `python py/yayin.py` ile kurulur (dosya silmeden, yalnız git nesnesi; `origin/main` üstüne
  düz commit, force-push yok). Eski Studio'nun GitHub kopyasına yalnız derlenmesi için 2 satır + `Cargo.lock` uyduruldu. Sürüm 0.4.0 GitHub'da duruyor; **release alınmadı** (sahibi, 2026-12-20).
- Zed eklentisi: `960dcf82`; sahibinin Rebuild denemesi bekliyor.

## 2026-12-18 denetimi

- **Dal ve yayın:** Yerelde tek ana dal **`main`** (tam iç geçmiş; eski `gemini/buyuk-tur` buna yeniden adlandırıldı, eski `master`
  onun atasıydı, silindi; `main`'e birleşmiş 54 eski ajan/şerit dalı silindi). GitHub `origin/main` **ayrı, filtreli yayın
  geçmişidir** (iç belgeler/ajan klasörleri yok) — yerel `main` ona doğrudan push edilmez (geçmişler ilişkisiz, iç dosyalar
  sızar). Yayın yordamı aynı: taze klon → index-filter → `docs/bilgi/anlam`+`maden`+`ilerleme-yuzdesi.md` geri ekle → tek
  commit → force-push `HEAD:main`. Eski tek-commitlik yerel yayın artığı `backup/eski-yayin-main` etiketinde. `main`'e
  birleşmemiş 155 eski dal (`cv/T-*`, `wip/*`, `port/*`, `backup/*`, bir `worktree-agent-*`) dal listesinden kalktı ama
  kaybolmadı: `refs/arsiv/<eski ad>` altında (`git for-each-ref refs/arsiv`).
- **Disk:** `target/debug` ve `studio/src-tauri/target/debug` (~96 GB derleme önbelleği) silindi; ilk yerel derleme uzun sürer.
  Bayat `target/release/uw.exe` silindi (release yalnız bulutta).
- **Bu turda düzelenler:** (1) Menü `mesh_name` yuvasına `mesh_` öneki yazılıyordu → oyunda `get_object failed for mesh:
  mesh_pic_camp` (sahibinin Harita Editörü denemesi); `lower/items.rs` kaynak adını yazıyor, golden `menu_flags` yeşil;
  alex `map_locations.uw` arka planı `on enter { game.background_mesh = … }` ile kuruyor. (2) Studio'da silme artık Geri
  Dönüşüm Kutusu'na (`trash` crate, yalnız Windows; kutu reddederse hiçbir şey silinmez), test yeşil. Oyunda tekrar: CHECKUP üstü.
- **Denetimde kapananlar:** A6.0, C6.2, C6.3, D1k, L5 (kodla doğrulandı); B0.4, B0.6, D4k, L4 kısmi notlu. Studio `unwrap()`'ları
  hepsi testte (iş yok). README ölçüleri zaten güncel (%57,1 / %95,4).
- **Ertelenen küçük işler (sıradaki turda):** C1.1k (importsuz `features/` → hata; ön koşul tamam: alex ve company artık
  import ediyor; ama eski fikstürleri ve `core_build` "no import" testini kırar, birlikte göç), D4k rapor satırı, E5 deneyi
  (`s68+`/`pos64+`), L4 VS Code LSP istemcisi, `uw coverage` yeniden ölçümü (bulutta).
- **Sıradaki:** (1) Sahibinin oyun turu (A6 deneyleri, A8 saha hataları; altın hücre hâlâ 3) — v1'in asıl darboğazı;
  (2) yukarıdaki ertelenen küçükler; (3) G eski ön yüz emekliliği; (4) J `assets/`; (5) M; (6) amiral gemisi `examples/merchant`.

Eski bölümler (2026-12-11 → 2026-12-16 durumları, Tur 2–25 kayıtları, öncelik sırası): `docs/arsiv/devir-2026-12-16.md`.
