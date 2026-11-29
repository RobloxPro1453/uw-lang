# Özet (sahibi için, sade)

## Şu an
**Taze başlangıca hazır.** Büyük Meclis 2 bitti: dil tasarımı donmuş (`docs/meclis/v2/DIL_V1.md`), yol haritası yapım
kitabı (`docs/ROADMAP.md`, duraklar S → A0 → … → O). Eski kararlar ve planlar `docs/arsiv/`'e kaldırıldı; geçerli belgeler
`docs/HARITA.md`'de. Kod değişmedi; testler en son 646 geçti. Devam için kota yenilenince **yeni oturum** ("merhaba",
sonra `/loop başla`); ilk iş **S** (stres sınavı + kolaylık turu), sonra **A0** (kayıt bozan üç hata).
**Ölçüler (2026-11-29, komuttan):** kapsam dört rakam 1013 adlandırılan / 663 indirilen / 7 testle kanıtlı / 0 oyunda
(1060 işlemden); `uw view` %10,6; sınav 1/11 oyunda.

## Bitenler (2026-11-29)
- **Büyük Meclis 2** (iki kota penceresi, gözetimsiz): 8 koltuk, çapraz sorgu, 3 masa (`wait`, Native ezme, türler),
  5 durak grubu, 6 sınav programı v1 ile yazıldı, denetim, oy. Ürünler `docs/meclis/v2/`.
- **Bulunan ciddi hata:** bugünkü derleyici kayıt dosyasını üç yerden bozabiliyor (`ESKI_DENETIM.md` K1–K3); A0 düzeltir.
- **Sabah denetimi:** DIL_V1'de örnek tutarsızlıkları ve gramer uçları kapandı (§22 G1–G3).
- **Belge temizliği:** eski meclisler, teftiş planı ve öneri havuzu arşive; PROGRESS son 10 kayda indi; README yeni yol
  haritasıyla yeniden yazıldı.

## Senin vereceğin tek dil kararı (acele yok)
Kısa yazımlar (`menu camp { … }`, `talk …`) kalksın mı, yerine tek tip `new menu.camp { … }` mı? Meclisin önerisi:
önce 3 sınavı yeni yazımla dene, sonra karar ver.

## Harcama
- Haftalık kota %69 (gerçek ölçüm; kanca fazla gösteriyor), 5 Aralık'ta yenilenir.

## Sıradaki öncelikler (`docs/ROADMAP.md`)
1. **S** Stres sınavı ve kolaylık turu (Light & Darkness envanteri, yazım sadeleştirme; kod yok).
2. **A0** Native belleği ve Anayasa temizliği (kayıt bozan üç hata, kapalı kelime testi).
3. **A** Saha gerçeği: önce araç (`uw build --debug`, `uw log`), sonra tek deney turu sayfası.
4. **B0 → B** Derleyici iskeleti, sonra değer modeli.
