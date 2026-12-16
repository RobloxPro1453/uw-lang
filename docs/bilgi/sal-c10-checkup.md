# SAL-C10 oyun kartı (CHECKUP'a integrator birleştirecek)

Aşağıdaki blok `docs/CHECKUP.md`'ye olduğu gibi eklenmek içindir. **Önemli önkoşul:**
bu deney bugün `uw build` ile kurulamaz — `base: empty` derleme yolu henüz yok
(kanıt: `docs/bilgi/sal-c10-empty-base.md`). Kart, elle kırpılmış deney modülü
(ajan hazırlığı, K5) hazır olunca anlamlıdır; integrator modül hazır olmadan
bu kartı CHECKUP'a almasın.

---

## Boş taban deneyi — oyun hiç Native'siz açılır mı? (SAL-C10 / I1, henüz kurulmadı)

Deney modülü hazır olduğunda: Warband launcher'ında deney modunu seç, **yeni oyun** aç.
Eski kayıt kullanma. Her maddeye tek satır "Sonuç:" yaz; çökerse tam olarak nerede
çöktüğünü (yükleme ekranı / karakter yaratma / harita) yaz, yeter.

1. **Oyun açılıyor mu (R3 — haritasız/hafif harita):**
   (a) Oyun yüklenip ilk ekran geliyor mu, yoksa çöküyor mu?
   (b) Karakter yaratma geçilip haritaya çıkılıyor mu? Harita boş/gri ise öyle yaz.

- **Sonuç (a):**
- **Sonuç (b):**

2. **Menü sırası (I1-b — ilk iki menü):**
   (a) Açılışta karakter yaratma menüsü mü geliyor?
   (b) Yaratmadan sonra oyun kendi kendine `start_phase_2` menüsüne düşüyor mu, donuyor mu?

- **Sonuç (a):**
- **Sonuç (b):**

3. **Boş `game_*` betikleri çökertiyor mu (R1):**
   Oyuna girdikten sonra 1–2 dakika haritada dolaş, kamp menüsünü aç, kaydet ve yeniden yükle.
   (a) Herhangi bir yerde çökme/donma oldu mu?
   (b) Save ekranında hata yazısı çıktı mı?

- **Sonuç (a):**
- **Sonuç (b):**

4. **Diyalog açılışı (R4 — `start` durumu):**
   Bir NPC/partiyle konuşma başlatılabiliyorsa dene.
   (a) Diyalog açılıyor mu?
   (b) Açılıyorsa ilk satır görünüyor mu, yoksa boş ekran mı?

- **Sonuç (a):**
- **Sonuç (b):**

5. **Eşya tablosu sınırı (R2 — yalnız deney modülünün 125'lik varyantı kurulduysa):**
   Oyunda envantere bak.
   (a) Envanter açılıyor mu?
   (b) Görünürde bozuk/yerinden oynmuş eşya simgesi var mı?

- **Sonuç (a):**
- **Sonuç (b):**

Deneyden sonra `rgl_log.txt`'ye bakılacak satırlar (ajan işi, sahibi bakmaz):
`UNABLE TO MAP GAME SCRIPT CODE` (eksik betik), ilk `SCRIPT ERROR`, WARNING'lerin ilki.
