# Denetim 2026-12-12/03 — sim / atlas / syntax / diag + kalan crate'ler

## Kapsam özeti

Bu denetimde `Cargo.toml:3-19` workspace üyelerinin tamamı incelendi (kapsam dışı crate bırakılmadı): `uw_sim`, `uw_atlas`, `uw_syntax`, `uw_diag` derinlemesine; `uw_easy`, `uw_check`, `uw_record_patch`, `uw_patch`, `uw_lower`, `uw_emit`, `uw_kitrun`, `uw_decomp`, `uw_core`, `uw_cli`, `uw_studio` ise kaynak taraması + kritik noktaların tek tek okunmasıyla denetlendi. Kanıtlar `dosya:satır` biçimindedir; motor davranışı iddiaları `Module_system 1.171/header_operations.py` ve `kit-meta/anlam/islemler/*.json` ile karşılaştırıldı, kanıtlanamayanlar açıkça "şüphe" diye işaretlendi.

---

## Bulgular

### [KRİTİK] `position_move_x/y/z` yerel/global ayrımını yok sayıyor; her zaman global kaydırıyor

- **Kanıt:** `crates/uw_sim/src/ops.rs:1317-1336` — üç op da yalnız `args[1]`'i (santimetre) okuyup `positions[p].x_um/y_um/z_um`'a doğrudan ekliyor; opsiyonel 3. argüman hiç okunmuyor. Karşı kanıt: `Module_system 1.171/header_operations.py:319-322` "`[0 = local; 1=global]`" diyor; `kit-meta/anlam/islemler/ops-02.json` (`position_move_x`) notu da "`[value]` 0 = yerel, 1 = global, isteğe bağlı" diye doğruluyor.
- **Neden sorun:** Yerel taşıma, konumun kendi dönüşüne göre eksenlerde kaydırma demektir; verilmezse motor varsayılanı da yereldir. Sim, döndürülmüş bir konumda `position_move_x(pos, 100)` çalıştıran her senaryoda yanlış dünya koordinatı üretecek ve bu hata sessizce doğru sonuç sanılacak — sim'in bütün varlık sebebi (motorsuz prova) tam burada boşa düşüyor.
- **Öneri:** 3. argümanı okuyun; `1` ise küresel, yoksa/0 ise `Pos.rot_z_deg` (ve x/y dönüşleri) üzerinden yerel taşıma uygulayın. Üç argümandan fazlasını `BadArity` ile reddedin (bkz. aşağıdaki "sınırsız ek argüman" bulgusu).

### [ORTA] `position_rotate_z`'nin `use_global_z_axis` bayrağı sessizce yutuluyor

- **Kanıt:** `crates/uw_sim/src/ops.rs:1345-1352` — `require_min_arity(op, 2)` ile 2+ argüman kabul ediliyor ama yalnız `args[1]` okunuyor; 3. argüman (`use_global_z_axis`) ne okunuyor ne reddediliyor. Karşı kanıt: `header_operations.py:326` ve `kit-meta/anlam/islemler/ops-02.json` (`position_rotate_z`, 3. parametre "isteğe bağlı 0/1").
- **Neden sorun:** Bayrak 1 iken motor konumu küresel Z etrafında döndürür (konumun kendisi de değişir); sim yalnız `rot_z_deg` muhasebesini artırıyor. Bayrağı veren senaryo sim'de farklı sonuç üretir, hata da çıkmaz.
- **Öneri:** Bayrağı açıkça modelleyin ya da `1` değerinde `UnsupportedOp` dönün; sessizce uyguluyormuş gibi yapmak en kötüsü.

### [ORTA] `try_for_agents`'in `[pos], [radius]` filtresi yok sayılıyor

- **Kanıt:** `crates/uw_sim/src/ops.rs:425-442` — imza yorumu bile "`<dest>, [pos], [radius]`" (`ops.rs:425`) derken gövde yalnız `args[0]`'ı yazıyor ve `self.agents` listesinin tamamını kopyalıyor (`ops.rs:429`); yarıçap filtresi uygulanmıyor, ek argümanlar sınırsız kabul ediliyor.
- **Neden sorun:** Yarıçapla filtreleyen senaryolar sim'de filtreden geçmemiş ajanları da gezer; yanlış pozitif "çalıştı" sonucu üretir.
- **Öneri:** Filtreyi modelleyin ya da `pos`/`radius` verilirse `UnsupportedOp` dönün.

### [ORTA] Sim "opsiyonel argümanlı" op'larda sınırsız ek argümanı sessizce kabul ediyor — tutarsız disiplin

- **Kanıt:** `require_min_arity` kullananlar: `position_move_*` (`ops.rs:1318,1325,1332`), `position_rotate_*` (`ops.rs:1346,1395,1403,1411,1419`), `try_for_agents` (`ops.rs:427`), `display_message`/`display_log_message` (`ops.rs:1938,1957`, renk sonrası argümanlar okunmuyor). Buna karşılık `troop_add_item` (`ops.rs:1171-1173`), `party_add_leader` (`ops.rs:1654-1656`) ve `set_visitor` (`ops.rs:1890-1892`) üst sınırı denetleyip `BadArity` dönüyor.
- **Neden sorun:** Aynı dosyada iki farklı disiplin var; hatalı/yarı yazılmış op listeleri (`position_move_x`'e yanlışlıkla 4. argüman) sim'den geçip oyunda patlayacak ya da yanlış davranacak. Sim'in kendi dokümanı "bilinmeyeni sessiz geçme" iddiasında (`crates/uw_sim/src/lib.rs:3-4`).
- **Öneri:** Kit imzasındaki gerçek maksimuma göre her op'ta üst sınır denetimi; bilinçli olarak modellenmeyen argümanlar için `UnsupportedOp`.

### [ORTA] Trig ailesi (`store_sin/cos/tan/asin/acos/atan/atan2`) sabit ×1000 kullanıyor, `fixed_point_multiplier`'ı hiç okumuyor

- **Kanıt:** `crates/uw_sim/src/ops.rs:624-642` (sin/cos/tan: girdi `/1000`, çıktı `×1000`), `ops.rs:647-670` (asin/acos/atan `/1000`, atan2 girdileri ham), yardımcılar `ops.rs:2310-2317`. Oysa `set_fixed_point_multiplier` değeri `Vm.fixed_point_multiplier`'a yazıyor (`ops.rs:812-819`) ve başka op'lar (konumlar, `convert_*`) bu alanı kullanıyor; trig ailesi kullanmıyor. Kit: `header_operations.py:1177-1179` ("Default is 1"), `header_operations.py:1184-1202` (tüm trig op'ları `*_fixed_point` parametreli).
- **Neden sorun:** Çarpanı 100 (harita senaryolarında yaygın) ya da 1 olan her senaryoda trig sonuçları sim'de 10–1000 kat yanlış çıkar; hata verilmez. `store_atan2` girdilerinin ölçeksiz okunması tesadüfen doğru ama çıktı ölçeği yine sabit 1000 — iç tutarsızlık da var.
- **Öneri:** Girdi/çıktı ölçeğini `self.fixed_point_multiplier`'dan alın; çarpan 0 ise mevcut `DivisionByZero` korumasını trig'e de uygulayın. (Projenin ×1000 varsayımı `docs/meclis/DEVIR.md:272`'de kayıtlı; bu yüzden bulgu "dokümante sapma" değil, çarpan değişince sessizce yanlışlaşan bir varsayım.)

### [ORTA] `position_rotate_x/y` + `*_floating` + `get_rotation_around_x/y` ölçekleri kendi içinde tutarsız

- **Kanıt:** `crates/uw_sim/src/ops.rs:1394-1408` tam dereceyi ×1000 ile milli-derece olarak saklıyor; `ops.rs:1410-1424` `*_floating` formları girdiyi olduğu gibi milli-derece kabul ediyor (yorum: `ops.rs:1377-1379`); `ops.rs:1380-1393` `get_*` saklanan milli-dereceyi geri veriyor. Yani `position_rotate_x(pos, 30)` + `position_get_rotation_around_x` = **30000** dönerken, aynı fiziksel dönüş `position_rotate_x_floating(pos, çarpan×30)` + get ile çarpana bağlı başka bir sayı veriyor. Karşı kanıt: `header_operations.py:340-343` ("angle in degree × fixed point multiplier"), `kit-meta/anlam/islemler/ops-02.json` (`position_rotate_x` birimi `degrees`, `position_get_rotation_around_x` birimi `degrees` — güven: orta).
- **Neden sorun:** Çarpan 1000 değilse `rotate_x` ile `rotate_x_floating` aynı açıda birbiriyle uyuşmayan sonuçlar üretir; sim'in kendi içinde bile tutarlı olmayan bir model. (Not: kitle birim kanıtı "orta" güven seviyesinde olduğundan derecenin motor anlamı ayrıca şüphelidir; ama iç tutarsızlık koddan kesindir.)
- **Öneri:** Saklama ölçeğini tek kaynaktan (milli-derece) koruyun ama `*_floating` girdisini güncel çarpanla çevirin ve `get_*`'ın dokümante birimini netleştirip teste bağlayın.

### [ORTA] `resolve_name` yazım hatalarını sessizce yeni geçerli kimliğe çeviriyor (dokümantasyonla da gerilimde)

- **Kanıt:** `crates/uw_sim/src/lib.rs:552-564` — bilinmeyen her sembolik ad, ilk görülme sırasına göre 1000'den başlayan deterministik bir kimlik alıyor; `lib.rs:2206-2214` (`read_val`'daki `Name`/`Text` dalları) da aynı yola düşüyor. Oysa modül dokümanı `lib.rs:3-4`'te "bilinmeyen işlemler sessiz geçmek yerine hata döner" diyor — işlemler için doğru, adlar için yanlış.
- **Neden sorun:** Yazımı bozuk bir asker/parti adı sim'de sorunsuz çalışır; `uw sim` CLI'ı da seed çözüm sırasına göre kimlik dağıttığı için (`crates/uw_cli/src/sim.rs:150-171,496-502`) aynı senaryodaki ad sırası değişirse kimlikler kayar ve testler anlamsız yeşil kalır. Tasarım tercihi kodda belgeli (`lib.rs:552`), ama sessiz hata tam olarak bu: yanlış ad asla hata vermez.
- **Öneri:** En azından `resolve_name`'in "yeni kimlik üretti" bilgisini raporlanabilir yapın (örn. senaryo sonunda uyarı listesi) ya da CLI tarafında bağlanmamış adları `done{status:"error"}` yapın.

### [ORTA] **[şüphe]** `complete_quest` sim'de hiçbir sorgu op'uyla görünür değil; `check_quest_finished` modellenmedi

- **Kanıt:** `crates/uw_sim/src/ops.rs:1196-1202` — `complete_quest` yalnız `quest_active`'ten çıkarıyor; ne `succeeded` ne `concluded` işaretliyor (karşılaştır: `ops.rs:1203-1235`). `check_quest_finished` bilinçli olarak yok (`ops.rs:1000-1004`, gerekçe: dokümanlarda finished/concluded ayrımı kanıtsız). Kit kenarı: `header_operations.py:550-552` yalnız succeed/fail için "#also concludes" diyor; `complete_quest` yorumsuz.
- **Neden sorun (şüphe):** Kod yorumu (`ops.rs:1181-1188`) bu çıkarımı açıkça belgeliyor, yani gizli hata değil; ama oyunda `complete_quest` sonrası `check_quest_finished`'e bakan bir mod, sim'de ya `UnsupportedOp` yiyecek ya da (finished'i succeeded sanan varyantta) yanlış dala girecek. Motor gerçeği bu denetimde kanıtlanamadı.
- **Öneri:** Oyun denemesiyle (`docs/CHECKUP.md` kuyruğu) `complete_quest` → `check_quest_finished/succeeded/concluded` üçlüsünü netleştirip modeli ona göre sabitleyin.

### [KÜÇÜK] **[şüphe]** `val_lshift`/`val_rshift` negatif veya ≥64 kaydırmalarda sessizce maskeli kaydırma yapıyor

- **Kanıt:** `crates/uw_sim/src/ops.rs:796-810` — kaydırma `as u32`'ye çevrilip `wrapping_shl/shr` uygulanıyor; `-1` → `0xFFFF_FFFF` → pratikte 63-bit kaydırma. Kit kenarı yalnızca "shifts the bits … by value amount" diyor (`header_operations.py:1136-1137`); motorun (C++) bu girdilerdeki davranışı repo içinde kanıtlı değil.
- **Öneri:** Motor davranışı netleşene kadar kaydırma ≥64 ya da <0 ise hata dönmek, sessiz maskelemekten dürüstçe iyidir.

### [KÜÇÜK] `format_string`'de menzil dışı `{sN}` sessizce boşluğa, `{regN}` sessizce 0'a çözülüyor

- **Kanıt:** `crates/uw_sim/src/fmt.rs:16-28` — `reg` dalı `unwrap_or(0)` basıyor, `s` dalı `strings.get(num)` `None` ise hiçbir şey basmıyor; ikisi de hata vermeden ilerliyor.
- **Neden sorun:** Bozuk şablon (`{s128}`, `{reg999}`) sessizce anlamsız metne dönüşür; iki dalın farklı sessizlik politikası da ayrıca tutarsız.
- **Öneri:** İki dalı da aynı politikaya getirin; mümkünse menzil dışını testte görünür yapın.

### [KÜÇÜK] `Arg::Reg` okuması menzil dışında sessiz 0, yazması `BadTarget` — asimetrik sessizlik

- **Kanıt:** Okuma: `crates/uw_sim/src/ops.rs:2205` (`regs.get(..).unwrap_or(0)`); yazma: `ops.rs:2233-2239` (128 üstünü `BadTarget` ile reddediyor). `Arg::Reg(u8)` 128–255 arası değerler taşıyabildiği için bu durum API'den üretilebilir.
- **Öneri:** Okumada da aynı denetimi yapın.

### [KÜÇÜK] Koşulsuz op'lardaki `neg` bayrağı sessizce düşürülüyor

- **Kanıt:** `crates/uw_sim/src/ops.rs:467-513` — `exec_single` `None` dönerse (koşulsuz op) `op.neg` hiç bakılmadan `pc += 1` yapılıyor (özellikle `ops.rs:511-513`). `Op::neg("assign", …)` gibi kurulumlar sessizce bayraksız çalışır.
- **Öneri:** Koşulsuz op'ta `neg`/`this_or_next` bayrağı varsa `BadTarget`/`UnsupportedOp` dönün.

### [KÜÇÜK] **[şüphe]** `party_wound_members`'ta düz i64 toplama taşma riski

- **Kanıt:** `crates/uw_sim/src/ops.rs:1712` — `s.wounded + n` düz toplama (debug derlemede panic, release'de wrap). Pratikte `wounded ≤ count` ve küçük sayılarla tetiklenmez ama `roster_add`'daki `wrapping_add` (`ops.rs:2082`) ile birleşince tutarsız bir model oluşur. Kanıtlanabilir pratik senaryo bulunamadı; o yüzden şüphe.
- **Öneri:** `saturating_add` kullanın.

### [KÜÇÜK] `call_script` her çağrıda callee op listesini klonluyor (performans)

- **Kanıt:** `crates/uw_sim/src/ops.rs:855-858` (`.cloned()`), ayrıca `crates/uw_sim/src/lib.rs:661-665` (`Vm::call` da klonluyor).
- **Neden sorun:** Döngü içinde sık çağrılan scriptler (görev dağıtıcıları) her çağrıda tam op listesini kopyalar. Doğruluk sorunu değil, sıcak yol maliyeti.
- **Öneri:** `Rc`/indeks tabanlı script deposu ya da `exec_frame`'e ödünç verme + iç içe çağrı için ayrı yol.

### [ORTA] `RecordSchema::load_dir` aynı `table` adını taşıyan iki dosyada sessizce son-in-kazan yapıyor

- **Kanıt:** `crates/uw_atlas/src/schema.rs:125-131` — yollar sıralanıyor ama `out.insert(schema.table.clone(), schema)` öncesi çakışma denetimi yok; ikinci dosya birincisini hiçbir uyarı vermeden ezer.
- **Neden sorun:** Kopyalanmış/yanlış adlandırılmış bir şema dosyası sessiz veri kaybı üretir; aynı dosyada duplicate *alan* adı hata verirken (`schema.rs:99-103`) duplicate *tablo* adı sessiz. Kendi içinde tutarsız disiplin.
- **Öneri:** `insert` sonucunu denetleyin; çakışmada dosyayı ve tablo adını içeren hata dönün.

### [ORTA] Aynı şema dosyası için iki ayrı tip ve iki ayrı doğrulama sıkılığı var

- **Kanıt:** `crates/uw_atlas/src/schema.rs:34-79` (`RecordSchema`/`FieldSchema`) ile `schema.rs:191-344` (`Schema`/`Field`) aynı TOML'leri okuyor. İlki yalnız alan adı yinelenmesini denetliyor (`schema.rs:97-105`); ikincisi tip sözdizimi, `none ≥ 0`, bits parçaları, enum önekleri dahil her şeyi denetliyor (`schema.rs:356-387`) — örneğin bozuk bir `ty` değeri `RecordSchema` yolundan sessizce geçer, `Schema` yolundan hata alır.
- **Neden sorun:** Hangi doğrulamanın çalıştığı çağıranın hangi tipi seçtiğine bağlı; "geçerli şema" kavramı tek değildir. Modül yorumu bu ikiliği "additive" diye belgeliyor (`schema.rs:1-5,179-189`) ama farkın kendisi bir tuzak.
- **Öneri:** İki yolu da aynı doğrulayıcıya bağlayın ya da `RecordSchema::from_toml_str`'ye en azından `parse_ty` denetimini ekleyin.

### [KÜÇÜK] `Atlas::has_global` her çağrıda doğrusal tarama yapıyor (performans)

- **Kanıt:** `crates/uw_atlas/src/lib.rs:333-336` — `globals.iter().any(...)`; oysa aynı yapıda `op_index`/`const_index`/`hook_set` gibi HashMap/HashSet indeksleri var (`lib.rs:116-139`), globaller için yok.
- **Öneri:** `global_set: HashSet<String>` ekleyin.

### [KÜÇÜK] `code_index`'teki "deprecated" tespiti imza metnine dayanan kırılgan bir ön-ek varsayımı

- **Kanıt:** `crates/uw_atlas/src/lib.rs:243` — `op.signature.trim_start().starts_with("deprecated")` ile `end_try`/`try_end` seçimi yapılıyor. Atlas dump'ının imza biçimi değişirse (örn. büyük harf, işaret) seçim sessizce tersine döner; bu bir "atlas çıkarım varsayımı" ve testi ayrıca sabitlenmemiş.
- **Öneri:** Tercihi imza metninden değil, dump'ın kendisinden (koda göre ilk/ikinci ad) türetin ya da kuralı bir birim testiyle sabitleyin.

### [KÜÇÜK] **[şüphe]** Atlas tüm `Entry.value` JSON ağacını bellekte tutuyor — 15 MB dump katlanarak şişiyor

- **Kanıt:** `crates/uw_atlas/src/lib.rs:72-73` (`value: serde_json::Value`), `lib.rs:155-161` (dosya önce `String`'e sonra tam ağaca parse ediliyor). Workspace kökü `Cargo.toml:28-30`'da "15 MB atlas.json"dan söz ediyor; `serde_json::Value` temsilinin ham metinden katbekat büyük olduğu genel bilinir ama bu denetimde bellek ölçümü yapılmadı — o yüzden şüphe.
- **Öneri:** Büyük atlaslarda bellek ölçümü yapıp gerekirse `value`'yu tembel/`Box<str>` saklama yolunu değerlendirin.

### [KÜÇÜK] `SchemaError`'un en büyük varyantı ≥128 bayt (clippy `result_large_err`)

- **Kanıt:** `crates/uw_atlas/src/schema.rs:83,97,108,145` — clippy uyarısı bu denetimde koşularak doğrulandı (`cargo clippy -p uw_atlas` → 5 uyarı).
- **Öneri:** `toml::de::Error`'ı `Box`'layın. (Düşük önem; buraya "ölçülmüş kanıt" diye yazdım, şişirme diye değil.)

### [KÜÇÜK] Did-you-mean önerisi her aday için tam matris ayırıyor; aday kümesi büyüyünce kuadratik

- **Kanıt:** `crates/uw_diag/src/lib.rs:320-364` — `edit_distance` her aday için `Vec<Vec<usize>>` ayırıyor; adaylar çağıran tarafta atlasın tüm kimlikleri olabildiğinden (`crates/uw_atlas/src/lib.rs:453-459`, `all_ids`) hata başına binlerce matris kurulması olası. Büyük girdideki gerçek maliyet ölçülmedi — etki şüphe, kod kanıtı kesin.
- **Öneri:** İki satırlı DP (yalnız önceki/satır tutan) yazın.

### [KÜÇÜK] `Diagnostic::render` satırı üç kez baştan tarıyor

- **Kanıt:** `crates/uw_diag/src/lib.rs:51-76` (`line_col` ve `line_text` her çağrıda başa dönüp tarıyor), `lib.rs:128-170` (`render` iki `line_col` + bir `line_text` çağırıyor).
- **Neden sorun:** Büyük dosyada çok sayıda tanılama basmak kuadratik davranır. Doğruluk sorunu değil; yine de aynı dosyada `line_col` sonuçları tek geçişte hesaplanabilir.
- **Öneri:** Tek geçişte (satır, sütun, satır metni) üçlüsünü döndüren yardımcı yazın.

### [KÜÇÜK] `line_col` CRLF satırında `\r`'yi sütun sayıyor

- **Kanıt:** `crates/uw_diag/src/lib.rs:59-64` — `\n` dışında her karakter sütunu artırıyor, `\r` dahil; buna karşılık `line_text` satır sonundaki `\r`'yi kırpıyor (`lib.rs:75`). CRLF kaynakta satır içi bir span sonu sütunu 1 fazla basılabilir / imleç bir karakter kayabilir.
- **Öneri:** `\r`'yi sütun saymayın (ya da `line_text` ile aynı kuralı paylaşan tek kaynak yazın).

### [KÜÇÜK] `catalog_long` const çözücüsü üç crate'de kopyalanmış

- **Kanıt:** `crates/uw_syntax/src/lib.rs:35-57`, `crates/uw_record_patch/src/lib.rs:26-48`, aynı numaranın `crates/uw_check/src/lib.rs:53`'teki kullanımı. Üçü de byte-byte karşılaştırma yapan aynı const fn.
- **Öneri:** `uw_diag`'a `pub const fn` olarak taşıyıp üç yerden çağırın. (Bakım maliyeti; davranış doğru.)

### [ORTA] `uw_cli`'da 83 adet `#[allow(dead_code)]` — kablolanmamış kod borcu açıkça duruyor

- **Kanıt:** Bu denetimde sayıldı (grep): `assets.rs` 21, `core_build_hardwired.rs` 19, `deps.rs` 8, `impact.rs` 7, `flow_json.rs` 6, `graph.rs` 5, `graph_export.rs` 4, `core_build_sounds.rs` 5, `patchload.rs` 3, diğerleri. Yorumlar itiraf ediyor: `crates/uw_cli/src/assets.rs:98` "pinned by the assets tests below", `assets.rs:104,114` "wired into a command by the integrator (wave 10)", `assets.rs:350` civarı SAL-D01 kayıtları.
- **Neden sorun:** "Entegratör bağlayacak" diye bırakılmış API'ler testlerle ayakta tutuluyor; kullanılmayan kod derlenip test ediliyor ama üründe yok — bakım yüzeyi ve kafa karışıklığı. Ölü kodun kendisi zararsız, 83 kez bastırılması kültür sorunu.
- **Öneri:** Her bloğu ya komuta bağlayın ya da silin; "test pinliyor" gerekçesi kalıcı olmasın.

### [KÜÇÜK] `uw sim` CLI'ı `this_or_next|neg|op` sıralamasını çözemiyor

- **Kanıt:** `crates/uw_cli/src/sim.rs:119-121` — `neg` önce soyuluyor, sonra `this_or_next|`; `this_or_next|neg|eq` yazılırsa çıplak ad `"neg|eq"` kalıyor ve sim'de `UnsupportedOp("neg|eq")` oluyor. Testler yalnız tek önekleri kapsıyor (`sim.rs:737-743`).
- **Öneri:** İki öneki de iki sırada soyun (döngüyle).

### [KÜÇÜK] `uw sim` argüman ayrıştırıcısı `reg` ile başlayan meşru adları reddediyor

- **Kanıt:** `crates/uw_cli/src/sim.rs:97-101` — `reg` öneki görülen her string register sayılmaya çalışılıyor; `regiment_x` gibi bir sembolik ad "register … is not reg0..127" hatası alıyor.
- **Öneri:** Yalnız `reg` + tamamen rakam ise register sayın, diğerini `Name` yapın.

### [NOT] `uw sim` seed yüzeyi `uw_sim::Seed`'in yarısı kadar — belgeli ama dar

- **Kanıt:** CLI yalnız 6 anahtarı kabul ediyor (`crates/uw_cli/src/sim.rs:134-142`), oysa `Seed`'de `quest_failed/concluded`, `party_positions`, `party_ai`, üye/tutsak yığınları, liderler, `rng_seed` de var (`crates/uw_sim/src/lib.rs:159-192`). Modül dokümanı CLI tarafında kendi sınırını doğru anlatıyor (`sim.rs:16-42`); çelişki yok, eksik kapsama var. Özellikle `rng_seed`'in CLI'dan erişilememesi deterministik senaryoları sınırlandırıyor.

### [KÜÇÜK] `uw_record_patch`'te `patch_record_entry` ile `patch_new_record` neredeyse satır satır aynı

- **Kanıt:** `crates/uw_record_patch/src/lib.rs:217-284` ve `lib.rs:291-359` — giriş doğrulama, `#n` ayrıştırma, `entry_label`, hits ve hata yolları kopya; yalnız son `Patch` kurulumu farklı.
- **Öneri:** Ortak çekirdeği tek fonksiyona alın.

### [KÜÇÜK] `uw_studio` depolama katmanı okunamayan `.uw` dosyalarını sessizce atlıyor

- **Kanıt:** `crates/uw_studio/src/storage.rs:51-55` ve `storage.rs:58-60` — `if let Ok(t)` kalıbı dosya okuma/UTF-8 hatalarını yutuyor; `rawops.json` hataları ise doğru dürüst raporlanıyor (`storage.rs:44-48`). Kullanıcı bozuk bir dosyayı "yokmuş" gibi görür.
- **Öneri:** Okunamayan dosyayı en azından iç sayaç/uyarı listesine kaydedin.

### [KÜÇÜK] Toplu alan uygulama döngüsü her alan sonrası kaydı baştan okuyor (performans)

- **Kanıt:** `crates/uw_record_patch/src/lib.rs:169-193` — her alan için `record_text` + `read_record_value` (tam kayıt ayrıştırma). Kayıtlar küçük olduğu için pratik etki sınırlı; yine de alan sayısıyla doğrusal değil, çarpımsal.
- **Öneri:** Önce tüm alanları yazıp en sonda tek doğrulama; alan bazlı hata isteniyorsa ilk hatada durmak zaten var olan davranış.

### [KÜÇÜK] **[şüphe]** `uw_easy`'de R14 kuralı imza metninde "reg0" arıyor

- **Kanıt:** `crates/uw_easy/src/ops.rs:119-124` — `mentions_reg0(&op.signature)` alt-dize araması; imza yorumunda geçen "reg0" sözü (örn. "returns … in reg0" yerine geçen başka bir bağlam) yanlış sınıflandırma üretebilir. Gerçek bir yanlış sınıflandırma bu denetimde tek tek gösterilmedi.
- **Öneri:** Kuralı testle sabitleyin ya da gerçekten "dönüş reg0'da" diyen kalıpları daraltın.

### [KÜÇÜK] `uw_check` tek dosyada 4392 satır, 49 test — büyüklük/test oranı zayıf

- **Kanıt:** Bu denetimde ölçüldü: `crates/uw_check/src/lib.rs` tek dosya 4392 satır; crate genelinde `#[test]` sayısı 49 (karşılaştırma: `uw_core` 861 test / ~54.5k satır, `uw_syntax` 65 test / ~3.6k satır). Sayılar komut çıktısından alındı.
- **Neden sorun:** Tek dosyada bu hacim, bölme (modüllere ayırma) yapılmadan incelemeyi zorlaştırıyor; test oranı düşük.
- **Öneri:** Modül sınırlarıyla bölün ve alan-uygulama yollarına kenar durumu testleri ekleyin.

### [NOT] Clippy gürültüsü crate bazında çok farklı; `uw_core` 133, `uw_decomp` 60, `uw_cli` 100 uyarı

- **Kanıt:** Bu denetimde `cargo clippy --workspace --all-targets` koşuldu: `uw_core` (lib) 133 uyarı, `uw_decomp` (lib) 60, `uw_cli` (bin) 100, `uw_easy` 14, `uw_studio` 10, `uw_check` 11, `uw_sim` 3, `uw_syntax` 3, `uw_atlas` 5, `uw_diag` 1. Çoğunluğu `collapsible_if` gibi stil; bu raporda stil uyarıları bulgu yapılmadı. Sayılar yine de bakım sağlığı göstergesi olarak burada.

---

## Temiz çıkan alanlar

- **`uw_syntax` derinlik korumaları:** `MAX_DEPTH=100` / `MAX_EXPR_DEPTH=1024` / `MAX_CHAIN_TERMS=512` sınırları (`crates/uw_syntax/src/lib.rs:657-677`) ve bunları kilitleyen düşmanca test dosyası (`crates/uw_syntax/tests/adversarial_limits.rs`) gerçekten sağlam; 50k argüman, 50k noktalı ad, 20k iç içe süslü parantez gibi girdiler panik yerine tanılama üretiyor (testler mevcut, bu denetimde testler koşulmadı — kod ve test içeriği okundu).
- **`uw_diag` kataloğu:** Kısa/uzun kod birleştirmesi, `severity`'nin katalogdan gelmesi ve bilinmeyen kodların dokunulmadan geçmesi tutarlı (`crates/uw_diag/src/lib.rs:252-316`); `suggest`'in karakter sayımı ve eşitlikte erken adayı koruma kuralları testli (`lib.rs:424-441,483-496,573-578`).
- **`uw_atlas` indeksleme niyeti:** Dialog yinelenen kimlikleri için `id#n` anahtarları, yinelenen ad gruplarının kurtarılması ve `resolve_ref`'teki döngü koruması belgeli ve testli (`crates/uw_atlas/src/lib.rs:170-267,343-371`).
- **`uw_sim` çekirdek yürütme:** Blok atlama tablosu (`ops.rs:271-312`), adım sınırı ve çağrı derinliği korumaları (`ops.rs:326-340`), sıfıra bölmede `DivisionByZero` (`ops.rs:589-594` vb.), koşul arızasında try/loop semantiği ve misyon saati akışı testlerle kilitli (`ops.rs:2384-2705`); bilinmeyen op gerçekten `UnsupportedOp` dönüyor (`ops.rs:2024-2025`). Sabit-nokta konum dönüşümleri (`ops.rs:2301-2307`) ve cm cinsinden mesafe (`ops.rs:1483-1494`) kit birimleriyle uyumlu.
- **`uw_emit` kaçışları:** `py_str` kontrol karakterlerini `\xXX`'e çeviriyor, satır sonlarını kaçırıyor (`crates/uw_emit/src/lib.rs:33-52`) ve üretilen dosyalarda `# -*- coding: utf-8 -*-` var (`lib.rs:144`); `let _ = writeln!` kullanımları `String` hedefli, infallible-işlem kalıbı (sessiz hata değil).
- **`uw_kitrun` güvenlik sınırları:** Staging aşımı denetimi, marker'sız klasörü silmeyi reddetme ve `-B -E -s` ile `PYTHON*` ortamını temizleme doğru uygulanmış (`crates/uw_kitrun/src/lib.rs:396-471`); `quick_strings_seed`'in `split(' ')` filtresi ilk bakışta şüpheli görünse de kitin kendi `load_quick_strings`'iyle birebir aynı (`Module_system 1.171/process_operations.py:121-135`) — bulgu değil. `build()`'in dönüşünde `failed_steps` doluyken bile `Ok` dönmesi çağıranlarca denetleniyor (`crates/uw_cli/src/build.rs:519-521`, `crates/uw_cli/src/build_project.rs:397,1234` ile doğrulandı).
- **`uw_lower` mantığı:** `or_group`'un tek-op varsayımı `is_single`/`is_pure_or` ile korunuyor (`crates/uw_lower/src/lib.rs:244-254,323-338`), `i64::MIN` olumsuzlama taşması iki kez testli (`lib.rs:821-852`); özyineleme üst akıştaki sözdizimi sınırlarına dayanıyor (denetim notu: kendi içinde bağımsız derinlik bağı yok, ama sözdizimi katmanı sınırlıyor).
- **`uw_decomp` derinlik sınırı:** `MAX_VALUE_DEPTH=256` koruması mevcut (`crates/uw_decomp/src/records.rs:720,806-808`) ve `uw_atlas::schema::MAX_TY_DEPTH` ile uyumlu.
- **`uw_core`'daki `expect`'ler:** Temsilî noktalar tek tek okundu; `menu_option_path` eşleşmesi (`crates/uw_core/src/parse.rs:1231-1235`), UIR çerçeve kapatma döngüsü (`crates/uw_core/src/uir.rs:447-455`) ve konum doldurma (`crates/uw_core/src/lower/pos.rs:254-265`, çağıran dörtlükleri garanti ediyor) invariant-guard'lı; rastgele panik bulunamadı. (Asıl kalabalık `uw_core`'un tamamı satır satır okunmadı; 133 clippy uyarısının ağırlığı stil sınıfındandır.)
- **`uw_patch`:** Yalnız tip tanımları + kayıt yardımcıları; `Action` sözlüğü dokümante ve tutarlı (`crates/uw_patch/src/lib.rs:33-92`).
- **`uw_studio` okuma tarafı:** `rawops.json` bulunamaması ve yeni format reddi doğru raporlanıyor (`crates/uw_studio/src/storage.rs:37-48,550-560`); kayıt metinlerinin yanlış kimliğe hizalanmasını engelleyen sayı-eşitliği koruması da var (`storage.rs:61-76`).
