# Devir (`2026-11-28`, tur 15)

> **Perspektif Anayasası (Asla Şaşma!):** **Module System = Assembly, UW = Python.**
> UW ne "küçük Native yamacısı" ne de "hazır mekanik/özellik paketi"dir. Derleyiciye asla mekaniğe özgü kelime (`sprint`, `stealth`, `cooldown`, `teleport` vb.) eklenmez; yalnız evrensel dil yapı taşları ve kitten gelen motor kelimeleri eklenir.

## ÖNCE BUNU OKU

1. **Çalışma düzeni (sahibi, 2026-11-28):** ölçü = dil sınavı (UW ile yazılıp oyunda çalışan gerçek program); her oturum
   bir yapı taşını uçtan uca bitirir; belge diyeti sert; bağlam ~250k'yı geçince yeni oturum. Kodu yalnız Claude yazar
   (DeepSeek yok), haftalık kota haftaya yayılır. Ayrıntı: `.evrim/otonom/KARARNAMELER.md` (2026-11-28 kayıtları).
2. **Çekirdek Dil Meclisi toplandı:** [cekirdek/KARAR.md](cekirdek/KARAR.md). Özü:
   - **P0 kapsatma ilkesi** (sahibinin sözünden: "her şeyi kapsayamayız, her şeyi kapsatırız"): N özel kelime yerine tek
     genel kural. `mission.agents`, `troop.agent` gibi bağlama özel kelimeler **reddedildi**.
   - **Türlü değerler:** her değerin türü var; özellik/alan türe göre çözülür (`a.hit_points`, `a` bir agent ise).
   - **Tür adı = o türün bütün nesneleri:** `for a in agent where a.is_alive`, `for t in troop`.
   - Sahibinin önerileri girdi olarak alınır, olduğu gibi uygulanmaz ve yok da sayılmaz.

## Bu oturumda biten (dilim 1)

- `uw_core`: yereller türlerini taşıyor (`Local { name, kind }`); `find_property`/`field_target` nesne yolunu türe
  çeviriyor (`kind_words`). `for` üç biçim: `0..10` (tam sayı sayar, değişken UW sayısı; eski bin kat hata düzeltildi),
  motor nesnesi (kitin `try_for_<çoğul>` adından çıkarılır), kit tablosu (atlas sayısıyla `try_for_range`).
  `fn f(a: agent)` tür yazımı (`:` jetonu). Testler: `crates/uw_core/tests/kinds.rs` (11).
- Sınav: `examples/alex/features/headcount.uw` (savaşta dost/düşman sayacı) gerçek kitle derlendi; oyun deneyi CHECKUP'ta.
- Testler: çalışma alanı **589 geçti, 0 hata** (+11).
- Önceki ölçüler (bu oturumda yeniden ölçülmedi): `uw coverage` 927/1060 (%87,5, 2026-11-28), `uw view` %21,8 (2026-11-25).
  Tam teknik yol haritası: [docs/dil/DIL_TAMAMLAMA_TEFTISI.md](../dil/DIL_TAMAMLAMA_TEFTISI.md).

## Sıradaki (KARAR.md > S6 sırası)

1. **Dilim 2: `player` tek nesne + canlı `let`.** `player.stamina` (agent alanı), `player.gold` (troop). Önce çakışma
   ölçüsü: kitin `player_*` (çok oyunculu) kelimeleri ile troop/party/agent kelimeleri arasında aynı adlar hangileri?
   Bugün `player.name` vb. `properties.toml`'da mekanizma olarak var; dokunmadan önce listele. Türü bilinmeyen
   getter sonuçları için kitten sonuç türü çıkarımı (`agent.troop_id` → troop) aynı dilimde düşünülmeli.
2. **Dilim 3: liste** (S1 seçenek C) + sıralama sınavı.
3. **Dilim 4: ilişki koleksiyonları** (`for s in party.main_party.stacks`? biçimi kitin "kaç tane + i'inci" ikilisinden;
   ad uydurma yok, meclis kuralı P0'dan geçmeli) + envanter sınavı.

## Haftanın Tuzakları

- `crates/uw_core/src/lower/*.rs` içinde yorum satırında bile `"speed_modifier"`, `"troop_set_name"`, `"get_player_agent_no"`, `"key_is_down"`, `"trp_player"` geçemez (`lower_core.rs` bekçi testi yakalar).
- Sayılar `uw_core` içinde binde birlik sabit noktadır (`×1000`); **nesne tutan yerel ise id'yi olduğu gibi taşır** (`Scaled::Engine`). Yeni bir değer kaynağı eklerken hangisi olduğunu test edin.
- Aynı adlı iç içe yereller aynı Native yereli (`:a`) paylaşır (eskiden beri); tür kapsamla geri gelir ama değer gelmez.
- HUD'da değer üreten her şey `load` ve `run` bloklarına ayrı ayrı yazılmalı (`ui.rs` `begin_block`/`end_block`).
- Warband `.sav` uyumluluğu için `slots.lock` numaraları asla küçülmez.
