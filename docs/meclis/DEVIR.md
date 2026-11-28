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

- **PATH'teki `uw` artık kendini güncelliyor** (`crates/uw_cli/src/self_update.rs`). Sahibi sayacı oyunda göremedi; kök
  neden: `~/.cargo/bin/uw.exe` 12:51 tarihliydi, yeni derleyici kodunu hiç almamıştı. Şimdi her açılışta kaynak
  (`crates/**.rs`, manifestler, `kit-meta/`) exe'den yeniyse `cargo install` ile kendini kurup aynı komutu yeni sürümle
  çalıştırıyor (denendi: 13 sn güncelleme, sonraki açılış 37 ms). Alex bu `uw` ile oyuna kuruldu; sayaç oyunda denenecek.

## Sıradaki: sahibinin sözü "ilerlemeyi görmek istiyorum", sınırsız genel dil

Sahibinin örnekleri (menüde Excel, savaşta elde telefon) yalnız örnektir; ölçü, bunların **özel kelime eklemeden** genel
yapı taşlarıyla yazılabilmesi (Python'da fizik motoru yok, ama yazılabilir). Yeni meclis gerekmedi; sıra
`docs/ROADMAP.md` > D5 dilim 2-6. **Sıradaki oturum dilim 2'yi (bellek: liste) uçtan uca bitirir:**
1. Global liste nerede yaşar? Seçenek C (KARAR S1): derleyicinin gizli deposu. Önce kanıt: çekirdek derleme kit
   tablosuna kayıt (gizli troop) ekleyebiliyor mu (`crates/uw_cli/src/build_project.rs`, overlay yazımı)? Ekleyemiyorsa
   en güvenli depo: var olan bir kayıtta kitin kullanmadığı slotlar (`slots.lock` ile), ya da global değişken
   dizisi (`$uw_f_cells_0..63`, `try_for_range` içinde dizinle erişilemez: bu yüzden slot deposu tercih).
2. Sözdizimi: `var cells: list[64]`, `cells[i]`, `cells[i] = v`, `cells.length` (kelime kitten değil: dil kavramı),
   `for x in cells`. Lexer'a `[`/`]`.
3. Testler + sınav programı (10 sayıyı sırala, ekranda göster) + Alex'e ek + `uw build examples/alex`.

## Haftanın Tuzakları

- `crates/uw_core/src/lower/*.rs` içinde yorum satırında bile `"speed_modifier"`, `"troop_set_name"`, `"get_player_agent_no"`, `"key_is_down"`, `"trp_player"` geçemez (`lower_core.rs` bekçi testi yakalar).
- Sayılar `uw_core` içinde binde birlik sabit noktadır (`×1000`); **nesne tutan yerel ise id'yi olduğu gibi taşır** (`Scaled::Engine`). Yeni bir değer kaynağı eklerken hangisi olduğunu test edin.
- Aynı adlı iç içe yereller aynı Native yereli (`:a`) paylaşır (eskiden beri); tür kapsamla geri gelir ama değer gelmez.
- HUD'da değer üreten her şey `load` ve `run` bloklarına ayrı ayrı yazılmalı (`ui.rs` `begin_block`/`end_block`).
- Warband `.sav` uyumluluğu için `slots.lock` numaraları asla küçülmez.
