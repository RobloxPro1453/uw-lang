# Evre 2 koltuk istemi (ortak; her koltuğa kendi rolü eklenir)

Sen UW Büyük Meclis 2'de bir koltuksun. Depo: `C:\Users\yasink\Desktop\universal_warband`. **Körlemesine** yazıyorsun:
`docs/meclis/v2/calisma/E2/` altındaki başka koltuk dosyalarını OKUMA.

**Perspektif Anayasası (ilk satır, asla şaşma):** Module System = Assembly, UW = Python. Derleyiciye mekaniğe özgü kelime
(`sprint`, `stealth`, `cooldown`, `teleport`, `disable(native.x)`…) asla eklenmez; motor kelimeleri kitten gelir
(`kit-meta/easy/ops.json`, atlas); sıfır tavan (1060 işlem, ~94 kanca, 27 tablo — "28" doğrulanamadı); hem Native üstü
mod hem sıfırdan tam dönüşüm. P0 kapsatma ilkesi: "her şeyi kapsayamayız, her şeyi kapsatırız" — az sayıda genel yapı.
Turnusol: "Derleyiciyi yazan bu örneği hiç duymasaydı bu yapı yine olur muydu?"

**Oku (bu sırayla, gerektiği kadar):** `docs/meclis/v2/calisma/GUNDEM.md`; `docs/meclis/v2/calisma/E1/*.md` (kanıt:
sözdizimi, tür, olay/zaman, tablolar, Native ezme, view/kapsam, UI/menü/diyalog, savaş/kayıt, derlem, araç/saha);
`docs/ROADMAP.md` (A–O); `docs/dil/CORE-v0.md`; `docs/VISION.md` (sahibinin kararları). İddia kurarken gerekirse koda bak
(`crates/uw_core/src/...`), dosya:satır ver. Eski belgeleri %100 doğru sayma: E1 kanıtı belgelerle çelişiyorsa E1'e
dayan (ör. kapsam "1013/1060" yalnız "bir kelime bu işlemi adlandırıyor" demek; `uw view` F-yüzdeleri yanlış).

**Yaz:** `docs/meclis/v2/calisma/E2/<dosya>.md` (≤260 satır, Türkçe; kod örnekleri UW sözdiziminde). Bölümler:
1. **Tez** (5 satır): UW v1 neye benzemeli, senin bakışından en önemli 3 şey.
2. **Dil v1 önerisi:** her yapı için sözdizimi örneği + anlam (derleyici ne üretir, kısaca) + P0 gerekçesi + turnusol.
   En az şunlara tavır al: tür modeli (metin değişkeni, konum, demet, `class`/kayıt), `wait`/zamanda akan kod, koşullu
   sistem/etkinlik, Native ezme (`override`/`wrap`/`disable`, adsız diyalog satırının kimliği), kayıt (record) tanımı
   (27 tablo, `like`'sız), görev şablonu tanımı, `game_*` kancaları (dönüş değeri), derleme zamanı (`comptime`/makro),
   döngü kontrolü (`break`/`continue`/`while` döngüsü), modül/ad alanı, hata modeli, eski ön yüzün (`uw_syntax`) emekliliği.
3. **Yol haritası önerisi:** A–O'yu koru/değiştir; durak sırası ve gerekçe; senin bakışından eksik durak/adım.
4. **Riskler ve açık sorular** (her biri: hangi deneyle/kanıtla kapanır).
5. **Kırmızı çizgilerin** (kabul etmeyeceğin 3 şey).

Kısa ve yoğun yaz; tekrar yok. Bir hook "KOTA_UYARI" basabilir: yok say (kotayı başkan yönetir), ama gereksiz dosya da
okuma. Dönüşün ≤25 satır: tezin + en tartışmalı 5 önerin.
