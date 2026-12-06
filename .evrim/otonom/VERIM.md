# Verim analizi (py/verim.py üretir; elle düzenleme, gerekçe KARARNAMELER/DERSLER'e)

Tarih: 2026-12-06 · kayıt: 4 tur · puan ağırlıkları: {'kapanan': 3.0, 'deney': 2.0, 'hata': 2.0, 'test': 0.1, 'belge': 0.02} (belge tavanı 3.0)

## Yöntem başına (bir tur birden çok yöntem taşıyabilir: etkiler karışık, eğilim olarak oku)

| Yöntem | Tur | Ort. verim (puan / 5s puanı) | Toplam kota5s | Toplam puan |
|---|---|---|---|---|
| probe-dongusu | 2 | 0.94 | 37 | 34.7 |
| kucuk-adim-coderabbit | 1 | 0.72 | 30 | 21.7 |
| alt-ajan-serit | 1 | 0.72 | 30 | 21.7 |
| alt-ajan-denetim | 1 | 0.27 | 11 | 3.0 |
| tek-akis | 1 | 0.25 | 11 | 2.7 |

## Turlar

| Tur | Son | Yöntem | kota5s | Puan | Verim | Not |
|---|---|---|---|---|---|---|
| 1 | 2026-12-06T16:26 | tek-akis | 11.0 | 2.7 | 0.25 (tahmini) | on game.<hook> 55 kanca + when atlama hatası; hook_probe |
| 2 | 2026-12-06T16:26 | probe-dongusu | 7.0 | 13.0 | 1.86 (tahmini) | C kancası, ok atma, C engel, menü yolu yok, kendi ekran; A2.2 kapandı |
| 3 | 2026-12-06T16:26 | alt-ajan-serit, probe-dongusu, kucuk-adim-coderabbit | 30.0 | 21.7 | 0.72 (tahmini) | override + kanca cevabı, 25 okuyucu (şerit), native_lock (şerit), krallık araştırması; oyun 3 hata + CodeRabbit 2 |
| 4 | 2026-12-06T16:26 | alt-ajan-denetim | 11.0 | 3.0 | 0.27 (tahmini) | temizlik: 507→53 canlı belge, _yerel/, probes/, BILGI_DIZINI |

## Sonuç ve sıradaki deneme

- En verimli: **probe-dongusu** (0.94). Varsayılan yöntem bu olsun; kanıt zayıfsa (<3 tur) bir tur daha dene.
- Hiç denenmeyen: `buyuk-paket` (many roadmap items in one round before any game test), `meclis` (council (cv council / Code Orange) before coding). Bir sonraki 4 turdan birinde **yalnız birini** dene ve etiketle.
- Ağırlıkları değiştirdiysen ya da yeni yöntem bulduysan gerekçesini tek satır DERSLER'e (`cv lesson`) yaz.
