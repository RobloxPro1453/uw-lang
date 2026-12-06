# Evre 6 denetimi: uygulanabilirlik, tutarlılık, kanıt (ROADMAP x DIL_V1 x ESKI_DENETIM)

> Yalnız okuma yapıldı; hiçbir belge/kod düzeltilmedi. `R:n` = `docs/ROADMAP.md` satırı, `D:n` = `docs/meclis/v2/DIL_V1.md` satırı.

## 1. Uygulanabilirlik: "yalnız kod işi" olmayan adımlar

| Adım | Sorun | Önerilen kapanış |
|---|---|---|
| A2.2 (R:172) | Sonuç "genel dil yolu YA DA motor sınırı"; sınır çıkarsa A-1 "yaratma yok" maddesi ne olur yazılmamış | Sınır çıkarsa A-1 = Native yaratmasını E'de `override menu.start_game_0` ile atlama; sınav E'ye ertelenir |
| A4.1 (R:177) | `mill.uw` eşiği mi, `main.uw` başlangıç altı mı: iki seçenek, "sahibin onayı" | Tek seçenek: eşik `const` olsun, sınav kendi altınını kursun (E2/8 §2) |
| A4.2 (R:178) | "Seçenek yine yoksa" hipotezi; A6 #19 sonucu -> eylem yok | Sınır varsa `engine-facts`'e yaz, sınav menüyü bölsün; yoksa kök `$current_town` |
| A6 #6, #9, #10, #14 (R:195,198,199,203) | "Sonuç -> karar" sütunu karar değil gözlem söylüyor ("kalan süre", "HUD kalır mı") | Her satıra "olumluysa X, olumsuzsa Y" yaz |
| A6 #15 / Deney 10 (R:204, D:228) | `while ... max N` varsayılanı "deneyle seçilir", kural yok | Kural: N = ölçülen donma eşiğinin 1/10'u, 10'un kuvvetine aşağı yuvarla |
| A6 #11 / Deney 5 (R:200, D:384) | "son yazan kazanır mı" -> sonuç kuralı yok | Kazanırsa kanal sırası sabit (`reg0`, sonra `trigger_result`); yok sayılıyorsa `hooks.toml`'dan çıkar |
| A6.2 (R:210) | "Geçmeyen her madde için kök neden" sınırsız | N geçmeyen -> N adet A7.x açılır; A kapanışı onları bekler |
| B3.6 (R:303) | İyi örnek ama `fn(T)->U` D:154-156'da; çalışmazsa DIL_V1 değişir | Şimdiden yaz: çalışmazsa DIL_V1'e "fn değeri yalnız `const`" satırı meclisle |
| C risk 1 (R:384) | `lib/` yasağı olmazsa "bayrak isteğe bağlı" = açık tasarım sorusu | Karar ver (bkz. 2.5) |
| C-perf (R:384) | "64 örnek x her kare" ölçülür, eşik yok | Eşik: +1 ms'yi aşarsa `_alive` taraması yerine boş-liste yığını |
| C6.1 (R:371) | İkinci dal (`std.ui.hud { bars=[...] }`) DIL_V1'de olmayan sözdizimi | Dalı `const fn` ile `ui.hud(bars)` fonksiyonu yap |
| E12 (R:448-451) | Üç aday (a/b/c) için gözlem + kabul koşulu yok; `group` kalkmış (2.1) | Aday başına "geçerse seç" koşulu yaz; `group` yerine `const` küme |
| I-giriş R2, R4 (R:684) | R1 ve R3'ün eylemi var; R2 (items 17 mi 125 mi), R4 (`start` durumu) yok | R2: sınırı `hardwired.toml`'a, aşılırsa `new item` hata; R4: yer tutucu `close` = kit sabiti |
| I5/I9/I tasarım (R:692,700,704) | `{ faction.x: -1.0 }`, `skills = {...}`, `bits`/`coord` literal'leri DIL_V1'de yok | Yüz kodu metin + şema dönüşümü (D:42); nesne literal'i için bkz. 2.9; `bits`/`coord` yeni kelimeyse vazgeç |
| F bitti ölçüsü (R:590,592) | "≥%95 VEYA kalan her op nedenli": kapı hep geçilir | Taban koy: op birimiyle ≥%85 zorunlu |
| H1/H3 (R:657,659) | 30 op boşluğu ve 45 kancanın tablo eşlemesi "eksik çıkarsa" açık uçlu | Eşleme A0.8 `event_tables.toml`'dan; eksik sayısı H açılışında komutla yazılsın |
| M-D1/M-D2 (R:864-866) | `triggers.lock`/`migrate` kararı M'de ama aynı deney A6 #13/#16'da (2.13) | Karar yeri A'nın sonu olsun |
| N2 (R:906) | "Dilde eksik ise O'dan önce kapanır" üst sınırsız | "Dilde-eksik" kovasına ayrı tahmin ve O'yu kaydırma kuralı |

## 2. Tutarlılık

1. **`group` hâlâ yeni yazım** (R:416-419, 448, 450-451, 690, 702; "bilerek yapılmayan" R:321, 386): `group kingdoms: faction`, `new faction.x in kingdoms`. D:62 `group`'u kalkanlar listesine koyar; D:96 `new` başlığında `in` yok. Kapanış: `const` küme + `x in S` (D:208) ya da DIL_V1'e meclisle satır.
2. **`pub use`** (R:788): K-K1 prelude `pub use` der; `pub` yok (D:62, 262). Kapanış: "yalnız `import`".
3. **`migrate from N`** (R:866, 880) vs `migrate to N` (D:85, 400). M-K3 ayrıca "kelime listesine girer" der; D:51 zaten listede, B3.9 (R:307) zaten ayrıştırıyor.
4. **`$uw_save_schema` sahibi belirsiz:** B3.9 (R:307) ve D:400 "A0'da `variables.lock`'a girer" der; A0.1-A0.11'de adım YOK; M2 (R:873) yazılışı M'ye koyar. `migrate`'in açılışı da B (S1 sonrası, R:307) ile M9 (R:880) arasında iki yerde. Kapanış: A0.12 ekle ya da B3.9/D:400'ü "M2" yap.
5. **`lib/` dinlemez** (R:339, 909) vs D:259-260 "kütüphane dosyası dinleyici içerebilir". `lib/`/`std/` klasör adı da derleyiciye sabitleniyor. Kapanış: tek karar; DIL_V1 kazanırsa yasak yerine "hiç import edilmeyen dinleyici" uyarısı.
6. **std yeri:** C1.5 (R:342) "repo kökünde `std/`" vs D:265 ve K-K1 (R:787) `crates/uw_core/std`. Aynı iş C1.5 ve K-K1/K6'da iki kez planlı (K girişi "C'de bitti" der, R:783). Kapanış: tek yol `crates/uw_core/std`.
7. **Kelime listesi sözleşme testi:** D:46 `keywords.rs`; ROADMAP `word_contract.rs` (R:124), `ebnf_words.rs` (R:251), `kit_vocab.rs` (R:945). Ayrıca B0.8 (R:251) EBNF'i `CORE-v0.md` Ek A'ya yazar; DIL_V1 zaten tam EBNF (D:64-158), O1 `CORE-v1`'e taşır: iki EBNF kaynağı.
8. **O-K1 "≈33 sözcük"** (R:927): D:49-57 tablosu sayılınca 56 sözcük + 6 birim. Kapanış: sayı komuttan.
9. **Nesne literal'i grammar'da yok:** D:325-326 `entries = [ { flags = ..., count = 1 } ]` kullanır; `primary` (D:143-146) yalnız demet ve `[ ]` liste. Kapanış: `{ ad = ifade, ... }` kayıt literal'ini `primary`'e ekle.
10. **`after` değeri:** D:436 `N = after D { }` + `N.cancel()` der; D:126 `after_stmt` deyim; D4 (R:509,518) tutamaç dönüşünü söylemez. Kapanış: `after` akış başlatıp `flow` döndürsün diye grammar'a ekle ya da göçü "iptalsiz" yap.
11. **`if`-ifadesi ve `in`:** R:321 "bilerek yapılmayan: `if`-ifadesi, `in` üyelik" ama D:131, 135, 208, 221'de var ve hiçbir durakta adımı yok; D:371 comptime örneği `if` ifadesi kullanır. Kapanış: B3'e iki adım; R:321 düzelt.
12. **`enumerate`** (D:368) ne kelime listesinde ne ROADMAP'te (`grep enumerate ROADMAP` = 0). Kapanış: `for (i, v) in list` desenine indir ya da std fonksiyonu.
13. **Aynı iş iki durakta:** hardwired eksikleri A0.7 = E1 (R:111, 422); şema `default` C5.2 = E1 (R:365, 423); `aspects.toml` A0.9 (R:116) = C4.2 (R:359); `s68+/pos64+` A0.6/A6 #2 = E5 (R:432); W1-W4 A6 #6-9 = D8 (R:522); Deney 13/6 A6 #3,#12 = B2.8 (R:292); `triggers.lock` kararı Deney 8 (A6 #13) = "G6 deneyi" (R:470, 667; G6 bir adım) = M-D1 (R:864). Kapanış: tek sahip A6, diğerlerinde "bkz. A6 #n".
14. **`ms` durağı:** E14-4 (R:457) ve E (R:487) "H4"; çekirdek G2 (R:618), tamamlama H2 (R:658); H4 presentation. Kapanış: "H4" -> "G2/H2".
15. **Başvuru kayması:** A4.2 "A6 #17" (R:178) = Deney 15/E-3; menü sınırı #19 (R:208). D:444 "(A1)" = ROADMAP'te A2.2.
16. **Kimlik çakışmaları:** `W1/W2` uyarı kodu (R:274, 289, 689) ve deney (R:195-196); hata kodu `E1..E8` (R:243, 274) ve E-adımları `E1..E14`; `I1` deney (R:207) ve adım (R:696); `O1/O2` deney (R:280, 290) ve O-adımı (R:945-946); ESKI_DENETIM `K1-K4`, M3 `K1-K13`, K durağı `K1..K8`. Kapanış: hata/uyarıya `UW-E001` öneki, deneye `DX-`.
17. **Rakam:** R:17 "altın kanıtlı ≥ 900" (%84,9) vs O-K2 (R:937) "hedef ≥ %90".
18. **Test adları:** A0 `native_ranges`/`no_native_names` (R:102,117,139) vs O (R:932-933) `native_names`/`slot_native_range`.
19. **`uw new --empty`** (R:687, 697) vs `uw new --preset native|empty` (R:705). Tek biçim.
20. **K-K4 listesi** (R:791-795): `sprint, stealth, teleport...` "yalnız-std" başlığında, sonra "std'ye girmez" der; Anayasa 2 ihlali gibi okunur. İki kutuya ayır.
21. **Gerileme seti vs C:** her durak sonu A-1 Alex oynanır (R:59, 255, 586) ama C1.1 (R:335) importsuz proje hata, C2.4 (R:349) madde düzeyi `while` hata -> `examples/alex` C'den sonra derlenmez, ve dosyalar değiştirilmez (R:121, 157). Kapanış: C sonrası set A-1'i `examples/c2_alex` olur; alex dondurulmuş.
22. **Eksik dosya:** `docs/meclis/v2/SINAVLAR.md` (R:6, 59; D:9) diskte yok (`ls docs/meclis/v2`: DIL_V1, ESKI_DENETIM, KARAR, SABAH, TASARIM, calisma).
23. **Tek etkin durak:** B0 girişi yalnız A'nın ilk adımını ister (R:229), B ise A6 sonuçlarını (R:267) ve A6 sahibi oturumu ister. Kapanış: "B0, A1 bitince başlar; B2 A6'yı bekler" yaz.
24. **Kit dışı adlar:** D:61 "`mission.time` tek istisna" ama `build.debug` (D:372), `vn.*` ve `key.f12` ile `key.pressed(numpad_4)` (D:271, 372) iki yazım. İstisnaya `build` ekle, tuş yazımını tekleştir.

## 3. Kanıt örneklemi (12 iddia + ek, dosyadan açıldı)

| # | İddia | Sonuç | Not |
|---|---|---|---|
| 1 | `module_constants.py:950-953` `slot_troop_relations_begin = 0`, `trp_heroes_end` 463 (R:78) | KAYMIŞ (+3) | `begin = 0` :953; 463 `ID_troops.py:464` (`trp_heroes_end = 463`), kitte :1376/1401 bağlı |
| 2 | `module_scripts.py:40387-40394` `troop_set_slot(.., troop2 + 0)` | DOĞRU | :40387-40391 iki yönlü |
| 3 | `module_constants.py:540` `slot_town_trade_good_prices_begin = 250` | DOĞRU | :540; :539 `=249` |
| 4 | `lower/mod.rs:1225` `highest_slot` yalnız adlı sabit; `:538` `above_kit` | DOĞRU | önek filtresi `slot_{kind}_` |
| 5 | `lower/mod.rs:2779` bilinmeyen=sayı; `:2814` `_id/_no` sezgisi | KAYMIŞ/yarım | :2779 `expr_kind` başlığı; `_id/_no` :2813-2814 doğru; "bilinmeyen=sayı" kararı :2779'da değil |
| 6 | `parse.rs:861-877` zincir karşılaştırma `(a<b)<c` | DOĞRU (+2) | `cmp_expr` :863-878 `left = binary(..)` döngüsü |
| 7 | `lex.rs:261, 301` 3 ondalık kesme; yapışık birim | DOĞRU | :261 `.take(3)`; :301 `word_ahead` -> `Duration` |
| 8 | `module_scripts.py:18580` "Do not change pos63" | DOĞRU | :18580 |
| 9 | `alex/main.uw:20` `add_gold(400)`; `mill.uw:19` `>= 500` | DOĞRU | ikisi birebir |
| 10 | `core_build.rs:35, 217-233` `MULTIPLAYER_PREFIX` | DOĞRU | :35 sabit; `player_templates` :216-233 |
| 11 | `module_dialogs.py:152-162` `s64-67`; dosyada 95 satır | DOĞRU | `grep -c "s6[4-7]"` = 95 |
| 12 | `lower/mod.rs:455,3077` `s60..s67`; `:3005` `pos56`; `lib.rs:178` `disable(native.character_creation)` | DOĞRU | `pos56` :3006 (+1); `lib.rs:178` birebir |
| ek | `process_dialogs.py:68` 15 durum; `module_animations.py:77` | DOĞRU | 15 sayıldı |
| ek | staging `module_game_menus.py:77-93` değirmen koşulu | DOĞRU | `store_troop_gold` -> `ge 500000` -> `has_mill eq 0` (B4 doğrulandı) |
| ek | `view.rs:44` `measure`; `lower/mod.rs` 3963 satır | DOĞRU | `wc -l` |
| ek | R:693 "27 tablo" | DOĞRU | `kit-meta/records` 27 dosya |
| ek | R:699 "49 betik var, 21 kanallı yazılmamış uyarı" | **YANLIŞ** | `kit-meta/hooks.toml`: 49 başlık, 30 kanallı, 19 `channels = []`; "21" hiçbir sayıma uymuyor |

## 4. Düzeltme listesi (öncelik sırasıyla)
1. R:321, 386, 416-419, 448-451, 690, 702: `group` -> `const` küme + `x in S`.
2. R:307 vs 873 ve D:400: `$uw_save_schema` sahibi; R:866, 880 `migrate from` -> `to`.
3. R:339, 909 vs D:259-260: `lib/` dinleme kuralı tek karar.
4. R:342 vs 787/D:265: std yeri; R:788 `pub use` sil.
5. R:699: "21" -> komut çıktısı (30 kanallı).
6. R:927 "≈33", R:17 vs 937: rakamları komuttan.
7. R:59, 255, 336, 349: gerileme setinde alex'in C sonrası kaderi.
8. 2.13'teki yedi çift: tek sahibe.
9. Grammar boşlukları: R:321 `if`-ifade/`in`, D:368 `enumerate`, D:325 nesne literal'i, D:436 `after` değeri.
10. R:178 "#17" -> "#19"; R:457/487 "H4" -> "G2/H2"; SINAVLAR.md eksik.
