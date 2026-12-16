# Legacy altın kasaları (28) — taşıma / emeklilik kararı (Tur2-T15, 2026-12-11)

**Durum: KARARLAR KAPANDI (2026-12-13).** `crates/uw_cli/tests/golden/` altındaki 28 legacy kasanın her biri için
öneri: **TAŞI** (çekirdek lehçesine çevir, core golden olarak yaşasın), **EMEKLİ** (legacy ile
gitsin, karşılığı core testlerinde var) veya **KARAR BEKLER** (K maddesi çözülmeden taşınamaz).
Hiçbir kasanın aynı adlı core ikizi yok; taşıma = girdi yeniden yazımı, kopyalama değil.
Envanter kaynağı: `docs/bilgi/legacy-emeklilik-envanteri.md` §4–5 + bu turun ölçümü
(her kasanın girdisindeki işaretler: `mod` kökü, çıplak `$global`, save/area).

## 1. Gruplar

| Grup | Kasalar | Öneri | Gerekçe |
|---|---|---|---|
| Hata kasaları | error_local_temp, error_option_exists, error_option_unknown, error_unknown_op | **EMEKLİ** | Legacy E0 kodları ve mesaj biçimleri legacy hatta özgü; çekirdek hata davranışı core checker testlerinde pinli. Kasa legacy ile gider. |
| Kayıt kopya/ezme | item_like, town_like, troop_like, faction_override, skill_override | **TAŞI** | Çekirdekte karşılıkları canlı: `new … like …` (patch_new_record köprüsü, Tur2-T7) ve record override (patch_record_entry). Girdiler çekirdek lehçesine çevrilir (`new troop.x like y {…}`, `override troop.x {…}`). |
| Alan / kayıt özel | save_values (K3), area_enter (K2), condition_words (K2) | **EMEKLİ (karar verildi 2026-12-13)** | Sahip devriyle kapatıldı: çekirdekte `area`/`save` yapısı yok ve gerekmez — alan yerleşimleri kodla (scene_prop kayıtları), kalıcılık derleyici kilitleriyle (slots/locks) yazılıyor. Üçü de legacy hattıyla emekli olur; davranış karşılıkları çekirdek testlerinde var. |
| Genel sözdizimi | kalan 16 kasa (aşağıda) | **TAŞI** | Yapılar çekirdekte var (koşul, döngü, menü, diyalog, hook, every, debug menü). Çıplak `$global` kullananlar K4 (lexer `$name` tokenı) ister: ya token eklenir (meclis işi) ya girdi `var` tanımlarıyla/ms{} sarmalıyla yeniden yazılır. |

## 2. Kasa kasa

| Kasa | İşaretler | Öneri |
|---|---|---|
| and_or_not | $global | TAŞINDI (T30; `var` ile yeniden yazım, K4'siz) |
| area_enter | area | EMEKLİ (K2 kararı, 2026-12-13) |
| assign_and_arith | $global | TAŞINDI (T30; `var` ile yeniden yazım, K4'siz) |
| condition_words | area | EMEKLİ (K2 kararı, 2026-12-13) |
| debug_menus | — | TAŞINDI (T17, 2026-12-11) |
| dialog_first_meeting | $global | TAŞINDI (T34; `var` ile yeniden yazım, K4'siz) |
| error_local_temp | — | EMEKLİ |
| error_option_exists | — | EMEKLİ |
| error_option_unknown | — | EMEKLİ |
| error_unknown_op | — | EMEKLİ |
| every_day | — | TAŞINDI (T17; 0.5 saat bloğu çekirdek tam-saat sınırıyla düştü) |
| faction_override | — | TAŞINDI (T26) |
| fn_words | — | TAŞINDI (T17) |
| game_names | — | TAŞINDI (T17) |
| hook_append | $global | TAŞINDI (T34; assign satırı ms{} ile) |
| if_else_chain | $global | TAŞINDI (T30; `var` ile yeniden yazım, K4'siz) |
| in_menu | $global | TAŞINDI (T30; `var` ile yeniden yazım, K4'siz) |
| item_like | — | TAŞINDI (T26) |
| lib_objects | — | TAŞINDI (T21; renown/honor/level okumaları ms{} ile, sınır kasa başında) |
| lib_words | — | TAŞINDI (T21) |
| menu_text_and_options | $global | TAŞINDI (T34; metin/option-değiştirme/remove sınırlarıyla) |
| new_menu | $global | TAŞINDI (T34; `var` ile yeniden yazım, K4'siz) |
| object_words | $global | TAŞINDI (T34; yerleşik nesne kelimeleriyle) |
| override_menu_enter | — | TAŞINDI (T21; debug_menus ikizi) |
| save_values | save, $global | EMEKLİ (K3 kararı, 2026-12-13) |
| skill_override | — | TAŞINDI (T26) |
| town_like | — | TAŞINDI (T26) |
| troop_like | — | TAŞINDI (T26) |

## 3. Sıra önerisi

1. Önce TAŞI grubunun $'siz 10 kasası (debug_menus, every_day, fn_words, game_names,
   lib_objects, lib_words, override_menu_enter, item_like, town_like, troop_like,
   faction_override, skill_override — 12 kasa): çeviri engeli yok.
2. Sonra $global'li 9 kasa: K4 kararı (lexer tokenı) ya da girdi başına yeniden yazım.
3. Hata kasaları legacy hattı düşerken (envanter §6 adım 7-8) emekli olur.
4. save/area üçlüsü: K2/K3 kararı verildi (2026-12-13) — emekli, taşınmaz.

K4 burada kritik yoldu; **meclis kararı (Tur9-T35, 2026-12-11): K4 ertelendi** — core lexer'a
çıplak `$name` tokenı eklenmeyecek (global çözümleme parser/resolver katmanı; talep sürerse
feature-flag'li parser sugar). T30/T34'te 9 kasanın tamamı `var` tanımlarıyla taşındığı için K4
altınlar için zaten gereksizleşti; karar tablosundaki $'li kasalar TAŞINDI işaretli.
