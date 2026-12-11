# SAL-A10 — C-ui deneyi kartı (entegratör CHECKUP'a işler)

> Bu dosya CHECKUP'ın kendisi değildir; entegratör aşağıdaki kartı
> `docs/CHECKUP.md`'ye aynen işler (sıra: sahibi sayfaları arasına).
> Sim senaryosu: `crates/uw_sim/tests/c_ui_experiment.rs` (4 test).
> Arka plan: ROADMAP C6.1 (`docs/ROADMAP.md:517`) — soru oyunda
> cevaplanacak; sim yalnız bugünkü varsayımı sabitler.

## Karta girecek bölüm (aynen)

### C-ui — İki ekran yazısı aynı anda duruyor mu (2 dk)

**Ne değişti:** Ekranda sürekli duran iki yazı/çubuk artık iki ayrı ekran
olarak açılıyor: sol altta dayanıklılık çubuğu ve sol üstte kişi sayısı
("Friends: … Foes: …"). İkisi de oyunun kendi ekranlarını kapatmadan
üstünde durması gereken yazılar. Motor bunları aynı anda gösterip
gösteremeyeceği henüz bilinmiyor; bu deneme onu soruyor. Kurmak için
proje klasöründe bir kez şunu çalıştır:
`cargo run -q -p uw_cli --bin uw -- build examples/alex`, sonra Warband
launcher'ında **alex** modunu seçip **yeni oyun** aç.

1. **İki yazı aynı anda:** Bir sahneye gir (kasaba sokağı gibi, haritada
   değil). (a) Sol alttaki dayanıklılık çubuğu ("Stamina: …" yazısıyla)
   ile sol üstteki kişi sayısı yazısı **aynı anda ve sabit** görünüyor
   mu? (b) Yoksa yalnız biri mi görünüyor, ya da ikisi titreyerek yer
   değiştiriyor mu? Sonuç: (a) … (b) …

**Beklenen:** (a) İkisi de aynı anda, titremeden duruyorsa motor iki
ekranı birlikte gösterebiliyor demektir; her çubuk kendi ekranını
taşıyabilir. (b) Yalnız biri görünüyorsa ya da titreme varsa motor
aynı anda tek ekran gösteriyor demektir; çubuklar tek ekranda
toplanmalı. İkisi de çıkmazsa (sahnede değilsin ya da mod seçili
değil) sahnede tekrar dene.

- **Sonuç:**

## Sim sonucu (karta girmez — entegratör notu)

`crates/uw_sim/tests/c_ui_experiment.rs`, 4 test, hepsi geçti
(`cargo test -p uw_sim --test c_ui_experiment`):

1. `second_read_only_start_replaces_the_first_in_the_single_slot` —
   A açılır (`start_presentation` + `presentation_set_duration 999999`),
   sonra B açılır: simde yuva B olur, A'nın izi kalmaz. Sim tek yuva
   (`Vm.current_presentation`) + tek süre tutar (`src/lib.rs:324-327`,
   `src/ops.rs:1400-1413`).
2. `closing_the_second_does_not_fall_back_to_the_first` — B süre 0 ile
   kapanınca sim A'ya dönmez (yuva hâlâ B). Yığın/fallback temsili yok.
3. `unguarded_keep_alive_frames_flip_the_single_slot_to_the_last_starter` —
   İki korumasız keep-alive karesi üst üste: son açan kazanır, sıra
   tersine dönerse slot da döner. Oyundaki öngörü: titreme ya da tek
   görünüm; ikisi sabit görünürse öngörü çöker.
4. `the_keep_alive_guard_and_background_start_stay_refused` —
   `is_presentation_active` ve `start_background_presentation` simde
   `UnsupportedOp` ile reddedilir, `supported_ops`'ta yoktur.

**Yorum:** Simde iki sunum birlikte var olamaz — ama bu motor kanıtı
değil, mevcut modelin kaydıdır (`docs/KNOWLEDGE.md:94` ile aynı
varsayım). Bayraklar (`prsntf_read_only | prsntf_manual_end_only`,
`kit-meta/records/presentations.toml:14-19`) sunum kaydı alanıdır;
simin kayıt tablosu olmadığından `Vm`'e hiç ulaşmaz. Overlay'li
`on_load` gövdeleri de koşulamaz (yaratma op'ları
`crates/uw_sim/tests/c8_and_farewell.rs`'te reddedilmiş olarak sabit);
senaryo açılış+süre iskeletini koşar.

## K maddeleri (entegratör/sahibi kararı)

- **K1 (oyun cevabı belirler):** Sahibi kartı koşunca (a) çıkarsa iki
  salt-okunur sunum birlikte duruyor demektir; simin tek-yuva modeli
  bu çift için yanlış olur ve temsil kararı (liste/yığın) entegratörün
  işidir — bu şeritte kullanılmayan tip diriltilmedi. (b) çıkarsa
  tek HUD sunumu düzeni (`lower/ui.rs:1-2`) doğru kalır.
- **K2:** `is_presentation_active` simde yok; gerçek keep-alive
  bekçisi (`lower/ui.rs:123-136` `keep_up_ops`, `std/ui.uw:123-127`)
  simde aynen koşulamaz. Deney bu yüzden korumasız diziyi sabitler.
  Bekçili senaryo istenirse önce bu op'un sim anlamı gerekir.
- **K3:** `start_background_presentation` (menüye özgü ayrı kanal,
  `header_operations.py:364`) bu deneyin konusu değildir; CHECKUP
  A6-10'daki arka-plan+ön-plan çifti ayrı sorudur, karıştırma.
- **K4:** Süreyle kapatma simde yuvayı temizlemez/geri getirmez
  (test 2). Oyunda B kapanınca A belirirse simde fallback temsili
  gerekir.
- **K5 (entegratör işi):** Bu dosya `docs/HARITA.md`'ye satır ister
  (`docs_map` testi `docs/bilgi/` altındaki her dosyayı haritada
  arar); satır + CHECKUP kartı birleştirmede eklenir. Bu şerit
  yalnız iki yeni dosya üretti, `docs/CHECKUP.md` ve `docs/HARITA.md`
  dokunulmadı.
