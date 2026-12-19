# Studio Çeviri Atölyesi (Yerelleştirme) Tasarımı — S12

> **Görev:** S12 [T] P0 — Çeviri paneli: gerçek yerelleştirme tasarımı · **Durum:** ONAY bekliyor (tasarım önerisi; kod yazılmadı, uygulama S13'ün işidir).
> **Tarih:** 2026-12-19 · **İnceleme yöntemi:** yalnız salt okuma; hiçbir kod/örnek/kit dosyası değiştirilmedi, `cargo`/`npm`/Tauri penceresi çalıştırılmadı (tek istisna: belge haritası testi `cargo test --test docs_map -p uw_cli -q`, sonucu `bitti/S12.md`'de). Davranış iddiaları statik kod okuması ve yerel veri örneklerinin bayt/satır sayımına dayanır; gerçek Studio penceresinde uçtan uca denenmedi, oyunda denenmedi.
> **Kaynaklar:** `docs/bilgi/studio_denetim/genel_yapi.md` (#4 ve §3.2-D), `studio/src/panels/translate/index.tsx`, `crates/uw_cli/src/build_project.rs` (görev metnindeki `studio/src-tauri/src/build_project.rs` diye bir dosya **yoktur**; çeviri kısmı CLI'dadır), `crates/uw_cli/src/{tr,find,rename,new}.rs`, `crates/uw_decomp/src/project/mod.rs`, `docs/acikkaynakarastirma/ozet_ekosistem.md` §3.6/§4.1-G5-G6/§6-C, `docs/acikkaynakarastirma/repolar/{tolgee-platform,weblate,warband-l10n,i18next,react-i18next}.md`, `docs/acikkaynakarastirma/notlar/17-license-i18n.md`, `docs/bilgi/diyaloglar-ve-ceviri.md`, `docs/HARITA.md`, `Module_system 1.171/process_dialogs.py` (salt okuma).
> **Biçim kanıtı nereden:** `Module_system 1.171/` bir Module System kaynak kitidir; içinde `languages/` klasörü yoktur. Biçim gözlemleri depoda **izlenmeyen** yerel kopyalardan yapıldı (`git ls-files` bu üç klasörde 0 dosya verir): `denememod/denememodum3/languages/` (9 dil × 14 CSV), `warband-opensource-mods/mods/09-between-empires/languages/` (en/es/ru/tr), `.../06-the-last-days/Languages/` (39 dil klasörü, 586 CSV), `warband-opensource-mods/Light&Darkness - Heroes of Calradia1.040 TR/languages/`, `yardimciolabilir/WSE2-Releases-master/WSE2-Releases-master/Warband/languages/`. Bu dosyalardan **metin kopyalanmaz**; testte sentetik fixture ve depodaki `crates/uw_cli/tests/fixtures/tr/menus.csv` kullanılır.
> **Lisans özeti:** Tolgee OSS çekirdeği Apache-2.0, `ee/` + `webapp/src/ee` EE License v1 → yalnız iş akışı/veri modeli fikri, kod alınmaz (`repolar/tolgee-platform.md:26-30`). Weblate GPL-3.0-or-later → yalnız fikir, tek satır kod/şablon/belge kopyası yok (`repolar/weblate.md:29-34`). `warband-l10n` lisanssız → yalnız biçim gözlemi; kod ve CSV metinleri kopyalanamaz (`repolar/warband-l10n.md:25-29`). i18next/react-i18next MIT yalnızca **Studio arayüzü i18n** adayıdır, mod içeriği çevirisinden ayrıdır (`ozet_ekosistem.md:155-156,187`); bu tasarım ikisini karıştırmaz. Bu belge hiçbir üçüncü taraf kodu önermediği için `THIRD_PARTY_NOTICES.md` değişikliği gerekmez.

---

## 0. Karar özeti

1. **Bugünkü panel bir yerelleştirme atölyesi değil, kayıt metni tarayıcısı/düzenleyicisidir** (§1): dil seçimi, `languages/<dil>/*.csv`, eksik/eskimiş takibi, sözlük, toplu içe/dışa aktarma yoktur; yalnız kayıt alanlarındaki "insan metni" sezgisel çıkarılır, kopyalanır ve UW kaynağına tek alan olarak yazılır.
2. **Hedef mimari:** Çeviri paneli iki sekreli bir **atölye** olur: (a) birincil **Diller (CSV)** görünümü — `languages/<dil>/*.csv` dosyalarını kaynak/hedef/durum/bağlamla düzenler; (b) **Kayıt Metinleri** sekmesi — bugünkü 3 sütunlu akış aynen korunur (eski kullanıcı kaybetmez), kayıt alanı yazımı `tables` kanonik yoluna bağlanır.
3. **Kanonik metin `languages/<dil>/*.csv` ve `.uw` içindeki `name_<kod>` satırlarıdır.** Durum, kaynak özeti, sözlük, TM, yorum ve geçmiş gibi oyunun okumadığı meta veri `languages/` **dışında**, `<proje>/.uw-studio/ceviri/` altında tutulur — çünkü `uw build-project`, `uw find`, `uw rename` ve Studio Referanslar'ı `languages/**/*.csv` altındaki **her** CSV'yi işler (`build_project.rs:841-869`, `find.rs:87-98`, `rename.rs:557-574`, `workspace_tools.rs:99-175`); oraya konan yedek/meta CSV'si oyuna kopyalanır ve aramaya karışır.
4. **Kaynak metni anahtara bağlayan bir çıkarıcı (`uw tr`) bugün yoktur.** Yeni `uw tr` komut ailesi (`stats`, `export`, `import`, `check`, `context`) Studio arayüzünün de veri kaynağıdır; anahtar şemalarından diyalog kimliği kitin `process_dialogs.py:140-160` kuralıyla aynı olmak zorundadır (altın testle kanıtlanır).
5. **Durum modeli Tolgee OSS'den fikir alır** (`UNTRANSLATED / TRANSLATED / REVIEWED / DISABLED` + türetilmiş `OUTDATED`; `repolar/tolgee-platform.md:17,35`): durum CSV'den ve meta veriden türetilir; `;` ile devre dışı satırlar `DISABLED` sayılır ve **olduğu gibi korunur**. Eskimişlik, her birimin kaynak metin özeti (`source_hash`) güncel kaynakla karşılaştırılarak bulunur; baseline yoksa "eskimiş" denmez, "kaynakla doğrulanamadı" denir.
6. **Veri kaybı frenleri:** tüm yazımlar atomik (geçici dosya + ad değiştirme); içe aktarma öncesi `--dry-run` fark raporu, uygulama öncesi `.uw-studio/ceviri/yedekler/` altına zaman damgalı yedek; dokunulmayan satırlar bayt bayt korunur (BOM, CRLF, son satır sonu yokluğu, `;` yorumları, `|` içeren metin, `uimain` `|"` değerleri); UTF-8 olmayan dosya sessizce dönüştürülmez, uyarıyla salt okunur işaretlenir.
7. **Kapsam aşamalı:** S13 (P0) çekirdeği uygular: Rust biçim okuyucu/yazıcı + `uw tr` çekirdek komutları, dil matrisi, düzenleme, `name_<kod>` köprüsü, Warband CSV + iki dilli CSV + JSON içe/dışa aktarma, temel denetimler, sözlük MVP, yedek/atomiklik. TM/geçmiş/yorum/PO-XLSX/ekip akışı/MT sonraki fazlardadır (§10, §11); her fazın "yapılmayan" maddesi raporda gerekçesiyle yazılır.

---

## 1. Bugünkü gerçek durum (var / yarım / yok)

| Alan | Durum | Kanıt (dosya:satır) | Gerçek |
|---|---|---|---|
| Çeviri paneli kabuğu | **Var** | `studio/src/panels/translate/index.tsx:1-6, 440, 971-1663` (1.663 satır, tek dosya); `store.tsx:16-42` PanelKind; `domains.ts:42` | 3 sütunlu "tablo seç → kayıt bul → metin gör/kopyala" akışı (`index.tsx:1-6, 1128`). `ROW_CAP = 300` (`:15, 1388`), 12 metin tablosu (`TEXT_TABLES`, `:248-261`), varsayılan tablo `strings` (`:551-558`). |
| "Çeviri" kavramı | **Yanıltıcı** | `index.tsx:102-187, 203-217` | Ekranda çeviri değil **kayıt alanı** vardır: tırnaklı/boşluklu dizeler `extractHumanFields` sezgisiyle "insan metni" diye çıkarılır (`:102-187`), etiket "Ad/Açıklama/Metin N" olur (`:37-43, 172-184`). Durum çipi yalnız `boş` / `metin var` (`:203-217`); istatistik yalnız "insan metni bulunamayan kayıt" sayısıdır (`:738-744`). Dil, hedef dosya, çevrilmemiş/eskimiş kavramı yoktur. |
| Kayıt metni yazma | **Var (ayrı yol)** | `index.tsx:798-866` (`api.saveRecordText` çağrısı `:822`); `studio/src/api.ts:376-383`; `studio/src-tauri/src/commands.rs:3045-3135` (`save_record_text_inner`), `3137-3147` | UW kaynağında tek `.uw` alanının dize sabitini çapa (kayıt başlığı + alan adı) ile değiştirir; çapa 0 ya da >1 eşleşirse **reddeder** (`commands.rs:3113-3134`); atomik yazar (`:3037-3043, 3128`). Aynı anda tek kayıt kilidi UI'da (`index.tsx:803-805`); önizleme `replaceFieldToken` ile yerel güncellenir (`:68-94, 830-842`). Decompile kaynağı salt okunurdur (`index.tsx:1-6, 802`). |
| `name_<kod>` (kaydın dile özgü adı) | **Yok** | `crates/uw_decomp/src/project/mod.rs:315-326, 328-371`; `build_project.rs:645-670, 811-839, 910-953` | `.uw` kaydında `name_tr "…"` satırı vardır ve build'de işlenir; çeviri paneli bu satırları ne görür ne yazar (`save_record_text` yalnız kayıt şeması alanını arar). |
| `languages/<dil>/*.csv` okuma (CLI) | **Yarım** | `crates/uw_cli/src/tr.rs:9-32` | Yalnız Native `languages/tr` klasörünü okuyup `uw explain/browse/graph --tr` metinlerinde kullanır (`tr.rs:37-48`; `model.rs:509`). Sözleşme: ilk `|` bölünür, BOM ve `\r` atılır, `|` içermeyen/boş satır atlanır, yinelenen anahtarda ilk kazanır; **`;` yorumu özel işlenmez**, UTF-8 olmayan dosya `from_utf8_lossy` ile bozulabilir (`tr.rs:20`). |
| `languages/` yazma / kurulum | **Var (build hattı)** | `build_project.rs:653-757, 759-1021, 1365-1369` | `uw build-project` kurulumda projenin `languages/` klasörünü staging kopyasıyla değiştirir (atomik swap `:729-756`); her `.csv` satırını işler (`:841-869`): yeniden adlandırılmış kaydın eski adlı çeviri satırını **atar** (`:890-897`), şehir sonekini değiştirir (`:898-902, 989-1001`), `[languages.<kod>] strip_suffix/add_suffix` uygular (`:912-973`), `name_<kod>` satırını CSV'nin üstüne yazar (`:938-943`); eksik `name_<kod>` için CSV'ye `id|metin` satırı **ekler** (`write_missing_names`, `:813-839`; sonuna `\n` ile, `:834`). Projede `languages/` yoksa Native'inkini filtreli kopyalar (`:717-725`). `uw new --from native` Native `languages/` klasörünü aynen kopyalar (`new.rs:44-60`). |
| Studio tarafından `languages/` kullanımı | **Kısmi (arama)** | `studio/src-tauri/src/workspace_tools.rs:99-175` | Referanslar paneli `.uw` + yalnız kök `languages/**/*.csv` ham satır arar (`:164-174`); çeviri paneliyle bağlantısı yoktur. |
| UI: dil seçimi, dil matrisi, eksik %, filtre | **Yok** | `index.tsx:440-508, 971-1128`; `genel_yapi.md:75, 228` | Dil seçici yok; yalnız tablo/kayıt araması var (`:746-753`). Durum çubuğu çeviri doluluğu gösterilmez (`genel_yapi.md:188` hedef). |
| Emsal araçlardaki iş akışları | **Orta** | `ozet_ekosistem.md:167-172,186`; `genel_yapi.md:125` | Durum/inceleme, TM, sözlük, yorum/geçmiş, toplu işlem, biçim adaptörleri, `ui.csv/uimain.csv` dahil tam kapsam, şablonla birleştirme yok; `warband-l10n` biçim gözlemleri dışında bir şey yok. `uw tr export/import` diye bir komut da yoktur (CLI komutları `main.rs:255-298`). |
| Ön yüz test altyapısı | **Yok** | `genel_yapi.md:20, 239`; `store.tsx:99` | Vitest/Playwright yok; S13 UI kabulü `npx tsc --noEmit` + gerçek pencere dumanıyla sınırlıdır; çekirdek mantık Rust'ta test edilir. |

**Özet:** Var olan değerli parçalar: (1) build hattının dil filtreleme/kurulum kodu, (2) `.uw` içi `name_<kod>` ve `uw.toml [languages.<kod>]` desteği, (3) panelin eski kayıt-metni akışı ve yazma sözleşmesi, (4) Referanslar'ın `languages/` araması. Bunlar korunur; yeni atölye bunların **üstüne** dil/CSV katmanını koyar.

---

## 2. Warband `languages/<dil>/*.csv` biçimi (kanıtlı)

### 2.1 Dosya düzeni

- **Mod katmanı:** `Modules/<Mod>/languages/<dil>/*.csv` — 14 mod dosyası: `dialogs`, `factions`, `game_menus`, `game_strings`, `info_pages`, `item_kinds`, `item_modifiers`, `parties`, `party_templates`, `quests`, `quick_strings`, `skills`, `skins`, `troops`. Kanıt: `denememod/denememodum3/languages/` 9 dil (`cns, cnt, cz, de, es, fr, hu, pl, tr`) × 14 CSV; `warband-opensource-mods/mods/09-between-empires/languages/{es,ru,tr}` 14 dosya; `warband-l10n.md:18` `_base/` 14 dosya sayar.
- **Arayüz katmanı:** oyun kökü `languages/<dil>/{ui,uimain,hints}.csv` (`warband-l10n.md:18-19` `_base_common/` 3 dosya). Mod klasörlerinde de görülür: `09-between-empires/languages/en/{hints,ui,uimain}.csv`; `06-the-last-days/Languages/en/{hints,ui,uimain}.csv`; `Light&Darkness…TR/languages/tr/` 14 dosya + `hints.csv`.
- **Ek/özel dosyalar:** WSE2 hedefi kendi `languages/<dil>/wse2.csv` dosyasını getirir (`yardimciolabilir/.../Warband/languages/tr/wse2.csv`; 11 dilde). `06-the-last-days/Languages/` içinde `_base/`, `_base_new_language/` gibi kaynak şablon klasörleri de bulunur — bunlar oyun dil klasörü değildir, panel bunları "dil" saymamalıdır (yalnız tanınan dil kodu klasörleri + `uw.toml [languages.*]` + açık kullanıcı seçimi).
- **Tasarım kuralı:** Tanınan 17 dosya adı dışında kalan CSV'ler (ör. `wse2.csv`) "Diğer" altında yine düzenlenebilir ve **her zaman** kopyalanır/korunur; yeni dosya adı uydurulmaz, bilinmeyen dosya silinmez.
- **Arayüz dosyalarının yeri [doğrulanamadı]:** Mod klasörüne konan `ui.csv/uimain.csv/hints.csv` dosyalarının oyun tarafından modda mı yoksa yalnız oyun kökünde mi okunduğu bu görevde oyun denenmeden kanıtlanamaz. Tasarım: proje klasöründe bulunan dosyalar normal düzenlenir; oyun kökündeki paylaşılan `languages/<dil>/` yalnız **kaynak/karşılaştırma** için salt okunur gösterilir, oraya yazmak ayrı açık hedef seçimi gerektirir (varsayılan kapalı). Oyun deneyi adayı §12'dedir.

### 2.2 Satır sözdizimi ve gerçek kenar durumları (ölçülen)

| Kural / durum | Kanıt | Tasarım sonucu |
|---|---|---|
| `anahtar\|metin`; ayırıcı **ilk** `\|`; metindeki sonraki `\|` metne aittir | `tr.rs:10-11, 27`; `build_project.rs:977-984, 1010-1021`; `find.rs:200-206`; test `tr.rs:64-85` (`Merhaba\|dünya` değeri korunur) | Satır = `(önek, anahtar, metin, satır sonu)`; metin ham bayt olarak saklanır, ilk `\|`'den sonrası bütünüyle değerdir. |
| UTF-8; BOM olabilir; CRLF yaygın, LF de olası | `denememod/…/tr/dialogs.csv`: geçerli UTF-8 (`ö` = `C3 B6`), 2719 satırın hepsi CRLF; `game_strings.csv` BOM `EF BB BF` ile başlar; `build_project.rs:978, 1011` BOM'u atlar; `rename.rs:564-571` UTF-8 olmayanı "not UTF-8 text; left unchanged" diye atlar | Dosya başına BOM/satır sonu tespit edilir; dokunulmayan satırlar bayt bayt korunur; değiştirilen satırın kendi satır sonu korunur; yeni dosyada varsayılan: BOM'suz UTF-8 + CRLF (kullanıcı `Native` şablonundan kopyalarsa şablonunki geçerli). [Motorun BOM'suz/CRLF beklentisi oyunda doğrulanmadı.] |
| UTF-8 **olmayan** dosyalar gerçek | 852 yerel CSV içinde 2 geçersiz UTF-8: `denememod/…/es/party_templates.csv`, `06-the-last-days/Languages/ru/uimain.csv`; `find.rs:92-93` atlar; `rename.rs:564-571` atlar + adını yazar; `tr.rs:20` ise `from_utf8_lossy` kullanır (tutarsız) | Panel dosyayı listeler ama **salt okunur / "UTF-8 değil — dönüştürmeden düzenlenemez"** uyarısı verir; hiçbir kaydetme onu yeniden kodlamaz. Dönüştürme aracı P1 aday (kullanıcı onayı + yedek + oyun deneyi). |
| `;` ile başlayan satırlar: yorum ya da devre dışı giriş | `06-the-last-days/Languages/lt/ui.csv:1-6` (`; ui_at_learning_limit\|…` kaynak satırı yorumlanmış); `09-between-empires/languages/ru/game_menus.csv:48-49` (`;mno_urchin\|` boş devre dışı giriş); 852 yerel CSV'nin 393'ünde `^;` satırı var (392'si Last Days, 1'i BE) | `;` satırları **`DISABLED/Yorum`** sayılır, "eksik" sayılmaz, ham haliyle korunur; devre dışı bırakma = etkin satırın başına `;` ekleme; etkinleştirme = kullanıcı açıkça isterse baştaki tek `;` (ve varsa bir boşluk) ile yeni etkin satır yazma; yorum satırında `anahtar\|metin` çözümlenebiliyorsa anahtar listesinde soluk gösterilir. |
| `uimain.csv` içinde `\|"` ile sarılı değerler ve `""` kaçışı | `09-between-empires/languages/en/uimain.csv:89-91` (`DirectXText\|"…"`, `ui_SavegamesText\|"…"`); `06-the-last-days/Languages/it/uimain.csv:64, 89-91` (`\r\n` kaçışlı uzun metin, `""…""` çift tırnak) | Değer ham olarak `\|` sonrasıdır; tırnaklar **sökülüp yeniden yazılmaz** (CSV alıntı grameri uygulanmaz). Görüntülemede okunaklı önizleme istenirse yalnız gösterim katmanında `""`→`"` çözümlenir; kaydetme ham metni değiştirir. `\|"` yerel 852 dosyanın onlarcasında var; kural dosya adına göre değil, satır hamlığına göre çalışır. |
| `_QQ_` (eski Transifex/Joomla bozulması) | `warband-l10n.md:17, 49` (eski araç `"_QQ_" → "` düzeltmesi yapıyordu); yerel 852 CSV'de `_QQ_` geçen dosya **0** | Otomatik düzeltme yok; ileride isteğe bağlı "eski araç bozulması taraması" uyarısı (P2). |
| Yinelenen anahtar | `tr.rs:28` ilk değeri tutar (dosya adı sırasıyla); `build_project.rs` satır bazlı korur | Panel yinelenenleri `DUPLICATE` uyarısıyla listeler; düzenleme ilk etkin satıra gider, diğerleri dokunulmadan kalır. |
| Boş değer | `denememod/…/tr/game_menus.csv` 5 boş, `game_strings.csv` 10 boş değer (satır var, `\|` sonrası boş); `tr.rs:28` boş metni de kaydeder | Kaynak da boşsa "çevrilecek metin yok" (`N/A`); kaynak dolu, hedef boşsa `UNTRANSLATED` (eksik) sayılır. |
| Nokta sonlu türev anahtarlar `.N` | `denememod/…/tr/dialogs.csv` 2719 anahtarın 467'si `.N` (ör. `dlga_center_captured_rebellion:center_captured_rebellion_2.1`); `09-between-empires/…/tr/dialogs.csv` 2805 satırın 469'u; `diyaloglar-ve-ceviri.md:4, 11`; `process_dialogs.py:140-160` `.1`, `.2`… sıra eki | Sıra bağımlıdır; sıra değişince anahtar kayar (`diyaloglar-ve-ceviri.md:11`; `warband-l10n.md:22`). Çeviri asla otomatik yeniden eşlenmez; `ORDER-SHIFT` uyarısı + snapshot (§3.5). |
| Yer tutucular `{…}` / `%s` | `09-between-empires/…/tr/dialogs.csv` 2805 satırın 926'sında `{…}` biçimli token; `06-the-last-days/Languages/lt/ui.csv:3` yorumunda `%s`; `diyaloglar-ve-ceviri.md:10` resmî TR örnekleri | Denetim: kaynak/hedef yer tutucu çoklu kümesi, süslü parantez dengesi ve `%s/%d/...` biçim belirteçleri karşılaştırılır (§7). |
| Dosya boyutu / ölçek | `denememod/tr/dialogs.csv` 399.110 bayt, 2719 satır; `BE tr/dialogs.csv` 1,56 MB; 14 dosyada toplam ~9,8 bin etkin anahtar (`denememod/tr`: 2719+713+2841+462+1371+1204+199+18+65+84+56+12+44+43 = 9.831); `warband-l10n.md:18` ~10,8 bin satır tahmini | Tüm diller belleğe rahat sığar; UI sanallaştırılmış liste + sayfalama ile akıcı kalmalı. Hedef süre S13'te ölçülür (şimdiden sayı vaat edilmez). |

### 2.3 Anahtar aileleri (yerel `denememod/…/tr` sayımıyla)

| Dosya | Anahtar sayısı | Biçim / örnek anahtar (yalnız yapı) | Kaynak bağlamı |
|---|---:|---|---|
| `dialogs.csv` | 2.719 (467 `.N`) | `dlga_<giriş>:<çıkış>` + `.N`; ör. `dlga_center_captured_rebellion:center_captured_rebellion_2.1` | Konuşan, giriş/çıkış durumu, önceki/sonraki satır; kit kimliği `process_dialogs.py:140-160` |
| `game_menus.csv` | 713 (`menu_*` 210, `mno_*` 503) | `menu_start_game_0`, `mno_continue`, `mno_town_1` | Menü kaydı + seçenek sırası |
| `game_strings.csv` | 2.841 | `str_*` (`str_no_string`, `str_yes`) | `strings` kaydı / kullanım yerleri (xref) |
| `quick_strings.csv` | 462 | `qstr_*` (`qstr_Next_Page`, `qstr_0`) | Kısa dizeler; betik/koşul kullanımı |
| `troops.csv` | 1.371 | `trp_*`, `trp_*_pl` | Asker kaydı; tekil/çoğul eşi |
| `item_kinds.csv` | 1.204 | `itm_*`, `itm_*_pl` | Eşya kaydı; tekil/çoğul eşi |
| `parties.csv` | 199 | `p_*` (`p_zendar`, `p_town_1`) | Parti/yerleşim kaydı; şehir soneki kuralları (`build_project.rs:989-1001`) |
| `factions.csv` | 18 | `fac_*` | Fraksiyon kaydı |
| `quests.csv` | 65 | `qst_*` | Görev kaydı |
| `skills.csv` | 84 | `skl_*`, `skl_*_desc` | Beceri kaydı + açıklama |
| `skins.csv` | 56 | `skinkey_*` | Arayüz anahtarları |
| `info_pages.csv` | 12 | `ip_*`, `ip_*_text` | Bilgi sayfası başlık/metni |
| `party_templates.csv` | 44 | `pt_*` | Parti şablonu |
| `item_modifiers.csv` | 43 | `imod_*` | Eşya eki |
| `ui.csv` / `uimain.csv` / `hints.csv` | oyun kökünde / bazı modlarda | `ui_*`, `hint_*`, `DirectXText`, `ui_SavegamesText` | Arayüz etiketi/ipucu; `ui_*` yüzde biçimli olabilir (`%s`) |

> Not: Anahtar adları `trp_`, `itm_`, `menu_`, `mno_` gibi öneklerle Native CSV'lerde gözlenmiştir; UW'nin kendi yazdığı yeni kayıtların/diyalogların motor anahtarları **tahminle değil**, kitin ürettiği `ID_*`/`conversation.txt` çıktısına karşı altın testle doğrulanır (`process_dialogs.py:140-160` diyalog için; menü/seçenek/asker/eşya anahtarları için S13'te kit çıktısıyla eşleme testi zorunlu).

---

## 3. Kaynak/anahtar modeli, eksik ve eskimiş takibi

### 3.1 Çeviri birimi (Unit)

```
TranslationUnit {
  lang: "tr"                 // hedef dil kodu (klasör adı)
  file: "dialogs.csv"        // languages/<lang>/ altındaki dosya
  key: "dlga_start:tavernkeeper_talk.1"
  source: "…" | null         // güncel kaynak metin (İngilizce/kanonik); bulunamazsa null
  target: "…" | null         // CSV'deki etkin metin; satır yoksa null; boşsa ""
  state: untranslated | translated | reviewed | disabled | n/a
  outdated: bool             // source_hash var ve güncel source ile uyuşmuyor
  baseline: none | matched | changed   // meta yok / meta var ve eşit / meta var ve farklı
  source_hash: "sha256:…" | null        // meta dosyasındaki son dondurulmuş kaynak özeti
  origin: csv | name_line | both        // metin CSV'den mi, .uw name_<kod> satırından mı
  warnings: [TR001, …]
}
```

### 3.2 Kaynak metin nereden gelir?

| Kaynak türü | Kaynak metin | Anahtar | Güven / kanıt |
|---|---|---|---|
| Kaydın dile özgü adı | Kaydın kendi `name` alanı (`.uw`/etkin kayıt) | Kayıt kimliği (`p_town_6`, `trp_*`, …) — `write_missing_names` CSV'ye bu kimlikle yazar (`build_project.rs:811-839`) | **Kanıtlı:** `take_names` `name_<kod>` satırını kayıttan ayırır (`project/mod.rs:315-371`); build'de CSV'nin üstüne bu metin yazılır (`build_project.rs:938-943`). Panelde bu anahtarlar "`.uw` adı yönetiyor" işaretiyle CSV düzenlemesinden ayrılır. |
| Diyalog / menü / asker / eşya / fraksiyon / görev / beceri / parti / şablon / değiştirici / bilgi sayfası / string / quick string | Etkin kayıtların İngilizce metni (`.uw` ya da `uw new --from native` çıktısındaki kayıt değerleri; yoksa Native/derlenmiş `.txt` değil, kayıt değeri) | Kitin motor anahtarı (`dlga_*`, `menu_*`, `mno_*`, `trp_*`, `itm_*`, `str_*`, `qstr_*`, …) | **Kısmen kanıtlı:** diyalog kimliği kit kuralıyla tanımlı (`process_dialogs.py:140-160`; `diyaloglar-ve-ceviri.md:4-7`); diğer ailelerin önekleri Native CSV'de gözlendi (§2.3) ama UW kaydı → tam anahtar listesi eşleyen kod **bugün yok**; S13'te `uw tr` çıkarıcısı yazılıp kit çıktısıyla altın test edilir. |
| `ui.csv/uimain.csv/hints.csv` | Oyun kökündeki/depodaki İngilizce `ui_*`, `hint_*` vb. ya da etkin değer; yoksa kaynak `null` (anahtar-only) | Dosyadaki anahtar | **Kanıtlı biçim, doğrulanamayan kaynak:** Mod içi arayüz dosyasında İngilizce karşılık çoğu zaman yoktur (ör. `BE tr` 14 dosya, `en` yalnız 3 dosya). Kaynağı bulunamayan birim `source: null` ile "yalnız anahtar" olarak düzenlenir; eksik/eskimiş hesabına dışarıdan katılmaz. |

**Kritik ayrım:** Kaynak metni olmayan birim "eksik" sayılmaz; kullanıcı isterse o dosya için "kaynak = mevcut hedef" ya da boş kaynakla çalışır. Kaynak çıkarımı başarısız olduğunda panel bunu gizlemez ("kaynak bulunamadı — yalnız anahtar modu").

### 3.3 Durumlar ve türetme

Tolgee OSS'in durum kümesi (`UNTRANSLATED`, `TRANSLATED`, `REVIEWED`, `DISABLED` + `outdated`; `repolar/tolgee-platform.md:17,35`) fikir alınır; Weblate'ın inceleme durumları (`Translated / Waiting for review / Approved`; `repolar/weblate.md:18`) yalnız ilhamdır. Kalıcı olarak yalnız `state.json`'daki `reviewed` / `note` / `source_hash` / kim-ne-zaman alanları tutulur; diğer durumlar her taramada **türetilir**:

| Gözlem | Türetilen durum | Not |
|---|---|---|
| Dosyada etkin satır yok / değer boş ve kaynak boş değil | `UNTRANSLATED` (eksik) | "Eksik" sayısına girer |
| Etkin satır var, değer dolu; meta `state` yok ya da `translated` | `TRANSLATED` | Kaynak olsa bile aynı metinse `TR004` uyarısı ayrıca |
| Meta `state = reviewed` ve `source_hash` güncel | `REVIEWED` | İnceleme kipi (aşağıda) |
| Satır `;` ile başlıyor | `DISABLED` | Eksik sayılmaz; ham korunur; `;mno_urchin\|` gibi boş devre dışı girişler de burada |
| Kaynak boş (`""` ya da `null`) | `N/A` | Çevrilecek içerik yok |
| `source_hash` var ve `sha256(güncel source)` farklı | durum değişmez, `outdated = true` | Rozet "Eskimiş"; inceleme onayı düşmez ama kullanıcı görür |
| Meta yok (ör. yalnız `languages/` kopyalanmış proje) | `TRANSLATED`/`REVIEWED` yok; `baseline = none` | "Kaynakla doğrulanamadı" rozeti; "Eskimiş" **denmez**; kullanıcı isterse "Kaynağı temel al" der (§3.4) |
| Kaynakta anahtar yok, CSV'de var (etkin ya da devre dışı) | `ORPHAN` uyarısı (`TR007`) | Silinmez; istenirse toplu "arşivle/devre dışı" |
| Kaynakta anahtar var, CSV'de hiç yok | `MISSING` = `UNTRANSLATED` | CSV'ye ilk çeviri yazılınca satır eklenir |
| Aynı dosyada aynı anahtar birden çok | `DUPLICATE` (`TR006`) | İlk etkin kazanır (`tr.rs:28`) |

**İnceleme kipi (Review):** Varsayılan yerel kullanıcı iki düğmeyi de görür: `Kaydet` ve `Onayla` (state `reviewed`). `Onayla`'dan sonra metin değişirse state otomatik `translated`'a döner ve `history.jsonl`'a yazılır. Ekipte rol zorlaması (çevirmen önerir, gözden geçiren onaylar) sunucu gerektirir; yerelde **isteğe bağlı "İnceleme kilidi"** olarak aynı davranış sağlanır (kilitliyken yalnız `Onayla`/kilit açma değiştirir); ekip akışı Git/PR üzerinden yürür (Weblate Git/PR fikri; `repolar/weblate.md:46`).

### 3.4 Eskimiş (outdated) satır takibi

1. Her kaynak metnin SHA-256 özeti hesaplanır: `source_hash = sha256(kaynak metin bytes, satır sonları normalize)` (kaynak türü de özete katılır: `.uw` alanı / türetilmiş anahtar metni).
2. `state.json` içinde birim için `source_hash` (ve son görülen `source` kısa özeti, `source_at`) tutulur. **"Kaynağı temel al" (baseline)** komutu, seçili dil/dosya için güncel kaynakların özetlerini çevirileri değiştirmeden kaydeder; ilk açılışta otomatik **çalışmaz** (yanlış "güncel" damgası riski), kullanıcı düğmeyle yapar ya da panel ilk açılışta bir kez önerir.
3. Taramada güncel `sha256(source) != source_hash` ise birim "Eskimiş" filtresine girer; kaynak eski özetten farklıdır, panelde eski kaynak özeti/`source_at` ve yeni kaynak yan yana gösterilir.
4. **Anahtar kaybı/eklenmesi ayrıdır:** kaynak anahtar kümesi değişince `ORPHAN`/`MISSING` üretilir; bu "eskimiş" değildir.
5. **Neden yalnız `.uw` değil Native değişikliği de yakalanır?** Kaynak etkin kayıtlardan (Native tabanı + proje delta) çıkarıldığı için `uw new --from native` sonrası yeni bir sürüm/atlas değişimi kaynak metni değiştirirse özet farkı görülür. Bu davranış S13'te birim testle kanıtlanır; bugün kaynak çıkarıcı olmadığı için "çalışıyor" denmez.
6. **Kaynak metni değişmeden yalnız yazım/boşluk değişirse** özet değişir; bu bilinçli olarak "eskimiş" sayılır (çevirmen kontrol etmeli). İstenirse S13 sonrası "boşluk-normalize" seçeneği eklenebilir; varsayılan baytı özetler.

### 3.5 `.N` diyalog anahtarı sıra kayması

- Diyalog kimliği `process_dialogs.py:140-166` `create_auto_id2` kuralıyla üretilir: `dlga_<giriş>:<çıkış>`; aynı çift daha önce farklı metinle görüldüyse `.1`, `.2`… Sıra değişirse anahtar başka satıra kayar (`diyaloglar-ve-ceviri.md:7,11`; `warband-l10n.md:22` README uyarısını anar).
- Tasarım: `state.json` içinde dil/dosya başına `dialog_order` (anahtar dizisi + her `.N` anahtarının kaynak metin özeti) snapshot'ı tutulur. Taramada mevcut sıra snapshot'tan farklıysa ve `.N` anahtarı varsa: (a) `ORDER-SHIFT` uyarısı `dialogs.csv` düzeyinde, (b) etkilenebilecek `.N` birimlerinde "sıra değişmiş olabilir — kaynakla karşılaştır" rozeti, (c) **otomatik yeniden eşleme/taşıma yoktur**. Kullanıcı iki metni yan yana görüp elle düzeltir; "Kaynağı temel al" yeni sırayı dondurur.
- UW'nin kendi eklediği diyaloglar Native satırlarının sırasını bozmamalıdır (`diyaloglar-ve-ceviri.md:7`); çıkarıcı `.uw` diyaloglarını etkin sırayla (Native taban + override + yeni) işler.

---

## 4. Veri modeli ve kalıcılık

### 4.1 İki katman: kanonik metin + Studio meta verisi

```
<proje>/
  languages/                         # KANONİK, oyunun/build'in okuduğu tek yer
    tr/                              # (ve diğer dil klasörleri: de, fr, …)
      dialogs.csv                    # utf-8, BOM/CRLF korunur, ; yorumları korunur
      game_menus.csv
      … (14 dosya + varsa ui/hints/uimain/wse2.csv)
  .uw-studio/
    ceviri/                          # Studio'ya özel; oyun/build/find/rename bunu TARAMAZ
      state.json                     # sürüm "uw-tr-state/1": kaynak özetleri, birim durumları, dialog_order, ayarlar
      glossary.toml                  # terim sözlüğü (elle düzenlenebilir)
      tm.jsonl                       # çeviri belleği (satır başına bir kayıt, eklemeli)
      history.jsonl                  # değişiklik geçmişi (eklemeli denetim izi)
      comments.jsonl                 # birim yorumları (iplik + çözüldü)
      yedekler/<YYYYMMDD-HHMMSS>/    # içe aktarma / ilk yazma / toplu işlem öncesi dosya kopyaları
      disa_aktarim/                  # dışa aktarımların varsayılan hedefi (isteğe bağlı)
```

- Neden meta `languages/` dışında: `build_project.rs:850-866` `languages/` altındaki **her** `.csv`'yi özyinelemeli oyuna kopyalar; `find.rs:87-98` ve `rename.rs:557-574` `languages/**/*.csv` içinde arama/yeniden adlandırma yapar; `references_search` de kök `languages/` altındaki CSV'leri tarar (`workspace_tools.rs:164-174`). Oraya konacak yedek/meta CSV'si oyuna sızar ve aramayı kirletir. Meta bu yüzden `.uw-studio/ceviri/` altındadır (Ekip panelinin `.uw-studio/notlar.md` geleneğiyle aynı kök).
- **Gizli klasör taraması:** `kart 2026-12-18 Klasör dayatması yok` gereği `.uw-studio` proje kaynak taramasının dışındadır; `references_search` zaten nokta ile başlayan klasörleri atlar (`workspace_tools.rs:151-155`). Build/`uw find` yalnız `languages/`e bakar; `.uw-studio` derlemeye girmez.
- **Kanoniklik kuralı:** Bir anahtarın metni ya `languages/<dil>/<dosya>.csv` satırıdır ya da kaydın `name_<kod>` satırıdır. Aynı kayıt adı için `name_<kod>` varsa `.uw` satırı kazanır ve build CSV'yi onunla ezer (`build_project.rs:938-943`); panel bu anahtarı CSV'de değil **kayıt adı alanı** olarak düzenler. İki yerde tutulmaz.

### 4.2 `state.json` taslağı (sürüm `uw-tr-state/1`)

```json
{
  "version": 1,
  "sourceLanguage": "en",
  "languages": {
    "tr": {
      "baselineAt": "2026-12-19T01:10:00Z",
      "units": {
        "dialogs.csv:dlga_start:tavernkeeper_talk.1": {
          "state": "reviewed",
          "sourceHash": "sha256:…",
          "sourceAt": "2026-12-19T01:10:00Z",
          "updatedAt": "2026-12-19T01:22:10Z",
          "by": "yerel"
        }
      },
      "dialogOrder": {
        "dialogs.csv": ["dlga_start:…", "dlga_start:….1"]
      }
    }
  }
}
```
- Yazım: tüm okuma-yazma **yükle → değiştir → geçici dosyaya yaz → fsync → rename** (atomik); bozuk JSON'da panel "meta okunamadı, CSV güvenli; son geçerli yedekten dön" der, dosyayı sıfırlamaz.
- `state` alanı yalnız `translated|reviewed` (ve isteğe bağlı `note`) taşır; `untranslated/disabled/n/a` CSV'den türetilir (§3.3). `source` metni kendisi büyük olmasın diye saklanmaz; özet + son kısa karşılaştırma için `sourcePreview` (ilk 80 karakter) tutulabilir — asıl karşılaştırma anlık kaynaktandır. (İlk kaynak değişiminde "eski metin neydi" göstermek istenirse `history.jsonl` kaynağın önceki halini tutar.)
- Eşzamanlılık: tek kullanıcılı masaüstünde yazma kilidi süreç içi; CSV kaydetmede `mtime`/boyut parmak izi beklenen değerden saparsa yazma reddedilir, "dosya dıştan değişti — yeniden yükle" denir (Editör panelinin dış değişiklik koruyucusu fikriyle aynı; veri kaybı yok).

### 4.3 `glossary.toml` taslağı

```toml
version = 1
[[term]]
id = "terim-1"
source = "Swadia"
language = "tr"
translation = "Swadya"
match = "word"            # word | substring
case_sensitive = false
forbidden = ["Swadia"]    # hedefte görünmesi istenmeyen biçimler (opsiyonel)
do_not_translate = false  # true ise kaynak terim hedefte aynen kalmalı
note = "Krallık/ülke adı; çekim ekleri serbest"
```

### 4.4 `tm.jsonl`, `history.jsonl`, `comments.jsonl`

```jsonl
// tm.jsonl — bir kayıt = bir satır; yazarken eklemeli (append) + yüklemede bozuk son satır atlanır
{"source":"…","target":"…","language":"tr","context":"dialogs","origin":"dialogs.csv:dlga_…","state":"translated","at":"2026-12-19T01:12:00Z"}
// history.jsonl — her kaydetme/onay/toplu iş/içe aktarma için özet değişiklik (eski→yeni tam metin değil, özet + kısa ön izleme + isteyen için tam metin)
{"at":"…","op":"edit","life":"tr/dialogs.csv:dlga_…","from":"…","to":"…","oldHash":"…","newHash":"…"}
// comments.jsonl
{"id":"c1","unit":"tr/dialogs.csv:dlga_…","author":"yerel","text":"…","resolved":false,"at":"…"}
```
- TM her kaydetmede (metin boş değilse) kaynak+hedef çiftini bağlamla ekler; aynı `(language, source, target)` tekrarında yeni satır eklenmez, `at` güncellenir. TM'den benzerlik aramasiyle öneri (kendi yazdığımız normalize + benzerlik; Weblate'ın puanlama fikri `repolar/weblate.md:42`, kod alınmaz). TM **proje içinde** kalır; paylaşılan TM/ekip dosyası P1 adaydır.
- Geçmiş satırları `git diff`'i sulandırmamak için sınırlı tutulur (ör. son N kayıt / döndürme); ayar tasarımda belirtilir, S13'te basit tutulur.

### 4.5 Veri kaybı frenleri (pazarlıksız)

1. **Atomik yazma:** her CSV, `state.json`, sözlük, `.uw` `name_<kod>` yazımı geçici dosya (aynı klasör) + `rename`; yarım yazım eski dosyayı bozmaz (mevcut `commands.rs:3037-3043` yardımcı yol kullanılır).
2. **Dokunulmayan baytlar:** satır listesi `(önek, anahtar, değer, satır sonu)` + dosya başı BOM bayrağı olarak tutulur; yalnız değişen satırların değeri değişir; değer dışında hiçbir şey (boşluk, `;`, `\|"`, satır sonu) yeniden biçimlendirilmez. Gidiş-dönüş testi: değiştirmeden yaz → dosya **bayt bayt aynı**.
3. **İlk yazma öncesi yedek:** bir dil klasörüne ilk kez yazmadan önce (otomatik) ve her içe aktarma/toplu işlem öncesi `.uw-studio/ceviri/yedekler/<zaman>/` altına yedek; yedek yazılamazsa işlem başlamaz.
4. **İçe aktarma önce kuru çalıştırma:** her zaman önce `--dry-run`/ön izleme (yeni, güncellenecek, silinecek/atlanacak, çakışan, yorum satırı, bozuk satır sayıları); "tümünü değiştir" dışında varsayılan mod `merge` (yalnız boş/eksikleri doldur ya da kullanıcı seçer). Kullanıcı onayı olmadan mevcut dolu hedef ezilmez.
5. **UTF-8 olmayan dosya:** okunamaz/bozulabilir; dönüştürülmeden düzenlenemez, içe aktarma hedefi olamaz, sessizce `from_utf8_lossy` ile yazılmaz. Kullanıcıya dosya adı + satır sayısı gösterilir.
6. **`;` ve boş satırlar:** ham saklanır; devre dışı bırakma/etkinleştirme yalnız açık eylemle ve tek `;` ekleme/çıkarma olarak yapılır; kullanıcının yorumunu toplu işlemler "temizlemez".
7. **Silme yok:** "Kaydı kaldır" yoktur; yalnız "devre dışı bırak" (`;`) ve gerekirse "arşive taşı" (`.uw-studio/ceviri/arsiv/` altına taşıma, dosya Geri Dönüşüm Kutusu değil çünkü proje içi arşiv; kural gereği kullanıcı dosyası silinmez).

---

## 5. Ekran krokileri (ASCII)

Bu krokiler mevcut Studio dilini korur (`--bg`, `--surface`, `--accent`, `--warning`, pill düğmeler, 2px köşe; `genel_yapi.md:156-189` yerleşimiyle uyumlu: merkezde Çeviri sekmesi, istenirse sağ inspector bağlam için ayrı bölge, alt panelde Sorunlar). Gerçek renk/piksel S13'te mevcut `index.tsx` stillerinden alınır; burada bilgi mimarisi gösterilir.

### 5.1 Ana görünüm — "Diller" sekmesi

```
+--------------------------------------------------------------------------------------------------+
| TitleBar ...                                                   Kontrol  Derle  Decompile          |
+--------------------------------------------------------------------------------------------------+
| ÇEVİRİ                                                              [Diller] [Kayıt Metinleri]   |
| Kaynak: en  ->  Hedef: [tr ▼] [Dil ekle +]     (●) %62 çevrildi · 9.831 anahtar · 2.410 eksik     |
|                                              1.033 eskimiş · 118 denetim uyarısı                |
| [Tümü] [Eksik] [Eskimiş] [İnceleme bekliyor] [Devre dışı] [Uyarılı]   Ara: [____________]      |
| [İçe Al…] [Dışa Aktar…] [Kaynağı temel al] [Toplu ▾] [Onayla ▾] [Denetle] [Derle]              |
+---------------------+--------------------------------------------------+-------------------------+
| DOSYALAR            | ANAHTAR / KAYNAK / HEDEF                        | BAĞLAM / DENETİM        |
| ─────────────────── | ──────────────────────────────────────────────── | ─────────────────────── |
| Tümü        9.831   | ●  dlga_start:tavernkeeper_talk.1                | KONUŞAN                 |
| ▸ dialogs   2.719   |    ████████░░ 78%  │ 1.410 eksik  │ 320 eski    | ply → other (troop)     |
| ▸ game_men…   713   | ──────────────────────────────────────────────── | Giriş: start → tavern…  |
| ▸ troops    1.371   | ▸ [eksik] dlga_start:tavernkeeper_talk.2        | Önceki: …  Sonraki: …   |
| ▸ items     1.204   |   EN  Greetings, traveller.                      | Kaynak: features/dia…:44|
| ▸ strings   2.841   |   TR  — (boş)                         [Düzenle]   | [Akışta aç] [Kaynakta aç]|
| ▸ quick_str…  462   | ──────────────────────────────────────────────── | YER TUTUCULAR  {s0} ✓    |
| ▸ parties     199   | ▸ [eski] trp_swadian_recruit                    | SÖZLÜK  Swadia → Swadya  |
| ▸ … (kalan)         |   EN  Swadian Recruit                            | TM  %86  "Swadian Militia"|
|                     |   TR  Svadyalı Acemi        ⚠ TR001, TR005       | [Uygula] [Onayla]       |
| [Yeni dosya…]       | ──────────────────────────────────────────────── | YORUM (0)  GEÇMİŞ (2)   |
| [Eksikleri göster]  | ▸ [onaylı] menu_start_game_0          ✓          |                         |
|                     |   EN  Hello, adventurer…                         |                         |
|                     |   TR  Merhaba yabancı…                           |                         |
+---------------------+--------------------------------------------------+-------------------------+
| ALT PANEL: Sorunlar (çeviri uyarıları) | Konsol | Test/VM                                       |
+--------------------------------------------------------------------------------------------------+
| StatusBar: çalışma alanı · mod · ✓/✗ kontrol · iş · tr %62 · kayıt · tema                        |
+--------------------------------------------------------------------------------------------------+
```

- Sol sütun **dosya listesi + her dosyanın doluluk çubuğu ve sayaçları**; `Tümü` seçilince dosyalar arası sanal liste. Bilinmeyen/ek dosyalar (`wse2.csv`, `ui.csv`, `uimain.csv`, `hints.csv`) varsa "Diğer / Arayüz" grubunda.
- Orta liste **sanallaştırılmış** satırlar (ilk 300 sınırı kalkar; gerektiğinde sayfalama): durum noktası, anahtar (mono), kaynak ön izleme, hedef ön izleme, uyarı rozetleri. Satıra tık seçer; çift tık / `Enter` sağ paneli düzenleme kipine alır; `Ctrl+Enter` kaydet + sonraki eksik; `Ctrl+S` kaydet; `/` veya `Ctrl+F` listeye odakla; `Alt+↑/↓`? — yeni kısayollar S04 kısayol kaydına eklenir (bu tasarımla bağlayıcı değil).
- Sağ panel **bağlama duyarlıdır**: seçili birimin bağlam kartı (§6), yer tutucu denetimi, sözlük isabetleri, TM önerileri, yorum/geçmiş sekmeleri. Dar pencerede sağ panel katlanır; "Bağlamı aç" düğmesi veya Yerleşim (S02) sağ inspector'ı kullanılır.
- Üst çubuktaki **"Kaynak: en → Hedef: [tr ▼]"** dil seçici; diller `languages/` klasörlerinden + `uw.toml [languages.*]`'dan türetilir. "Dil ekle +" sihirbazı: kod (`tr`, `pt_BR` gibi harf/alt çizgi; dosya adı güvenli), kaynak şablon ("Native'den kopyala — `Native/languages/<kod>` varsa aynen" / "Boş iskelet — 14 dosya, boş değerler" / "Mevcut dilden kopyala, metinleri boşalt"); hedef klasör `languages/<kod>/`; atomik oluşturma, mevcut klasörün üstüne yazma.
- Durum çubuğunda `tr %62` göstergesi (hedef dil seçiliyken; `genel_yapi.md:188`) tıklanınca Çeviri panelini açar.

### 5.2 Satır düzenleyici (sağ panel / geniş kip)

```
+---------------------------------------- BAĞLAM ----------------------------------------+
| [● eksik]  dialogs.csv · dlga_start:tavernkeeper_talk.1                  [kapat ✕]    |
| KONUŞAN: ply → other (troop)   GİRİŞ: start   ÇIKIŞ: tavernkeeper_talk                 |
| Önceki satır: "Greetings, traveller."   Sonraki satır: "…"                             |
| Kaynak (EN)                                                                            |
| +------------------------------------------------------------------------------------+ |
| | Greetings, traveller.                                                              | |
| +------------------------------------------------------------------------------------+ |
| Hedef (TR)                                                      [TM'den] [Sözlükten]  |
| +------------------------------------------------------------------------------------+ |
| | Merhaba, yolcu.                                                                    | |
| +------------------------------------------------------------------------------------+ |
| Yer tutucular: {s0} ✓  {reg3?…:…} ✓ (2/2)      Sözlük: —      1.812 / 40.000 karakter  |
| [!] TR004: hedef kaynakla aynı değil mi? (uyarı)                                       |
| [Kaydet]  [Kaydet + sonraki eksik]  [Onayla]  [Devre dışı bırak]  [Kaynakta aç]        |
| YORUM (0)  GEÇMİŞ · son değişiklik: yerel, 01:22 · [Not ekle…]                         |
+----------------------------------------------------------------------------------------+
```

- Metin alanı çok satırlı; `uimain` gibi `\r\n` kaçışlı satırlarda ham değer gösterilir ve "satır sonlarını görünür yap" anahtarı (`\n`, `\r\n`, `\t` rozetleri) sunulur; kullanıcı farkında olmadan kaçış bozmaz.
- `Kaydet` düğmesi taslak varsa aktiftir; kaydedilmeden satır değiştirilirse taslak korunur (kayıt listesi sol tarafta `•` taslak işareti) veya çıkışta onay istenir. Dış dosya değişimi tespit edilirse çakışma diyaloğu: "diskteki sürümü yükle" / "taslağımı koru (kaydetmeye çalışırken çakışma göster)".
- `name_<kod>` ile yönetilen kayıt adı birimlerinde CSV metin kutusu yerine bilgi satırı: "Bu ad `.uw` kaydındaki `name_tr` satırından gelir. [Kayıt adını düzenle] [Tabloda aç]" — düzenleme aynı atomik kayıt yazıcısından geçer.

### 5.3 Sözlük sekmesi

```
+--------------------------------------------------------------------------------------------------+
| ÇEVİRİ > Sözlük               Dil: [tr ▼]     Ara: [____________]      [+ Terim] [İçe Al] [Dışa] |
|                         [Tutarlılık denetimi çalıştır]  (son: 12 uyarı, 4 birim)                 |
+----------------------+--------------------+---------------------+----------+--------+------------+
| Kaynak terim         | Çeviri             | Yasak               | Eşleşme  | Harf   | Not        |
+----------------------+--------------------+---------------------+----------+--------+------------+
| Swadia               | Swadya             | Swadia              | sözcük   | duyarsız| Ülke adı   |
| Vaegir               | Vaegir             | —                   | sözcük   | duyarlı| Çevrilmez  |
| tournament           | turnuva            |            …        | sözcük   | duyarsız| —          |
+----------------------+--------------------+---------------------+----------+--------+------------+
| Seçili terim: kaynak "Swadia" -> hedef "Swadya"; 37 birimde geçiyor, 5'i hedefte kullanmıyor      |
+--------------------------------------------------------------------------------------------------+
```

- Sözlük kaydetme anında değil, "Sözlükten uygula" veya hızlı ekleme düğmesiyle metne girer; otomatik metin değiştirme yapılmaz. "Sözlüğe ekle" seçili birimden kaynak terimi ve hedefteki karşılığı önceden doldurur.

### 5.4 İçe / dışa aktarma sihirbazı

```
+------------------------------------------------------------+
| ÇEVİRİ > İçe Aktar (1/3)                                   |
| Kaynak: (●) Warband dil CSV'leri  ( ) İki dilli CSV/TSV    |
|         ( ) UW çeviri JSON (uw-tr/1)  ( ) Gettext PO (P1)  |
| [Dosya/Klasör seç…]  C:\…\tr\     Dil: [tr ▼] (otomatik)   |
| [x] Yorum satırlarını ve dosya biçimini koru (önerilen)    |
|                                        [İptal] [İleri >]    |
+------------------------------------------------------------+
| ÇEVİRİ > İçe Aktar (2/3) — ÖN İZLEME (hiçbir şey yazılmadı)|
| Mod: (●) Birleştir: yalnız boş/eksikleri doldur            |
|      ( ) Birleştir: dolu hedefi de güncelle (çakışmada sor)|
|      ( ) Tümünü bu kaynakla değiştir (yedekli)             |
| Yeni: 142   Güncellenecek: 38   Aynı: 8.102  Atlanacak: 4  |
| Çakışma: 2  (satıra tıkla → farkı gör)  Bozuk satır: 0     |
| UTF-8 olmayan dosya: yok    Yorum/devre dışı korunan: 12   |
| [< Geri]                              [Vazgeç] [Uygula]     |
+------------------------------------------------------------+
```

- Dışa aktarma sihirbazı aynı iskeletle: biçim (Warband CSV klasörü / iki dilli CSV / JSON / PO), kapsam (tümü / süzgeçli birimler / yalnız eksikler / yalnız inceleme için kaynak+hedef+bağlam), dosya adı şablonu, varsayılan hedef `disa_aktarim/<zaman>/`; hedef proje `languages/` içindeyse açık uyarı. Arayüz taslakları önce iki dilli tablo düzenine göre (`key, source, target, context, status, note`) CSV/TSV'dir.

### 5.5 Boş durumlar ve uyarılar

- **Proje açık, `languages/` yok:** "Bu projede henüz dil klasörü yok. [Native dilini kopyala…] [Boş dil klasörü oluştur…] [Yalnız kayıt metinlerini gör (eski sekme)]" — kullanıcı dil klasörü oluşturmadan da Kayıt Metinleri sekmesini kullanabilir.
- **Tüm birimler güncel:** liste boş filtresi için "Bu süzgeçte birim yok. [Tümünü göster]" (sessiz boş ekran yok).
- **UTF-8 olmayan dosya:** dosya satırında kilit simgesi + "UTF-8 değil — salt okunur"; seçilince açıklama.
- **Denetim sonuçları:** alt panel Sorunlar'da çeviri uyarıları da listelenir (kod + dosya:satır + birime git); üstte "118 denetim uyarısı" tıklanınca süzgeç `Uyarılı` olur.

---

## 6. Bağlamlı çeviri

Her anahtar ailesi için sağ panelde gösterilecek **bağlam kartı** (veri mevcut kaynaklardan gelir; yeni bir motor simülasyonu iddiası yoktur):

| Aile | Bağlam kartı | Veri / mevcut bağlantı |
|---|---|---|
| `dialogs.csv` (`dlga_*`) | Konuşan (`plyr` / `actor` / `other` asker), giriş ve çıkış durumu, önceki/sonraki satır önizlemesi, metnin geçtiği `.uw` dosya:satır, koşul/sonuç varsa kısa özet | `uw graph --project --json` / Akış atölyesi verisi, `save_record_text`/`uw find` dosya:satır; diyalog kimliği `process_dialogs.py:140-160`; "oyun içi görünüm taklidi" Hikâye Atölyesi'nin işidir (S10) — burada yalnız bağlam ve "Akışta aç" bağlantısı vardır. |
| `game_menus.csv` (`menu_*`, `mno_*`) | Menü kaydı, seçenek sırası ve komşu seçenekler, koşul özeti, kaynak dosya:satır | Menü kaydı/graf düğümü; `uw graph --project --json`; "Menüde aç". |
| `troops`, `item_kinds`, `parties`, `factions`, `quests`, `skills`, `party_templates`, `item_modifiers`, `info_pages`, `skins` | Kayıt kartı: kimlik, tablo, varsa kısa alan özeti; tekil/çoğul eşi (`_pl`) ve `_desc`/`_text` kardeş anahtarları tek tıkla; `name_<kod>` yönetiliyorsa uyarı + "Tabloda aç" | `table_project_records` / `projectRecords`; Tablo & Karakter Atölyesi'ne bağlantı; `name_<kod>` kuralı `project/mod.rs:315-371`, `build_project.rs:938-943`. |
| `game_strings.csv` (`str_*`) | `strings` kaydındaki İngilizce değer ve kullanım yerleri (hangi betik/menü/diyalogdan çağrılıyor) | `strings` kaydı + xref/`explain` altyapısı; kullanım bulunamazsa "referans bulunamadı" (tahmin yok). |
| `quick_strings.csv` (`qstr_*`) | Dizenin kaynağı/kayıt bağlamı, komşu kısa dizeler, kullanım yeri özeti | Kayıt/graf/`uw explain` ne veriyorsa; bulunamazsa yalnız anahtar. |
| `ui.csv`, `uimain.csv`, `hints.csv` | Ekran/ipucu bağlamı dosya adından; uzun `uimain` metinlerinde ham kaçışlar (`\r\n`, `""`) ve okunaklı ön izleme | Oyun kökü/şablon İngilizcesi varsa kaynak; yoksa yalnız anahtar + dosya bağlamı. [Hangi dosyanın hangi ekranda olduğu bu görevde doğrulanamadı; otomatik ekran görüntüsü/oyun içi bağlam P2.] |
| Bilinmeyen/ek dosya | Dosya adı, anahtar, ham satır, UTF-8 durumu | Genel satır düzenleyici. |

- **Bağlam kartında yer tutucu denetimi canlıdır:** kaynak/hedefteki `{…}` ve `%s/%d` belirteçleri sayılır; fark kırmızı/turuncu rozetle gösterilir (§7).
- **Kaynağa/atölyeye atlama:** "Kaynakta aç" `.uw` dosyasını satırıyla açar (Editör paneli); "Tabloda aç" `tables` panelini ilgili kayda götürür (S05/S06 hedefi; bugünkü `tables` varsa oraya); "Akışta aç" diyalog/menü düğümünü Akış panelinde açar (S10/S11 hedefi; yoksa düğme gizlenir, ölü bağlantı gösterilmez).
- **Tolgee'nin in-context/ekran görüntüsü fikri** (`repolar/tolgee-platform.md:16,53`): oyun içi ALT+tık SDK gerektirir; Studio'da bu ancak oyun ekran görüntüsü ekleme + oyun deneyiyle olur. S13 kapsamında değil; P2 aday: birime isteğe bağlı ekran görüntüsü/not ekleme (dosya `.uw-studio/ceviri/ekler/`).

---

## 7. Sözlük ve kalite denetimleri

Weblate'ın `checks/` aileleri (yer tutucu, biçim, aynı, tutarlılık, yinelenen, karakter, sözlük; `repolar/weblate.md:22,44`) yalnız **fikir** olarak alınır; kurallar UW'nin kendi metin türlerine göre sıfırdan yazılır. Her denetimin kodu, açıklaması ve "birime git" bağlantısı vardır:

| Kod | Denetim | Önem | Kural / kaynak |
|---|---|---|---|
| `TR001` | Yer tutucu kümesi farklı | Hata | Kaynak/hedefte `{…}` ve `%s`, `%d`, `%0.2f` gibi biçim belirteçlerinin çoklu kümesi eşit olmalı (`BE tr/dialogs.csv` 2805 satırın 926'sında `{…}` var; `lt/ui.csv:3` `%s`). |
| `TR002` | Süslü parantez dengesiz | Hata | `{`/`}` sayısı eşit değilse ya da iç içe/bozuk `{…}`; `%` sonu geçersizse. |
| `TR003` | Eksik (kaynak dolu, satır yok/boş) | Bilgi | `UNTRANSLATED`; denetim listesinde de görünür. |
| `TR004` | Hedef kaynakla aynı | Uyarı | Çevrilmemiş kopya şüphesi (Weblate `same` fikri); özel adlar için kapatılabilir ya da sözlükte `do_not_translate` ile bastırılır. |
| `TR005` | Sözlük terimi uygulanmamış / yasak çeviri | Uyarı | Kaynakta `source` geçiyor, hedefte `translation` yok ya da `forbidden` geçiyor (`do_not_translate` ise hedefte kaynak aynen olmalı). |
| `TR006` | Yinelenen anahtar | Uyarı | Aynı dosyada aynı anahtar >1 kez; ilk etkin kazanır (`tr.rs:28`). |
| `TR007` | Fazla (orphan) anahtar | Uyarı | Kaynak kümesinde yok, CSV'de var (etkin/devre dışı). Silinmez. |
| `TR008` | `.N` sıra kayması / tabansız `.N` | Uyarı | `dialog_order` snapshot'ı farklı; `.1` var ama taban yok (§3.5). |
| `TR009` | Bozuk/eksik satır | Hata | Etkin satırda `\|` yok; `;` satırı dışında `\|` ilk karakterde; NUL baytı. |
| `TR010` | Kodlama / satır sonu | Hata | Dosya geçerli UTF-8 değil; karışık CRLF/LF (bilgi amaçlı); dosya sonu satır sonu yok (korunur, hata değil). |
| `TR011` | Baştaki/sondaki boşluk farkı | Bilgi | Kaynakla karşılaştırıldığında hedefin baş/son boşluğu değişmiş (görünmez hata olabilir). |
| `TR012` | Uzunluk / denetim dışı karakter | Uyarı (varsayılan kapalı isteğe bağlı) | Motorun ekran sınırı bu görevde **doğrulanamadı**; açılırsa kullanıcı sınırı girer. `\t`/kontrol karakteri varsa uyarı. |
| `TR013` | Eskimiş kaynak | Bilgi | `source_hash` farklı; hata değil, süzgeç. |
| `TR014` | Baseline yok | Bilgi | `source_hash` hiç yok; "kaynakla doğrulanamadı" — "eskimiş" değil. |
| `TR015` | `name_<kod>` çakışması | Bilgi | CSV'de aynı anahtar için farklı metin var ama build'de `.uw` `name_<kod>` kazanacak (`build_project.rs:938-943`); panel CSV'yi düzenlemeye izin vermez, kayıt adına yönlendirir. |

- **Denetim koşumu:** her kaydetmede ilgili birim (hızlı), tüm dosya için `uw tr check`/panel "Denetle" düğmesi; isteğe bağlı "kaydederken uyar" ayarı. `uw tr check --json` CI'da da kullanılabilir (hata kodları çıkış kodunu belirler; uyarılar bilgi).
- **Sözlük uygulama:** birim seçiliyken kaynakta geçen terimler listelenir; "Sözlükten uygula" hedefte eşleşen kaynak terimleri önerilen çeviriyle değiştirir (taslak üretir; kaydetme kullanıcıda). Toplu sözlük uygulaması yalnız seçili birimlerde, ön izlemeli.

---

## 8. Toplu içe/dışa aktarma ve CLI sözleşmesi

### 8.1 Yeni `uw tr` komut ailesi (bugün yok; S13'te `crates/uw_cli/src/tr.rs` genişletilir/yanına modül)

| Komut | Girdi / bayrak | Çıktı | Not |
|---|---|---|---|
| `uw tr stats [--project <dir>] [--lang <kod>] [--json]` | proje kökü (varsayılan cwd) | dil/dosya başına: toplam anahtar, çevrili, eksik, eskimiş, devre dışı, orphan, uyarı sayıları; baseline durumu | Studio üst çubuğu ve durum çubuğu bunu kullanır; `--json` kararlı şema. |
| `uw tr check [--project] [--lang] [--json] [--code TR001,…]` | kapsam | uyarı/hata listesi: kod, önem, dosya, satır, anahtar, mesaj, öneri | `TR` denetimleri (§7); çıkış kodu: hata varsa 1. |
| `uw tr export <hedef> --lang <kod> --format warband-csv\|bilingual-csv\|json\|po [--file <ad>] [--filter all\|missing\|outdated\|warned] [--state] [--context] [--source] [--note-metin]` | hedef yol | dosyalar + özet (stdout/`--json`) | `warband-csv`: hedef klasöre `languages/<kod>/*.csv` yazar (proje `languages/` içine yazmayı reddeder); `bilingual-csv`: UTF-8 BOM'lu `key,source,target,context,status,note` (RFC 4180 alıntılama, hücre içi virgül/satır sonu güvenli); `json`: `uw-tr/1`; `po`: P1. |
| `uw tr import <kaynak> --lang <kod> --format auto\|warband-csv\|bilingual-csv\|json\|po [--file <ad>] [--mode merge\|update\|overwrite] [--dry-run] [--backup] [--json]` | dosya/klasör | ön izleme ya da uygulama raporu: yeni, güncellenen, aynı, atlanan, çakışan, bozuk satır, yorum korunan; yedek yolu | `merge`: yalnız boş/eksik hedefi doldurur (satır yoksa ekler); `update`: dolu hedefi de kaynakta doluysa günceller; `overwrite`: tüm etkin değerleri kaynaktakiyle değiştirir (boş kaynak hedefi boşaltmaz — boşaltma ayrı açık bayrak). `--dry-run` hiçbir dosyaya yazmaz. `auto` biçim uzantı+başlık+ilk satırlardan sezilir, emin değilse hata. |
| `uw tr context <anahtar> [--lang <kod>] [--json]` | anahtar | birim + bağlam kartı verisi | S13'te panel içi komut da olabilir; CLI/JSON sözleşmesi testli. |
| `uw tr glossary export/import` (P1) | sözlük dosyası | CSV/JSON | S13'te sözlük dosyasına doğrudan erişim + panel içi içe/dışa yeter. |

**Biçim kuralları (hepsi testli):**
- **Warband CSV (kanonik):** yukarıdaki §2.2 kuralları. İçe aktarmada: BOM/CRLF satır sonları hedef dosyanın kendi biçimine uyar; mevcut dosyada olmayan yeni satır, dosyanın baskın satır sonuyla (CRLF çoğunluktaysa CRLF, değilse LF) ve dosya sonunda `\n` ile eklenir; boş dosyaya ilk yazımda BOM hedef şablondan (varsa kardeş dil/Native dosyası) alınır, yoksa BOM'suz.
- **İki dilli CSV/TSV (ekip / tablo uygulamaları):** başlık `key,source,target,context,status,note`; UTF-8 BOM; `,` ayırıcı (veya `--delimiter tab`); alıntılama RFC 4180 (çift tırnak iki katlanır, yeni satır hücre içinde olabilir); `status` değerleri İngilizce sabitler (`untranslated`, `translated`, `reviewed`, `disabled`, `outdated`). İçe aktarmada başlık eşlemesi esnek (Türkçe başlıklar için ön izleme eşleme ekranı yok; S13'te yalnız kanonik başlıklar, bilinmeyen sütun atlanır + uyarı). `context` ve `note` salt bilgi (içe aktarmada yok sayılır).
- **JSON `uw-tr/1`:** `{"format":"uw-tr/1","language":"tr","units":[{"file":"dialogs.csv","key":"…","source":"…","target":"…","state":"translated","sourceHash":"sha256:…","note":"…"}]}` — yedek/ekip paylaşımı/otomasyon; `state` alanı içe aktarımda `--mode` ile isteğe bağlı uygulanır (yalnız `reviewed` kabul edilir).
- **PO (P1):** GNU gettext PO belge biçimi fikir/standart referansı (`notlar/17-license-i18n.md:31`: `msgid`/`msgstr`, bağlam, durum bayrakları); gettext kodu bağımlılık değildir, kendi okuyucu/yazıcı sınırlı alt kümeyle (msgctxt = dosya+anahtar, çoğul yok) P1'de.
- **XLSX (P2):** isteğe bağlı; yeni bir spreadsheet bağımlılığı lisansı (MIT/Apache/BSD) onaylanmadan eklenmez.
- **Biçim dışı/makine çevirisi (P2, sahibi kararı):** `ozet_ekosistem.md:245` ve `genel_yapi.md:245` dış servis/veri gizliliği kararını sahibine bırakır; tasarımda yalnız "MT sağlayıcı arayüzü" ileride eklenebilir bir boşluk olarak anılır, S13'te yoktur.

### 8.2 Toplu işlemler (panel içi)

Seçili/süzgeçli birimler üzerinde: (1) durum ata (`Onayla`, `İncelemeyi kaldır`), (2) devre dışı bırak / etkinleştir (`;` ekle/çıkar — kullanıcı yorumlarına dokunmaz, yalnız etkin satırlar hedeftir), (3) TM'den en iyi eşleşmeyi taslak olarak doldur (eşik altındakiler boş kalır), (4) sözlükten uygula (taslak), (5) kaynağı kopyala (taslak; `TR004` uyarısıyla), (6) denetimleri yeniden koş. Her toplu işlem **öncesi yedek** (CSV'ye yazacaksa) ve **ön izleme listesi**; "Uygula" olmadan diske yazılmaz.

### 8.3 Mevcut CLI tutarsızlıkları (S13'te ele alınacak, bu görevde değiştirilmedi)

- `tr.rs:20` `from_utf8_lossy` kullanır; `find.rs:92-93` ve `rename.rs:564-571` UTF-8 olmayanı atlar. Yeni `uw tr` ve panel ortak **katı UTF-8** politikyası kullanmalı; mevcut `--tr` okuma davranışı ayrı not edilir.
- `find.rs:200-218` ve `rename.rs:612-628` `;` yorum satırlarını ayırmaz (ilk `|` öncesi her şeyi anahtar sayar; `rename` yorum satırındaki eski adı da değiştirebilir). Yeni okuyucu `;`'ı ayrı sınıflar; mevcut `find/rename` düzeltmesi S13 kapsamında ayrı testle ele alınır (DOSYALAR'ı aşarsa raporda söylenir).
- `write_missing_names` (`build_project.rs:831-835`) yeni satırı hep `\n` ile ekler; CRLF'li dosyada karışık satır sonu oluşabilir. Çeviri yazıcısı dosyanın baskın satır sonunu kullanır; build tarafındaki bu satır S13'te ayrıca değerlendirilir.

---

## 9. Arka uç komutları ve yazma yolu (S13 sözleşmesi)

Mevcut Studio komutları (`studio/src-tauri/src/lib.rs:52-114`: `project_records`, `save_record_text`, `table_project_records`, `table_save_record_fields`, `graph_flow_json`, `xrefs_for`, `list_records`, …) korunur. Yeni komutlar (`studio/src-tauri/src/`, ince sarmalayıcı + `crates/uw_cli` çekirdek mantığı; ağır iş `spawn_blocking`):

| Komut | İş | Yazma? |
|---|---|---|
| `tr_scan` / `tr_stats` | proje `languages/` + `.uw` `name_<kod>` + meta taraması; dil/dosya/birim listesi, sayaçlar, uyarılar | Hayır |
| `tr_save_unit` | `(lang, file, key, text, expected_old, file_fingerprint)` → CSV satırı ekle/güncelle; `;`/BOM/CRLF korunur; ilk yazmada yedek; `state.json` güncelle; TM/history ekle | Evet (atomik) |
| `tr_set_state` | toplu `reviewed` / `translated` / not | `state.json` + history |
| `tr_disable_unit` / `tr_enable_unit` | `;` ekle / tek `;` çıkar (aynı konum) | CSV atomik |
| `tr_save_name` | kaydın `name_<kod> "…"` satırını değiştir ya da (yoksa) kayıt gövdesine ekle; çapa belirsizse reddet | `.uw` atomik; **ortak kayıt yazıcısı** üzerinden (`save_record_text` çekirdeği genelleştirilir; ikinci yol açılmaz) |
| `tr_import_preview` / `tr_import_apply` | biçim sez/oku, eşle, fark raporu; uygulamada yedek + atomik toplu yazım | Uygulama evet |
| `tr_export` | biçime yaz; hedef proje `languages/` içindeyse reddet | Dışa hedefe |
| `tr_glossary_load` / `tr_glossary_save` | `glossary.toml` oku/atomik yaz | Evet |
| `tr_checks` | `TR001…TR015` koşusu, süzgeçli | Hayır |
| `tr_tm_search` | TM benzerlik önerileri (kaynak/hedef/bağlam) | Hayır |
| `tr_context` | anahtarın bağlam kartı verisi | Hayır |
| `tr_add_language` | `languages/<kod>/` iskeleti (Native şablonundan / boş / dilden kopya); mevcut klasörü ezmez | Evet (yeni klasör) |
| `tr_file_watch`/yenileme | dış değişiklik parmak izi; UI taslağı varken çakışma uyarısı | Hayır |

- **Tek yazma yolu ilkesi:** Kayıt alanları `tables` kanonik motorundan (`table_save_record_fields`); çeviri paneli kayıt alanı düzenlemez, yalnız "Tabloda aç"a yönlendirir. `name_<kod>` satırı için mevcut `save_record_text` çapası genişletilerek tek çekirdek yazıcı kullanılır; `translate/index.tsx`'in eski `saveRecordText` çağrısı "Kayıt Metinleri" sekmesi için korunur ve S13'te aynı çekirdeğe bağlanır (denetim #5: iki yazma yolu riski).
- **Rust çekirdek modülü:** biçim ayrıştırıcı/yazıcı + durum hesabı + biçim dönüştürücüler `crates/uw_cli/src/tr.rs` yanında alt modüllere ayrılır (`tr/format.rs`, `tr/state.rs`, `tr/import.rs`, `tr/checks.rs` öneri); `uw_core`'ya dil mekaniği kelimesi **eklenmez** (Perspektif Anayasası; bu bir araç özelliğidir, derleyici dil kelimesi değildir). CLI komutları `main.rs` match'ine eklenir.

---

## 10. Emsal özellik envanteri ve kapsam kararı (maksimum kapsam)

Durum: **S13** = bu yapım görevinde uygulanacak çekirdek; **P1** = sonraki faz; **P2** = uzak/koşullu; **Yapılmaz** = gerekçeli.

| Emsal özelliği (kaynak) | Bizde karşılığı | Faz | Not / gerekçe |
|---|---|---|---|
| Dil matrisi, sütun=diller, satır=anahtar (Tolgee `tolgee-platform.md:35`) | Dil seçici + dosya listesi + hedef dil görünümü; çok dilli yan yana matris görünümü | S13 (tek hedef dil görünümü) / P1 (yan yana iki dil sütunu) | Tek hedef dil görünümü S13'te; tüm dilleri tek tabloda göstermek büyük dosyalarda okunabilirlik sorunu — P1 "karşılaştırma" sütunu. |
| Durumlar `UNTRANSLATED/TRANSLATED/REVIEWED/DISABLED` + `outdated` (Tolgee) | §3.3 aynı küme; `state.json` + türetme | S13 | `N/A` ve `ORPHAN` ek durumlar. |
| Öneri / oylama / onay / rol kısıtı (Weblate) | Yerel `Onayla/İncelemeyi kaldır` + isteğe bağlı inceleme kilidi | S13 (onay) / P1 (kilit) | Çok kullanıcılı oylama sunucu ister; ekip akışı Git PR. |
| TM: benzerlik % + kaynak + bağlam (Tolgee/Weblate) | `tm.jsonl` + `tr_tm_search` + panel önerileri; "Uygula" taslağı | S13 (yerel TM + benzerlik) / P1 (paylaşılan TM) | Benzerlik algoritması kendi yazımımız (normalize + sözcük/kenar benzerliği). |
| Sözlük (glossary) + terim denetimi (Tolgee/Weblate) | `glossary.toml` + `TR005` + "Sözlükten uygula" | S13 (MVP) / P1 (terim önerisi/oylama) | `do_not_translate`, `forbidden`, çekim notu. |
| Yorum / değişiklik geçmişi / aktivite (Tolgee) | `comments.jsonl`, `history.jsonl`, panel sekmeleri | S13 (geçmiş + not) / P1 (iplikli yorumlar, aktivite ekranı) | Zaman/kişi `yerel`; kimlik doğrulama yok. |
| Toplu işlemler (durum, temizle, otomatik çeviri; Tolgee batch) | §8.2 toplu durum/devre dışı/TM/sözlük/kopyala | S13 (durum+devre dışı+kopyala) / P1 (TM/sözlükten toplu taslak) | Toplu işlem daima yedek + ön izleme. |
| İçe/dışa aktarma çok biçimli (Tolgee 24, Weblate 50) | Warband CSV, iki dilli CSV/TSV, JSON (`uw-tr/1`); PO P1; XLSX P2 | S13 (3 biçim) / P1 (PO) / P2 (XLSX) | Yalnız gerçek ihtiyaç biçimleri; kullanılmayan 20+ biçimin adaptörü yazılmaz. |
| `txt ↔ csv` dönüştürme, iki CSV şablonla birleştirme (Warband Mod Localizer, `genel_yapi.md:109`) | Eşdeğeri: `languages/<dil>/*.csv` doğrudan yönetilir; "şablonla birleştirme" = `import --mode merge/update` + eski sürümden anahtar taşıyan rapor (`TR007 orphan` + `eski_anahtar` eşleme raporu) | Kısmen S13 (Warband CSV içe/dışa + merge + orphan raporu) / P1 (eski→yeni anahtar eşleme önerisi) | `.txt`'ten csv üretmek motorun işidir; UW'de kaynak `.uw`/kayıt olduğundan gerekmez. Eski Native sürümünden gelen CSV'yi şablon alıp birleştirme akışı P1. |
| `;` yorum, `.N` türev, `uimain` `\|"` biçim kuralları (warband-l10n) | §2.2 + round-trip testleri; `_QQ_` taraması P2 | S13 | Kod/veri kopyalanmaz. |
| Transifex / dış servis köprüsü (warband-l10n) | Git/PR + CSV/JSON dosyalarıyla dış ekip; dış TMS gerekmez | P1 (PR akışı belgesi) / Yapılmaz (Transifex istemcisi) | Lisanssız eski istemci sarmalayıcısı bakımsız; dış ekip standart CSV/JSON alışverişiyle çalışır. |
| Ekran görüntüsü / oyun içi in-context çeviri (Tolgee) | P2 aday: birime isteğe bağlı ekran görüntüsü/not | P2 | Oyun içi SDK/ekran yakalama maliyeti; Studio'nun mevcut ekran görüntüsü/derleme akışıyla sınanmadan vaat yok (`tolgee-platform.md:53`). |
| Makine çevirisi / AI çevirmen (Tolgee/Weblate) | Yok; sağlayıcı arayüzü P2 | P2 | Dış servis + veri gizliliği + maliyet sahibi kararı (`genel_yapi.md:245`). Yerel LLM de sahibi kararı. |
| MCP / REST API / otomasyon (Tolgee/Weblate) | `uw tr --json` CLI sözleşmesi; MCP P2 | S13 (JSON CLI) / P2 (MCP) | Önce kararlı CLI + JSON; MCP ayrı ajan yüzeyi (`ozet_ekosistem.md:273`). |
| Git + PR topluluk akışı (Weblate) | Proje zaten git; CSV/meta dosyaları diff'lenebilir; `UW_KILAVUZU`/ekip için kısa akış P1 | P1 | Studio'nun Ekip paneli git durumunu gösterir; commit/PR otomasyonu yok. |
| Arayüz i18n: i18next + react-i18next (MIT) | Studio UI metinleri TR/EN (`ui`) — mod çevirisinden ayrı; `SettingsDialog` dil seçici | P1 (ayrı görev; `ozet_ekosistem.md:261`) | Bu tasarım mod içeriği içindir; UI i18n'e karıştırılmaz. Kullanılırsa MIT atfı `THIRD_PARTY_NOTICES.md`. |

---

## 11. Geçiş planı (eski panel kullanıcısı ne görür?)

### Aşama 0 — Çekirdek ve testler (S13'ün ilk yarısı)

- Rust biçim modülü: `CsvDoc` oku/yaz (satır türleri: Etkin, Devre dışı/Yorum, Boş, Bozuk; dosya başı BOM, satır sonu, son satır sonu; UTF-8 katı); `state.json` oku/yaz; atomik yazma + yedek yardımcıları. Testler (sentetik fixture'lar depoda; kaynak metin kopyası yok):
  - Gidiş-dönüş bayt eşitliği: BOM'lu/BOM'suz, CRLF/LF, son satır sonu yok, metinde `|`, `;` yorum ve `;key|` devre dışı, `uimain` `|"…""…"` satırı, yinelenen anahtar, boş değer, `.N` anahtarlar;
  - Değişen satır: yalnız o satırın değeri değişir, diğer baytlar aynı; yeni satır dosyanın baskın satır sonuyla eklenir;
  - UTF-8 olmayan dosya: dokunulmaz, yazma reddedilir, uyarı adı doğru;
  - Atomiklik: geçici dosya + rename; hata simülasyonunda eski dosya sağlam (mevcut `write_file_atomically` test deseni);
  - `state` türetme tablosu (§3.3) her satırı için birim testi; baseline yok → `outdated` değil; `;` → `disabled`;
  - `.N` sıra kayması: snapshot farklı → uyarı, metin değişmez;
  - İçe/dışa aktarma dönüşümleri: Warband CSV → iki dilli CSV → JSON → Warband CSV kayıpsız (not/bağlam hariç); `--dry-run` diske yazmaz; `merge/update/overwrite` tablo testi; yedek dosyaları `.uw-studio/ceviri/yedekler/` altında, `languages/` altında değil.
- `uw tr stats/check/export/import/context` CLI; `--json` altın çıktılar (insta/altın test geleneği; mevcut test düzeni).
- Kaynak çıkarıcı proto: kayıt adları (`name_<kod>` ↔ `name`) + `strings`/`quick_strings`/kayıt metinleri; diyalog anahtarları için kitin `create_auto_id2` kuralıyla eşleme testi (kit derlemesi gereken test "ağır" ise fixture'la; oyun/kit derleme koşusu raporda ayrı belirtilir).

### Aşama 1 — Panel yeniden çerçeveleme (S13'ün ikinci yarısı; yalnız `studio/src/panels/translate/*` + `src-tauri`)

1. Panel üstüne iki sekme: **[Diller]** (yeni atölye) ve **[Kayıt Metinleri]** (bugünkü içerik; 3 sütun, kopyala, kaydet, ham veri aynen korunur).
2. Açılış davranışı: projede `languages/` varsa **Diller** sekmesi; yoksa bugünkü gibi **Kayıt Metinleri** açılır (eski kullanıcı hiçbir şey kaybetmez; alıştığı ekran ilk bakışta karşısındadır). Boş durumda "Dil ekle" sihirbazı önerilir; zorlanmaz.
3. Diller sekmesi: üst çubuk (dil seçici, doluluk %, süzgeç, arama, içe/dışa, denetle), sol dosya listesi, orta sanal liste, sağ bağlam/düzenleyici paneli (§5.1-5.2). İlk açılışta salt okunur tarama + "İlk yedek alındı / Kaynağı temel al" öneri çubuğu; dosya değiştirilmez.
4. `name_<kod>` yönetilen adlar: Diller listesinde görünür; düzenleme "kayıt adı" akışıyla `.uw`'ye atomik yazılır (ortak kayıt yazıcısı); CSV satırı varsa `TR015` bilgisi.
5. Denetim listesi: sağ panelde birim uyarıları + alt panel Sorunlar'a "Çeviri" kategorisi (kod, dosya:satır, tıkla→birim). İstenirse `store` üst veri akışı S01/S04 ile uyumlanır.
6. Gerçek pencere dumanı: proje aç → Diller → dil seç → satır düzenle → Kaydet → dosyada bayt farkı doğru → kayıt adı düzenle → `.uw` farkı doğru → içe aktar (ön izleme + uygula + yedek) → dışa aktar → `uw tr stats` aynı sayıları verir. Tarayıcı modu (Tauri yok) bugünkü gibi bilgi ekranı (`index.tsx:884-895`).

### Aşama 2 — Deneyim zenginliği (P1)

- TM/sözlükten toplu taslak, iplikli yorumlar/aktivite, inceleme kilidi, iki dili yan yana karşılaştırma, eski sürüm anahtar eşleme raporu, PO içe/dışa, paylaşılan TM dosyası, Git diff/PR akış notu, gerçek `uw tr glossary` komutları.

### Aşama 3 — Uzak/koşullu (P2)

- XLSX, ekran görüntüsü/bağlam eki, isteğe bağlı MT/LLM sağlayıcı arayüzü (sahibi kararı), MCP salt okunur uçlar, UTF-8 olmayan dosya dönüştürme aracı (kullanıcı onayı + yedek + oyun deneyi ile), `_QQ_` eski bozulma taraması.

### Oyun deneyi / CHECKUP adayları (bu tasarımda kesin sayılmayanlar)

1. Mod klasöründeki `languages/<dil>/*.csv` dosyalarının, moda eklenen **yeni** anahtarları (`id|metin`) ve `override` edilen Native metninin Türkçe karşılığını oyunda gerçekten gösterdiği; eski Native Türkçesinin override edilen metinde görünmeye devam edip etmediği (`diyaloglar-ve-ceviri.md:11` [İDDİA]).
2. `ui.csv/uimain.csv/hints.csv` dosyalarının mod klasöründen mi yoksa yalnız oyun kökünden mi yüklendiği.
3. Diyalog sırası değişince `.N` anahtarlarının gerçekten kayıp kaymadığı (kaynak metin değişince eski çevirinin ne olduğu).
4. BOM'suz/CRLF/LF yeni bir dil dosyasının ve `.uw` `name_<kod>` ile eklenen adın oyunda görünmesi.

Bu maddeler `docs/CHECKUP.md`'ye bu görevde **yazılmadı** (dosya kapsam dışı); S13 yapım raporunda CHECKUP adayı olarak önerilir.

---

## 12. Riskler, doğrulanamayanlar, açık noktalar

| Risk / doğrulanamayan | Etki | Önlem / karar |
|---|---|---|
| **Motor davranışı [doğrulanamadı]:** dil CSV'sinin `.txt` metninin yerine geçmesi, yeni anahtarların okunması (`diyaloglar-ve-ceviri.md:11`) | Yanlış "çeviri oyunda görünür" varsayımı | Tasarım oyun davranışına dayanmaz; yazım build hattının mevcut kopyalama sözleşmesine dayanır. Oyun deneyi CHECKUP adayı; sonuç gelene dek "oyunda kanıtlı" denmez. |
| **Kaynak anahtar eşlemesi:** UW diyalog/menü/kayıt anahtarlarının motor anahtarıyla birebir eşlenmesi; diyalogda sıra/tekrar kuralı (`process_dialogs.py:140-160`) | Yanlış anahtara çeviri yazma veya eksik/eskimiş yanlış raporu | S13'te kit çıktısıyla altın test; eşleşmeyen birim `source: null` "yalnız anahtar" modu; anahtar tahmini yasak. |
| **UTF-8 olmayan dosyalar** (`denememod/…/es/party_templates.csv`, `06-the-last-days/…/ru/uimain.csv`) | Bozulma / veri kaybı | Katı UTF-8; salt okunur uyarı; `from_utf8_lossy` ile yazma yok; dönüştürme ayrı P1 iş + yedek + oyun deneyi. |
| **`;` ve `\|"` / `""` / BOM / CRLF kenar durumları** | Satırların bozulması, yorumların kaybı | Ham satır modeli + bayt eşitliği round-trip testleri; değer dışına dokunulmaz. |
| **`.N` sıra kayması** | Çevirinin yanlış diyalog satırına yapışması | Otomatik yeniden eşleme yok; `dialog_order` snapshot + `ORDER-SHIFT` uyarısı + elle düzeltme. |
| **İki yazma yolu / eşzamanlı kaydetme:** `save_record_text` ile `tables` kanonik motoru ayrı; UI tek kayıt kilidi yalnız panel içi (`index.tsx:803-805`) | Son yazan kazanır, kayıt kaybı | Ortak çekirdek yazıcı; dosya parmak izi ile çakışma reddi; atomik yazma; `name_<kod>` için tek yol; eski `saveRecordText` S13'te kanonik çekirdeğe bağlanır. |
| **Mevcut CLI tutarsızlıkları:** `tr.rs` lossy UTF-8, `find`/`rename` `;` satırlarını ayırmaz, `write_missing_names` `\n` ekler | Yanlış arama/yeniden adlandırma, karışık satır sonu | §8.3'te kayda geçti; yeni okuyucu bunları tekrarlamaz; düzeltmeler S13'te testli (kapsam aşılırsa raporlanır). |
| **Meta veri kaybı / paylaşım:** `.uw-studio/ceviri/` git dışı bırakılırsa veya yalnız `languages/` paylaşılırsa | Durum/TM/sözlük taşınmaz, "eskimiş" bilgisi kaybolur | Meta proje içinde, görece küçük, diff'lenebilir (JSON satırları); P1'de tek dosya paket/bundle dışa aktarma; CSV her zaman tek başına çalışır (baseline yok = "doğrulanamadı", asla "eskimiş" değil). |
| **Performans:** 10 bin+ satır, TM benzerlik taraması, tüm dosyaları belleğe alma | UI takılması | Sanal liste, sayfalama, TM'de süzgeç/önbellek; hedef süreler S13'te ölçülür; şimdiden sayı iddiası yok. |
| **Ön yüz test altyapısı yok** (`package.json`, `store.tsx:99`) | UI regresyonu sessiz kalır | Çekirdek mantık Rust'ta testli; UI `tsc --noEmit` + gerçek pencere dumanı; test altyapısı S5-M önerisi. |
| **Lisans sızıntısı** | UW dağıtımında hukuki risk | Tolgee `ee/`'den hiçbir şey; Weblate GPL'den kod/belge kopyası yok; `warband-l10n` kod/CSV yok; i18next/react-i18next yalnız UI i18n'de ve MIT atfıyla. Kod alınacaksa `THIRD_PARTY_NOTICES.md` + raporda belirtilir. |
| **Görev metnindeki yol hatası:** `studio/src-tauri/src/build_project.rs` yok | S13 yapımcısı yanlış dosya arar | Çeviri hattı `crates/uw_cli/src/build_project.rs:645-1021, 1365-1369`; Studio tarafı `studio/src-tauri/src/commands.rs`/`lib.rs` + `crates/uw_cli/src/tr.rs`. |
| **Kapsam kayması:** J-K5 "çok dilli mod" (`ROADMAP.md:929`) `quick_strings.lock` anahtarlarıyla ayrı bir gelecek vaadidir; kodda böyle bir kilit yok | Bu tasarımın var olmayan altyapıya dayanması | Tasarım yalnız bugünkü `languages/` + `name_<kod>` + `uw.toml [languages.*]` gerçeğine dayanır; J-K5 gelecekte bağlanırsa `uw tr` aynı anahtar modelini kullanır (ek uyum noktası). |

---

## 13. S13 için önerilen kabul ölçütleri (özet)

1. **Çekirdek testler yeşil:** biçim round-trip bayt eşitliği (BOM/CRLF/no-final-newline/`;`/`|`/`uimain |"`/yinelenen/boş/UTF-8 dışı), durum türetme tablosu, `.N` uyarısı, `merge/update/overwrite` + `--dry-run` + yedek, atomik yazma; sayılar komut çıktısından rapora yazılır.
2. **`uw tr stats/check/export/import`** gerçek bir proje kopyasında (ör. `denememod` gibi yerel kopyanın **geçici kopyası**, aslına dokunulmadan) çalışır; `stats` sayıları panel sayaçlarıyla aynıdır.
3. **Panel:** `npx tsc --noEmit` temiz; gerçek Tauri penceresinde Diller sekmesi açılır, dil seçilir, birim düzenlenip kaydedilir (dosyada yalnız ilgili satır değişir), `name_<tr>` düzenlenir, içe/dışa aktarma ön izlemeli çalışır, Kayıt Metinleri sekmesi eski davranışını korur.
4. **Veri kaybı:** ilk yazma ve içe aktarma öncesi yedek `.uw-studio/ceviri/yedekler/` altındadır; `languages/` altında yedek/meta dosyası oluşmaz; kesinti/hata simülasyonunda eski dosyalar sağlamdır.
5. **Rapor:** uygulanmayan P1/P2 maddeleri "yapılmadı, nedeni" ile listelenir; oyun deneyi adayları CHECKUP önerisi olarak yazılır.

---

*Bu belge yalnız tasarım önerisidir. Onaydan sonra S13 yapım görevi açılır; bu görev kod yazmaz, commit/push yapmaz.*
