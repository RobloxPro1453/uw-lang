# E3 / Koltuk 1 (dil mimarı) — çapraz sorgu: koltuk 2 (derleyici) ve koltuk 3 (motor)

> Anayasa: Module System = Assembly, UW = Python. Mekanik kelime yok, motor kelimeleri kitten, sıfır tavan, Native üstü
> + sıfırdan. Ölçüm: az genel yapı ("her şeyi kapsatırız"); her yeni kelime turnusolden geçer.
> Bu sorguda doğruladığım kanıt: `lower/mod.rs:455,3075` (`s60..s67` döndürme, "compiler's own" yorumu);
> `module_dialogs.py:152-162` (Native `s64-s67`'ye hitap yazar, `reg65` kullanır; dosyada `s64-67` 95 satır);
> `py/uw_runtime.py:115,119,123,257` (`replace_body`, `prepend_ops`, `append_ops`, `change_option` hazır).

## A. Koltuk 2 — Derleyici mühendisi

### A1. Kabul
1. **Katmanlı boru hattı + tek denetim geçişi (2.1):** `ty.rs`/`check.rs`/`uir.rs`/`regalloc.rs`/`flow.rs`; M'nin
   davranış değişmeden bölünmesi ilk iş. Benim "tek tür modeli" kırmızı çizgimin uygulanabilir hâli; B0'ın içeriği budur.
2. **Yazmaç çakışması kanıtı ve tahsis kuralı (2.3):** `s60-67`/`pos60-63` Native'de canlı (yukarıda doğruladım); çağrı
   grafiğine göre statik pencere + `kit-meta/registers.toml` ölçümü + havuz taşınca hata. Benim "fn başına havuz + her
   çağrıda sakla/geri yükle" önerimden ucuz ve doğru.
3. **`uw_sim` + çekirdek altın test (2.14):** ×1000, yazmaç ezilmesi, `wait` durum makinesi, `break` oyunsuz sınanır.
   Dil kuralı ("sessiz tür yok") ancak böyle bir yorumlayıcıyla düzenli kanıtlanır. En değerli önerisi.

### A2. İtiraz
1. **`system X active when …` (2.5) iki yeni kelime ve ikinci ad alanı mekanizması.** Dosya zaten modül = ad alanı
   (kendi 2.11'i); `system` aynı işi ikinci kez yapar. Koşul için `when` bloğu yeter (bende 2.6). Ayrıca `active in
   mission_template.x` üçüncü bir koşul biçimi. "Bir anlam, bir yapı" ihlali.
2. **`start`/`stop` örneği kendi modelinde çalışmıyor (2.4):** `let h = start veda(a)` dinleyici yereli; öteki
   dinleyicideki `stop h_of(a)` tanımsız bir işleve dayanıyor. Tutamaç bir dinleyiciden ötekine ancak `var`/sınıf alanıyla
   geçer; bu yazılmadıkça örnek gerçek kullanımı göstermiyor. `stop all veda` de ayrı sözdizimi; yöntem çağrısı yeter.
3. **"Pos global/liste/kayıt alanı olamaz; yazmak isteyen x/y/z'yi kendisi saklar" (2.2):** Bu, Assembly eziyetini
   modcuya geri verir (Anayasa 3: eziyet derleyicinin işi). Derleyici `var p: pos` için dört sayı slotu (x, y, z, rot_z)
   açıp okurken `init_position`+`position_set_x/y/z`+`position_rotate_z` üretebilir; kayıp yalnız tam dönüş matrisi,
   belgeli sınır. Ek: `record` (yöntemsiz) ile 27 tablonun adı "kayıt" çakışır; okuyan iki "kayıt" görür.

### A3. Birleştirme
| Çatışma | Sentez |
|---|---|
| `wait` imzası: bende `-> task`, onda çağrı yerinde `start` | İçinde `wait` geçen fn kendiliğinden **akış fn**'idir (imzada bir şey yazılmaz). Çağrı yerinde `start f(..)` zorunlu, `task` türünde tutamaç döner; düz `f()` hata ("bekliyor; `start`"). İptal yöntemle: `h.cancel()`, `veda.cancel_all()`. `stop` kelimesi yok. |
| Çok örnek: bende `task[16]`, onda `max 8` | Tek sınır kelimesi **`max N`** her yerde: `fn patrol(a: agent) max 16`, `class Camp max 16`, `var party.nick: text max 256`, `while c max 10000`. Dolunca `start` `none` döner (`if let`/`if h != none`). |
| Metin/konum yereli `wait`'i geçer mi | Geçmez (onun ve koltuk 3'ün kuralı); hata "kalıcı `var`/sınıf alanı kullan". v1 dürüst sınırı. |
| Yazmaç: bende çağrıda sakla, onda statik pencere | Onunki: statik pencere + ölçülmüş havuz; özyinelemeli fn metin/konum yereli tutamaz (hata). Sakla/geri yükle yalnız UW kodu Native'in ortasında koşarken (`override` önü, diyalog koşulu, menü ekleri). |
| `override`/`wrap{before after}`/`disable` | Tek fiil `override` + `native(...)`. Gövde üst düzeyde tek `native(..)` çağrısı içeriyorsa derleyici bölümler: öncesi → `prepend_ops`, sonrası → `append_ops` (kopya yok, Native yazmaç durumu korunur = onun `wrap` anlamı). Başka her biçim → Native gövdesi `script_uw_native_<ad>`'a kopyalanır. Kapatma = `when false` ya da boş gövde; seçenekte `(eq,1,0)`, kayıt hiç silinmez. `NativeEdit` IR'si (onun 2.6) aynen alınır; ön yüz tek fiil. |
| `record` (yöntemsiz) / `class` | Tek kelime `class`; yöntemler `fn(self)` şekeri (çalışma maliyeti yok), kalıtım yok. Yerleşim onun paralel-liste (sütun) düzeni = benim alan başına blok önerim; aynı şey. |
| Sayı türü: onda gizli `Num(Scale)` otomatik dönüşüm, bende `int`/`number` | Yüzeyde `int`/`number`; içte `Ty::Num(Scale)`. `int→number` örtük; `number→int` (kesir kaybı) yalnız `int()`/`round()`. Kit parametresinin ölçeği ops.json'dan; tam sayı bekleyen yere `number` = hata. |
| Kayıt adı: `new troop veteran` / `new troop "lord_{i}"` | Tek biçim yol: `new troop.veteran { .. }`, şablon `new troop.lord_{i}` (yalnız derleme zamanı). |
| Derleme zamanı: onda `const fn`, makro yok | `const fn` alınır. `inline fn` makro değil tür denetimli açılımdır (UIR'de çağrı yerine gövde); `cf_` koşul zincirine katılma ve 15 argüman sınırı için gerekli, kalır. |
| Eski `while` (öğe düzeyi) | Kalkar; yerini `when` bloğu + `on` alır (onun şartı: çakışma kaldırılsın — kabul). |

## B. Koltuk 3 — Motor uzmanı

### B1. Kabul
1. **Olay adı tabloya bağlıdır, yanlış yerde derleme hatası (G6, 3.4):** "can only be used in" yorumundan atlas eşlemesi;
   yeni kelime yok, veri. Benim tek yol modelimi (`tablo.ad.olay`) motor kuralıyla doğruluyor: `on item.x.weapon_attack`.
2. **Kayıt sözleşmesi derleyicinin malı (tez 2, 3.11, G9, kırmızı çizgi 1-2):** yükleme kancası yok, göç Native'in
   `$bug_fix_version` deyimiyle; `variables.lock` anahtarı (modül kimliği, ad), `uw rename` kilidi taşır. Benim `migrate N {}`
   önerim tam bu deyime iner (0-aralıklı basit tetik + sürüm globali), uydurma `on load` olmadan.
3. **A0 motor kuralı kapısı (4.1):** G6 eşlemesi, G14 yazmaç havuzu, G16 `menu_start_phase_2` hardwired eklemesi; üçü de
   bugün sessiz hata, üçü küçük. `wait`/`override`'dan önce gelmeli.

### B2. İtiraz
1. **"Her kullanıcı ifadesini kendi `try_begin`'ine sar" (3.12):** maliyetli ve anlamı bulanıklaştırır; asıl sorun koşul
   işleminin değer konumunda kullanılması. Tür çözümü: ops.json koşul işlemlerini `-> bool` sayar; deyim konumunda sonucu
   kullanılmayan koşul işlemi = derleme hatası ("`if` içinde kullan"). Sarma yalnız dinleyici/ifade kökünde (bugünkü dağıtıcı).
2. **İki ayrı koşul yapısı: `in mission_template.x {}` ve `system s when f {}` (3.3):** ikisi de yeni sözdizimi. "Yer"
   kanalı bir koşuldur: `when mission.template == mission_template.x { .. }`; derleme zamanında çözülebildiği için derleyici
   tetiği yalnız o şablona koyar (`MissionTarget::Named`). Tek `when`, iki motor kanalı; seçim derleyicinin.
3. **`wait` = "adım globali + uyanma globali" (3.2) tek örneklidir:** aynı akışın ajan başına kopyası (devriye, sinematik
   oyuncu başına) motor globaliyle yapılamaz; koltuk 2'nin slot çerçevesi (`base + k*W + j`) gerekli. Ayrıca
   `mission_template duel {..}` (3.8) ayrı yapı değil, kayıt bildirimidir: `new mission_template.duel { flags = ..;
   entries = [..]; on agent_killed(a: agent) {..} }`. `override fn game.get_troop_wage` de tek yol modelini kırar (`game.`
   ad alanı ile `script.` tablosu); doğru yol `override script.game_get_troop_wage`.

### B3. Birleştirme
| Çatışma | Sentez |
|---|---|
| `game_*` dönüşü | `override script.game_X(..) -> T { return v }`; `return` kitin o gövdede yazdığı **bütün** kanallara iner (G8: `reg0` + `set_trigger_result`), Deney 5 sonucuyla daraltılır. `-> text` kancada `set_result_string`/`s0` (hooks.toml). `on game.X` = çok dinleyici, sona ekleme, dönüşsüz (koltuk 2 ile ortak). Kancada `wait`/sunum işlemi hata (onun kuralı). |
| Saat seçimi | Birimden: `seconds/minutes` = görev saati, `hours/days` = oyun saati; karışık zincir serbest, `uw build` her `wait`'in saatini raporlar. Görev biterken bekleyen görev-saatli örnek **iptal** (onun önerisi, koltuk 2 ile aynı) + uyarı. Bağlam yalnız statik olarak harita kesinse `wait N seconds` hata. |
| `while` sınırı | `while c max N {}`; `max` yazılmazsa varsayılan sınır (Deney 10 ile seçilir), `--debug`'da aşım mesajı. |
| `break` | Native deyimi (G12): sınır yereli 0 + bayrak; `try_for_agents/parties` sınırsız döngüde yalnız bayrak, `uw build` maliyet satırı. |
| Metin türü | Ortak üç katman: geçici (ölçülmüş havuz, blok/`wait`'i geçmez), kalıcı tekil (gizli troop adı, bugün var), kalıcı çoğul (gizli troop aralığı, `max N`). B1.8 + Deney 6 kapanana dek metin kalıcılığı "denenmiş" sayılmaz. |
| Yol haritası | **A0** (onun) → **B0** (koltuk 2 iskeleti + tür çekirdeği) → B → C (C4 modül → C1 `when` → C2 `class` → C9 derleme zamanı; kayıt gövdesi UW ifadesi + H6 görev şablonu buraya, çünkü şablon "yer" koşulunun hedefi) → **M1 deneyi** (eski kayıt yükleniyor) → **E** (`override`, H2) → **D** (`wait`) → … Koltuk 2'nin "E D'den önce"si ve koltuk 3'ün "M1 D/E'den önce"si birlikte. |

## C. Değiştirdiğim fikirlerim
1. **`-> task` imzası bırakıldı:** akış fn çıkarımla; çağrı yerinde `start`; `task[16]` yerine `max 16`; iptal yöntemle.
2. **`capacity` kelimesi bırakıldı:** her sınır `max N` (sınıf, akış, dinamik metin, `while`). Bir kavram, bir kelime.
3. **Yazmaç: "her çağrıda sakla/geri yükle" bırakıldı;** koltuk 2'nin statik penceresi + ölçülmüş havuz; özyinelemeli
   fn'de metin/konum yereli hata ("özyineleme serbest" iddiamı daraltıyorum: yalnız sayı yerelleri).
4. **Metin/konum yerelinin `wait` ötesine taşınması bırakıldı** (v1'de hata).
5. **`override` gövdesinde `native()` konumu artık anlam taşır:** üst düzey tek çağrı = önüne/sonuna ekleme (kopyasız),
   aksi = kopya. Böylece `wrap` ayrı kelime olmadan onun "Native'in yazmaç durumu korunur" güvencesini alır.
6. **`game_*` dönüşü bütün kit kanallarına yazar** (yalnız hooks.toml'un birincil kanalı değil), Deney 5'e dek.
7. **Yol haritası:** A0, E→D sırası, M1 deneyinin D/E önüne alınması, kayıt gövdesi + H6'nın C'ye çekilmesi kabul.
8. **Korunanlar:** tek `when` (sistem/yer kelimesi yok), tek `override` fiili, kalıcı `pos` = dört slot, `class` adı
   (yöntem şekeriyle), `inline fn`. Sınıf içi dinleyici (örnek başına `on`) korunur ama koltuk 2'nin 4. riski (kare
   maliyeti) ölçülmeden D'den önce gelmez.
