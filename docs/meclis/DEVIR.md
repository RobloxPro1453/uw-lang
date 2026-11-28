# Devir (`2026-11-29` gece, Büyük Meclis 1. aşama bitti; 2. aşama bekliyor)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.** Derleyiciye mekaniğe özgü kelime
> eklenmez; yalnız genel dil yapı taşları ve kitten gelen motor kelimeleri. **Sahibinin sözü (2026-11-28):** "testleri
> değil derleyiciyi fixliyoruz" — bir sınav programı eksik gösterirse eksik dile **genel kural** olarak eklenir, sınava
> özel kod yazılmaz. "Her şeyi kapsayamayız, her şeyi kapsatırız" (P0, `cekirdek/KARAR.md`).

## ÖNCE (EN ÖNEMLİ): BÜYÜK MECLİS 2. AŞAMA — kota yenilenince, başka hiçbir işten önce

**Sahibinin kararı (2026-11-29 gece), harfiyen önemli:** 29 Kasım'daki meclis (15 duraklı `docs/ROADMAP.md`) **bitmedi**;
yalnız 1. aşamaydı. Kota yenilenince **çok daha büyük ve karmaşık** 2. aşama yapılacak. Bu, projenin en kritik meclisidir:
dil bununla teorik olarak tamamlanmış olacak, geriye yalnız uygulaması kalacak. **A durağına (koda) geçilmez;** önce bu.

- **Akıl almaz bir efor bekleniyor.** Sahibi bütün 5 saatlik pencereyi bu meclise verdi, "kullansınlar bile" dedi; gerekirse
  **onlarca alt ajan** açılsın, ama her biri değsin. Kısa tutmak, özetlemek, yarım bırakmak bu meclisin başarısızlığıdır.
- **Teorik konuşma yetmez:** kod ve belgeler gerçekten okunacak, örnek projeler (`warband-opensource-mods/`, `ornek-modlar/`,
  `docs/bilgi/maden/`, kit) taranacak, iddialar dosyadan kanıtlanacak, çok katmanlı fikir alışverişi (öneri → itiraz →
  sentez, farklı bakış açıları, karşı sınav) yapılacak; sahibinin saymadığı başka her şey de.
- **Mevcut ROADMAP çöpe atılmaz:** temel alınır, sınanır, eksikleri bulunur, **çok daha geliştirilir** (her durağın alt
  başlıkları, tasarım kararları, sözdizimi, riskler, sınavlar, sıralama gerekçesi).
- **Meclisin çalışma biçimini meclis kendisi belirler.** Sahibinin örnekleri (dosyalara bak, mod tara, çok katmanlı tartış)
  birebir talimat değil, yön; konu "akıl sır erdirilemeyecek kadar karmaşık", tek tek "şunu yapın" demek yetmez.
- **Girdiler:** `docs/meclis/v1/KARAR.md` (1. aşama), `docs/ROADMAP.md`, `docs/VISION.md`, `docs/dil/CORE-v0.md`,
  `docs/dil/DIL_TAMAMLAMA_TEFTISI.md`, `docs/CHECKUP.md` (sahibinin oyun sonuçları, Qwen kalanları), `.evrim/otonom/NOTLAR.md`.
- **Bitti:** geliştirilmiş ROADMAP + 2. aşamanın karar belgesi (`docs/meclis/v1/` altında, HARITA'ya işli), kararnameler,
  `cargo test --test docs_map -p uw_cli` yeşil, commit + push, sahibine sade Türkçe özet. Ancak ondan sonra A durağı.

## Sonra (2. aşamadan sonra): ⏵ A durağı — Saha gerçeği (`docs/ROADMAP.md` > A)

Büyük Meclis (`docs/meclis/v1/KARAR.md`) v1'e kadar 15 durak çıkardı (A–O); biçim kuralı kararnamede ("Yol haritası
biçimi"). Etkin durak **A**: yeni dil yapısı yok; oyunda bekleyen her şey kapansın.

1. **Açılış taraması** (ROADMAP başındaki 4 madde) → sonra adımlar sırayla.
2. **A1** başlangıç + C ekranında ad: tek kök hipotezi (motor yaratmayı "bitmemiş" sayıyor); önce derlem (17 mod), sonra deney.
3. **A3** değirmen: ilk şüpheli derleyici — menü koşulunda `and` + kullanıcı `fn` (`has_mill(…) == 0`), `or` hatasının ailesi.
4. **A2** bayrak (`pos.z_to_ground_level`), **A4** gizlilik kütüphane (`fn sees`) — mod kodu.
5. **A5** bütün [DENEY] maddeleri tek sıralı deney turu sayfası (CHECKUP); **A6** `uw log` (rgl_log → UW satırı); **A7** Qwen P4–P6, `cond_not`, `const` süre.

## Çalışma düzeni

- Kodu yalnız Claude yazar. Ölçü = dil sınavı (UW ile yazılıp oyunda çalışan program). Bağlam ~250k'yı geçince yeni oturum.
- PATH'teki `uw` kendini günceller; sahibine `cargo install` söyleme. Atlas 2026-11-29'da yeniden döküldü (`globals` alanı).
- Ölçüler (2026-11-29, komuttan): `uw coverage` 1013/1060 (%95,6); `uw view` 9035/85308 (%10,6); sınav 1/11 oyunda.
- Çalışma ağacında sahibine ait commit'lenmemiş dosyalar var (`examples/alex/main.uw`, `features/goldcounter.uw`,
  `uwlang_icons/`): dokunma, sahibine sor.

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
- `cv council` bu makinede dış motor bulamıyor (CLI yok, DeepSeek bakiyesi yok) ve `.evrim/otonom/MECLIS.md`'yi ezer;
  meclis koltukları Claude ile yazılır.
