# E1/02 - Tür ve değer modeli, sabit nokta (kanıt toplama, kuram yok)

Kaynak: `crates/uw_core/src/lower/mod.rs` (M), `docs/dil/CORE-v0.md` (C), `docs/arsiv/meclis-cekirdek/KARAR.md` (K). Satırlar bu oturumda okundu; okunmayan yer "doğrulanmadı" diye işaretli.

## (a) Kodda gerçekten olan

Tek bir "Tür" enum'u YOK. Değer türü üç ayrı mekanizmaya dağılmış:

1. **Ölçek** (M:281): `enum Scaled { Lang(Arg), Engine(Arg) }`. Lang = binde-bir (x1000) UW sayısı, Engine = motorun ham sayısı (id, 0/1). Karar noktası `value_path_lang` (M:3115-3257): yerel/global Engine (M:3123-3135), `list.length*1000` Lang (M:3169), kit getter çoğunlukla Engine (M:3244-3257).
2. **Sınır dönüşümü**: `to_engine` (M:2992): `Int/1000` ya da `store_div ... 1000`. Motor işlemine giderken uygulanır (M:678-679, M:3110).
3. **Sayı aritmetiği**: `arith` (M:3381): `+ -` ham; `*` = `store_mul` + `val_div 1000`; `/` = `store_mul 1000` + `val_div`. Sabit katlama i128 ile (M:3395-3402). `emit_compound` (M:2606) `*= /=` için aynısı. `x/0` yalnız literal 0'da hata (M:3390, M:2624).
4. **Nesne türü** (yalnız string): `Local { name, kind: Option<String> }` (M:2687). Tür = atlas tablosunun tekili / kit öznesi (`is_kind`, M:2695). Çıkarım: `expr_kind` (M:2779), `getter_kind` (M:2809; getter adı `_id`/`_no` ile bitiyorsa), `call_kind` (M:2716), `fn_kinds` (dönüş türü, M:1269-1271), `list_kinds`, `global_kinds`. Parametre türü yalnız açık yazımla `a: agent` (M:1825, 1835); geçersiz tür adı hata (M:1826).
5. **Metin**: `Arg::Text("@...")` değeri; getter hedefi `dest_for` (M:3086) `unit == "text"` ise string yazmaç. `str_reg()` (M:3077) `s60..s67` üzerinde 8'li döner (`next_str`, M:456) - derleme boyunca, fn başına değil. Metin içindeki `{expr}` sayıları `reg52..reg59` (M:3850-3852, `text_value` M:3320-3364) ile gösterilir, `to_engine` ile tam birime çevrilir, bir metinde en çok 8 sayı (M:3331, 3347).
6. **Konum**: `pos_reg` (M:3005) `pos56..pos63` döner (`next_pos`, M:375). `(x,y,z)` literal `init_position` + `position_set_*` (M:3014-3041, sabit nokta 1000 kabulü, M:3011-3013). `let p = <konum>` yerel olur, adı yazmaç, türü "position" (M:2398-2402, `POSITION_KIND` M:3839). `p.x` -> `position_get_x` (M:3189-3205). Vektör özellik (`agent.speed`) `vector_get` ile yazmaca (M:3091).
7. **Doğru/yanlış**: ayrı tür değil; koşul değere `cond_value` ile 1/0 (M:~3420, "1 when it holds").
8. **Liste**: `List {base,len}` (M:~293), gizli ardışık slot, kapasite sabit; eleman türü `list_kinds`.
9. **Fonksiyon**: `fn_item` (M:1817-1855): parametreler `store_script_param` ile `:ad` yerellerine (1-tabanlı, M:1837-1841); sonuç `reg0` (C:§4; kit betiği için M:3268). Dönüş türü yalnız `ret_kind` yazılırsa (M:1269).
10. **UI**: `presentation`/`menu` türleri `expr_kind` içinde ad aranarak (M:2796-2797); `create_*` getter'ı `ui` (M:2750-2755).

## (b) Belgede olup kodda olmayan / tutarsız
- K S3 "her değerin bir türü vardır: sayı, metin, doğru/yanlış, nesne": kodda sayı/metin/bool için tür değeri yok; yalnız nesne türü `Option<String>`, sayı = `None` (M:2683).
- K "player tek nesne (C)": "Uygulama dilim 2'de" diye ertelenmiş; kodda `player` hâlâ `player_call` yönlendirmesi (M:2717-2719).
- K S4 "üst düzey `let` canlı ad": `Stmt::Let` yolunda (M:2398) yerel/konum işleniyor; üst düzey canlı `let` kodunu bulamadım (doğrulanmadı).
- K S2 `var name: text`: C:§6 ve kod "metin saklanamaz" diyor (M:2606-2607). Belge ile kod tutarlı, ikisi de "yok"; v1 boşluğu.
- Yazmaç bölümlemesi (`reg52-59`, `s60-67`, `pos56-63`) tek bir kayıt tablosunda değil, dağınık yorum/sabitlerde (M:3850, 3077, 3005; C:§6).

## (c) Yanlış / yarım
- **Sessiz geri düşüş**: `expr_kind` bilinmeyen her şeyde `None` (M:2779-2807); `None` = "sayı". Tür hatası yok. `getter_kind` yalnız `_id`/`_no` sonekli adlarda nesne bulur (M:2814-2818); kod yorumu başka getter'ların sayı sayıldığını kabul eder (M:2745-2746).
- **x1000 hatası riski**: ölçek her yola elle yazılmış. `assign_field` değeri `self.expr` ile alıyor (M:2602-2603), `assign_var` ise `lang_value` (M:2584); iki yolun ölçek kabulü farklı görünüyor (doğrulanmadı, test gerekir). `Local` ölçek taşımaz: `let x = agent.hit_points` (Engine) bir yerele konunca Lang gibi okunabilir mi, tür bunu yakalamaz.
- **Metin değişkene yazılamaz** (M:2606-2608).
- **Yazmaç ezilmesi**: `s60-67` (8), `reg52-59` (8), `pos56-63` (8) KÜRESEL yazmaçlar, derleme boyunca rotasyon (M:3077-3081, 3341-3346, 3005-3009). 9. metin/konum ilkini ezer, hata verilmez (reg52-59 için tek metinde 8 sınırı hata verir, M:3331; s60-67 ve pos için sınır denetimi görmedim). Çağrılan fn aynı yazmaçları kullanırsa çağıranın metin/konum yazmacı ezilir (çalışma zamanı çakışması; test görmedim).
- **Özyineleme**: `fn_item`'de özyineleme denetimi/engeli yok (grep `recurs`: sonuç yok). Sayı parametreleri motorda betik-yerel (`:ad`) olduğundan çalışır; metin/konum yazmaçları küresel, özyinelemede bozulur.
- **Taşma**: derleyici sabit katlamada i128 (M:3396-3401) ama çalışma zamanı `store_mul` motor tamsayı genişliğine bağlı. `docs/KNOWLEDGE.md`'de 64-bit/taşma kaydı bulamadım (grep boş): genişlik KANITSIZ. `a*b` önce çarpılıp sonra /1000 (M:3410): büyük değerde ara çarpım taşabilir.
- **Bölme**: `x/0` yalnız sabit 0'da yakalanır; değişkende motor hatası.
- **Konum ölçeği**: `(0.5, 0.25)` sabit nokta 1000 varsayar (M:3011-3013); modcu `set_fixed_point_multiplier` çağırırsa derleyici bunu bilmez.

## (d) v1 tür modeli neye ihtiyaç duyar (kanıtlı eksikler)
1. **Gerçek `Ty` enum'u** (Number{milli|raw}, Text, Bool, Obj(kind), Pos, List(T)): bugün `Option<String>` + `Scaled` + `Arg` üç yerde çıkarım yapıyor (M:281, M:2779, M:3855); tür hatası tek yerden verilmeli.
2. **Metin değişkeni** (K S2): saklama yeri kararı (oturumluk yazmaç / kalıcı depo). Bugün reddediliyor (M:2606).
3. **Kayıt/sınıf**: yok (K S1: dilim 3 sonrası); `record_ref` yalnız atlas kaydı (M:2800).
4. **Demet / çoklu dönüş**: yok; fn tek `reg0` döndürür.
5. **Konum değeri**: yalnız `let` (M:3047); parametre/dönüş/global/liste konumu yok; yazmaç adı `Arg::Name` olarak sızıyor.
6. **Canlı değer** (K S4): kopya mı canlı ad mı ayırt eden tür yok.
7. **Ölçek türün parçası**: yukarıdaki x1000 hatalarını sessiz bırakmamak için.
8. **Yazmaç tahsisi**: fn-yerel tahsis ya da çağrı öncesi/sonrası kaydet-yükle.

## Gerçek modlardan örnekler (MS'te dize / sabit nokta / konum)
1. Dize yazmacı kopyası + biçim: `warband-opensource-mods/mods/01-anno-domini-1257/module_dialogs.py:1878-1881` - `(str_store_string_reg, s2, s1)` sonra `(str_store_string, s1, "@{s2}, {s0}")`.
2. Sabit nokta çarpanı elle: `warband-opensource-mods/mods/01-anno-domini-1257/module_game_menus.py:4950` - `(set_fixed_point_multiplier, 100)` (aynı dosyada :9886, :12294).
3. Konum -> sayı: `warband-opensource-mods/mods/01-anno-domini-1257/module_mission_templates.py:349-352` - `agent_get_position pos1`, `position_get_x ":x", pos1`, `position_get_y`: modcu `pos1`'i elle seçiyor; UW bunu `pos56-63` rotasyonuna gizliyor.
Ek: `warband-opensource-mods/mods/05-persistent-world/module_generated_scripts.py:22` - `"@{s0}^"+get_skill_name(skill)+": {reg10}"` (metin + sayı yazmacı karışık).
