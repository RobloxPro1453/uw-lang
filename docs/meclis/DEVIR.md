# Devir (`2026-11-29` gece, /loop gözetimsiz)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. **Sahibinin sözü (2026-11-28):** "testleri
> değil derleyiciyi fixliyoruz" — bir sınav programı eksik gösterirse eksik dile **genel kural** olarak eklenir, sınava
> özel kod yazılmaz. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0, `cekirdek/KARAR.md`).

## ÖNCE: BÜYÜK MECLİS — v1'e kadar uzun yol haritası (sahibinin isteği, 2026-11-29)

Yeni oturumda "merhaba"dan sonra (kurulum tamam, durum kısa) **ilk iş budur**; başka işe başlanmaz. Sahibi bütün kalan limiti
bu meclise verdi: **kısa tutma, kendini kısıtlama.**

- **Ne:** `docs/ROADMAP.md`'yi UW v1'e (dilin tamamlandığı nokta, %100) kadar **uzun ve ayrıntılı** bir yol olarak yeniden
  yaz. 2-3 madde değil; duraklar (A, B, C …) projenin sonuna kadar. Her durak "devrimsel" ve yapılmaya değer olsun.
- **Her durakta:** amaç (tek cümle) · neden şimdi · **alt başlıklar ve küçük adımlar** (yalnız "dile X ekle" değil; X'in
  tasarımı, sözdizimi, derleyici işi, testleri, belgesi, sınav programı, kayıt uyumu ayrı ayrı) · bağımlılıklar · bitti ölçüsü
  (**oyunda çalışan sınavlar + testler**; yalnız derlenmek bitti sayılmaz) · bilerek yapılmayanlar · durak sonu **ayrıntılı tarama**
  (oyun + kod + belge; sahibinin kuralı).
- **Biçim de meclisin işi:** yol haritası nasıl yazılır, ne zaman güncellenir, yeni iş nereye yerleşir. Kalıcı kural
  `.evrim/otonom/KARARNAMELER.md`'ye kararname olarak.
- **Yarım iş kalmasın:** aşağıdaki "Sıradaki" listesi, `docs/CHECKUP.md` en üstteki sahibinin oyun sonuçları (5 madde),
  [DENEY] kuyruğu, Qwen kalanları (P4-P6, `cond_not`), krallık araştırması, metin listesi/`fn` metin parametresi ilk
  duraklara yerleşir.
- **Girdiler:** `docs/VISION.md` (hedef), `docs/dil/DIL_TAMAMLAMA_TEFTISI.md`, `docs/dil/CORE-v0.md`, ROADMAP'in "SINAV
  LİSTESİ", `.evrim/otonom/NOTLAR.md` (sahibinin fikirleri: import, koşullu sistemler, tek nesne, canlı değer),
  `docs/bilgi/maden/` (17 modun kazısı), `uw coverage` çıktısı. Gerekirse `cv council --topic "..."`.
- **Bitti:** yeni ROADMAP + kararname + HARITA uyumlu, `cargo test --test docs_map -p uw_cli` yeşil, commit + push, sahibine
  sade Türkçe özet. Ardından meclisin yoluna göre ilk durakla devam.

## Çalışma düzeni

- Kodu yalnız Claude yazar. Ölçü = dil sınavı (UW ile yazılıp oyunda çalışan program). Bağlam ~250k'yı geçince yeni oturum
  (bu gece 600k'ya çıktı: tek pencerede çok iş için katlanıldı, sonraki oturum taze başlasın).
- PATH'teki `uw` kendini günceller; sahibine `cargo install` söyleme. Atlas 2026-11-29'da yeniden döküldü (`globals` alanı).

## Bu gece dile girenler (hepsi testli, gerçek kitle derlendi, push edildi)

| Yapı | Örnek |
|---|---|
| Metin değişkeni | `var title: text = "…"`, `log += ", x"`, `if log == ""` (gizli birlik adı) |
| import | `import sistemler.stamina`; `main.uw` import ederse yalnız zincir derlenir |
| Menü | `menu m { text = "…{n}" on enter {…} option id "…" when c {…} }`, `extend menu.camp {…}`, `m.jump()` |
| Kit globali / slotu / betiği | `global.current_town`, `t.occupation`, `script.give_center_to_faction(a, b)` |
| Konum adı | `let p = player.agent.position`, `pos.move_y(p, 300)`, `p.x` |
| Diyalog | `talk start -> lord_start "…" when c {…}`, `reply …` (Native satırlarının önüne) |
| Yeni kayıt | `new troop x like swadian_recruit { name "X" }` (gövde = kitin kayıt düzeni, `uw_check` denetler) |
| Sahne nesnesi olayı | `on scene_prop.x.destroy(p: prop) {…}` (kaydın kendi tetiklerine) |
| Kayıt uyumu | `quick_strings.lock`, `variables.lock`, `slots.lock` > `[new_<tablo>]` (sona eklenenler tek sayaç) |

## Sıradaki (önem sırasıyla)

1. **Sahibinin oyun denemeleri** (`docs/CHECKUP.md` > Bilinen hatalar üstteki [DENEY] satırları): telefon (düzeldi mi),
   notes, camp, mill, cinema, race, story, friend, guards, tree. Çalışmayanın kök nedeni derleyicide aranır.
2. **Qwen kalanları** (CHECKUP en üst): P4 açıklama denetim testi, P5 metin yazmacı ifade başına, P6 mantık altın
   testleri iki ön yüzde, `cond_not` gözden geçirme.
3. **Yeni krallık sınavı** (ROADMAP son madde): `new faction/troop/town` + `script.*` artık var; ama Native krallık
   aralıkları (`kingdoms_begin..end`, `centers_begin..end`) ve onlarca faction/town slotu gerekiyor. Önce araştırma
   (Native'in `game_start`'ında krallık kurulumu), sonra sınav; oyunda doğrulanmadan bitti sayılmaz.
4. Metin listesi (`list[N] of text`), `fn` metin parametresi/sonucu; `object.field: text`.
5. `kit-meta/aciklama` daha çok kullanılsın (`uw words`, editör ipucu); `player.X` önerisi `agent.X` yazıyor.
6. Kit globali/slotu tür bilgisi taşımıyor (motor değeri): nesne mi sayı mı belirsiz; `lang_value` ölçek kuralı
   (aritmetik, `return`, UW değişkeni, metin) şimdilik yeterli, tür ipucu (`global.x: party`) düşünülebilir.

## Haftanın Tuzakları

- `crates/uw_core/src/lower/*.rs` içinde yorumda bile `"speed_modifier"`, `"troop_set_name"`, `"get_player_agent_no"`,
  `"key_is_down"`, `"trp_player"` geçemez (`lower_core.rs` bekçi testi).
- Sayılar binde birlik (`×1000`); **nesne tutan değer id'yi olduğu gibi taşır** (`Scaled::Engine`). Yeni değer kaynağı
  eklerken hangisi olduğunu test et (`call_kind`, `getter_kind`, `expr_kind`).
- Motor aynı anda tek presentation gösterir; görev tetiklerinde koşul ve gövde ayrı çalışır (her biri tetik değerini
  kendisi okur).
- Std dosyası her derlemeye girer; kullanılmayan fonksiyon atılır, kitin kuramadığı std fonksiyonu yalnız çağrılırsa hata.
- PowerShell here-string ile Rust düzenlerken satır sonu kaybolabiliyor (bir kez `///` yorumu koda yapıştı): derle, bak.
- Warband `.sav` uyumu için `slots.lock` numaraları asla küçülmez; liste blokları yalnız boş slota büyür.
