SÜRÜYOR — 1. pencere bitti (2026-11-29 ~05:15, E2 koltuk 1-7 tamam); 2. pencere (09:25 devam görevi) buradan devam eder.

# Büyük Meclis 2 — durum ve sıradaki adım

## Biten
- Evre 0: `GUNDEM.md`.
- Evre 1 (kanıt): `E1/` 10 dosya (14 tema 9 Sonnet ajanda birleşti; ajan başına ~%3,5 pencere).
- Evre 2 (koltuklar, kör, Opus; koltuk başına ~%6-7): `E2/1-dil-mimari.md`, `2-derleyici.md`, `3-motor.md`,
  `4-sifirdan.md`, `5-sahibi.md`, `6-risk.md`, `7-kirmizi.md` (yedisi de bitti).
  Ortak istem `E2/KOLTUK_ISTEMI.md`.

## Sıradaki (2. pencere, sırayla)
1. `E2/6-risk.md` ve `E2/7-kirmizi.md` var mı bak; yoksa o koltuğu `KOLTUK_ISTEMI.md` ile yeniden aç.
2. **Koltuk 8 — Sınav tasarımcısı** (Opus): her durağa gerçek UW programı; `SINAVLAR.md`'nin 6 programının (Alex başlangıcı,
   at yarışı, değirmen, gizlilik kütüphanesi, sinematik/VN `wait` ile, sıfırdan küçük tam dönüşüm) ilk taslağı. Çıktı `E2/8-sinav.md`.
3. **Evre 3 (çapraz sorgu), küçültülmüş:** 4 Opus ajan, her biri iki koltuğu sorgular (istem `E3/SORGU_ISTEMI.md`):
   ajan 1 (koltuk 1 adına) → 2,3 · ajan 2 (koltuk 4 adına) → 5,1 · ajan 3 (koltuk 6 adına) → 7,8 · ajan 4 (koltuk 3 adına) → 4,6.
   Sonra başkan `CATISMA.md` yazar (çatışma, iki taraf, kanıt, açık soru).
4. **Evre 4:** 3-4 masa (Opus/Sonnet karışık): M1 `wait`/task, M2 koşullu sistem + import etkinliği, M3 Native ezme tek fiil mi
   (`override` + `native()`) yoksa üç fiil mi, M4 tür modeli (`int`/`number`, metin depoları, kayıt değeri, `class`),
   M5 durak sırası (E önce mi D önce mi; B0; kayıt uyumu M1'in öne alınması). Başkan `DIL_V1.md` taslağı.
5. **Evre 5:** 5 Sonnet grup ajanı, durak grupları (A+B0+B · C+D · E+F+G · H+I+J · K+L+M+N+O) → başkan yeni `docs/ROADMAP.md`.
6. **Evre 6:** 2 Opus sınav yazarı (SINAVLAR 6 program), 1 Opus uygulanabilirlik + kanıt denetçisi (birleşik), 1 Haiku biçim.
7. **Evre 7:** 8 koltuktan kısa oy (tek Sonnet ajan 8 sesi yazabilir, kota darsa), KARAR.md, ESKI_DENETIM.md, SABAH.md,
   kararnameler, DEVIR, PROGRESS, HARITA, docs_map, commit, push. Devam görevi her durumda en son bilgisayarı kapatır.

## Başkanın doğruladığı bulgular (ESKI_DENETIM'e gidecek)
- Native `s60-67`'yi 182 satırda, `pos60-63`'ü 33 satırda kullanıyor (kit grep; dialogs 95, strings 44, scripts 43; s64-67
  hitap metni `module_dialogs.py:152-162`); CORE-v0 "compiler's own registers" yanlış. Yalnız `reg52-59` boş.
- Değirmen: Alex 400 altınla başlıyor (`examples/alex/main.uw:20`), seçenek `player.gold >= 500` istiyor (`features/mill.uw:19`);
  ROADMAP A3.1 "ilk şüpheli derleyici" büyük olasılıkla yanlış (Warband koşulu tutmayan seçeneği gizler).
- Tablo sayısı 27 (`kit-meta/records/*.toml`, atlas); "28" hiçbir yerde doğrulanmadı.
- `uw coverage` 1013/1060 = "bir kelime işlemi adlandırıyor"; derlenerek kanıtlanan 663, oyunda 0; başlık satırları 7/1060.
- `uw view` F-adımı yüzdeleri yanlış (atama ~%21, döngü %1,8, call_script %4,3, slot %7,6; asıl kalan: koşul/akış %35,6).
- `player.agent.speed` bir konum yazmacını sayı gibi kopyalıyor (`E1/06`).
- `uw build --debug` core projede sessizce yok sayılıyor (`E1/12`). Testler: 646 geçti, 0 düştü, 1 yok sayıldı (PROGRESS 578 eski).
- TEFTİŞ (`docs/dil/DIL_TAMAMLAMA_TEFTISI.md`) metin içi ifade ve `for` koleksiyonu için eskimiş; `uw_syntax` emekli olamaz
  (`new … like` ona dayanıyor, `core_build.rs:282-295`).

## Kota kaydı
- 1. pencere: %2 → ~%80 (E0-E2'nin 7 koltuğu). Haftalık %42 → ~%51.
- **ACİL (başkan doğruladı, 05:10):** K1 — UW listeleri `trp_player`'ın 173-253 slotlarında (`examples/alex/slots.lock`, `list_holder`
  `lower/mod.rs:814-824`); Native `slot_troop_relations_begin = 0` (`module_constants.py:953`) ile oyuncunun askerle ilişkisini slot =
  asker id'sine yazıyor (`module_scripts.py:40388-40389`); yoldaşlar 194+, lordlar 216+. Liste ↔ ilişki karşılıklı ezilir, kayda gider.
  `var troop.x` alanları da lord/yoldaş id aralığıyla çakışabilir. Yol haritasında A0 en üst; SABAH.md'de sahibine açıkça.
