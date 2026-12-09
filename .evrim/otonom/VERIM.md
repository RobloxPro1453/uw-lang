# Verim analizi (py/verim.py üretir; elle düzenleme, gerekçe KARARNAMELER/DERSLER'e)

Tarih: 2026-12-10 · kayıt: 14 tur · puan ağırlıkları: {'kapanan': 3.0, 'deney': 2.0, 'hata': 2.0, 'test': 0.1, 'belge': 0.02} (belge tavanı 3.0)

## Yöntem başına (bir tur birden çok yöntem taşıyabilir: etkiler karışık, eğilim olarak oku)

| Yöntem | Tur | Ort. verim (puan / 5s puanı) | Toplam kota5s | Toplam puan |
|---|---|---|---|---|
| buyuk-paket | 2 | 2.86 | 27 | 77.2 |
| tek-akis | 6 | 1.52 | 60 | 91.2 |
| probe-dongusu | 2 | 0.94 | 37 | 34.7 |
| kucuk-adim-coderabbit | 1 | 0.72 | 30 | 21.7 |
| sonnet-belge | 1 | 0.36 | 83 | 29.5 |
| paralel-worktree-4 | 1 | 0.36 | 83 | 29.5 |
| ana-yalniz-birlestir | 1 | 0.36 | 83 | 29.5 |
| alt-ajan-denetim | 1 | 0.27 | 11 | 3.0 |
| alt-ajan-serit | 4 | 0.25 | 135 | 33.7 |
| 3 alt ajan paralel envanter + ana ajan tasarim | 1 | 0.00 | 0 | 0.4 |

## Turlar

| Tur | Son | Yöntem | kota5s | Puan | Verim | Not |
|---|---|---|---|---|---|---|
| 1 | 2026-12-06T16:26 | tek-akis | 11.0 | 2.7 | 0.25 (tahmini) | on game.<hook> 55 kanca + when atlama hatası; hook_probe |
| 2 | 2026-12-06T16:26 | probe-dongusu | 7.0 | 13.0 | 1.86 (tahmini) | C kancası, ok atma, C engel, menü yolu yok, kendi ekran; A2.2 kapandı |
| 3 | 2026-12-06T16:26 | alt-ajan-serit, probe-dongusu, kucuk-adim-coderabbit | 30.0 | 21.7 | 0.72 (tahmini) | override + kanca cevabı, 25 okuyucu (şerit), native_lock (şerit), krallık araştırması; oyun 3 hata + CodeRabbit 2 |
| 4 | 2026-12-06T16:26 | alt-ajan-denetim | 11.0 | 3.0 | 0.27 (tahmini) | temizlik: 507→53 canlı belge, _yerel/, probes/, BILGI_DIZINI |
| 5 | 2026-12-06T16:28 | tek-akis | 7.0 | 7.2 | 1.03 | verim döngüsü kuruldu (py/verim.py, KARARNAME), README/ROADMAP ilerleme yenilendi (v1 13,4→16,7) |
| 6 | 2026-12-06T19:41 | paralel-worktree-4, sonnet-belge, ana-yalniz-birlestir | 83.0 | 29.5 | 0.36 | 2 dalga, 9 alt ajan; ana bağlam %23; CodeRabbit 1. dalga 2 major düzeldi |
| 7 | 2026-12-07T13:52 | buyuk-paket, tek-akis | 13.0 | 42.4 | 3.26 | buyuk birlestirme: wait f(), Gemini G1-G3, C3.2k, merchant; alt ajansiz; kota pencere yenilenmesini gecti, yaklasik |
| 8 | 2026-12-07T17:29 | buyuk-paket, tek-akis | 14.0 | 34.8 | 2.49 | kucuk kalanlar tek pakette; alt ajansiz; CodeRabbit 1 major 3 minor duzeldi |
| 9 | 2026-12-07T19:00 | tek-akis | 8.0 | 0.1 | 0.01 (tahmini) | README yeniden tasarim + surum 0.2.0 yayini; pencere yenilenmesini gecti, yaklasik |
| 8 | 2026-12-09T22:25 | tek-akis | 7.0 | 4.0 | 0.57 (tahmini) | txt decompile-recompile arastirmasi: tag56 decode probu + native export build probu (33/34 txt bayt-ayni) |
| 9 | 2026-12-09T22:58 | alt-ajan-serit | 30.0 | 6.0 | 0.20 (tahmini) | uw decompile X1-X4: 10 alt ajan paralel, Native+LND canli test; kit_identity onceden kirmizi |
| 10 | 2026-12-09T23:39 | alt-ajan-serit | 35.0 | 6.0 | 0.17 (tahmini) | UW Studio decompile browser: 10 alt ajan, LND screenshot+self-test dogrulandi; tek exe 8.6MB |
| 11 | 2026-12-10T00:18 | alt-ajan-serit | 40.0 | 0.0 | 0.00 (tahmini) | Tauri Studio gecisi: 8 arastirma + 5 kod ajani, exe ekran goruntusu dogrulandi; decompile X5 ajani ayrica suruyor |
| 12 | 2026-12-10T00:41 | 3 alt ajan paralel envanter + ana ajan tasarim | 0.0 | 0.4 | 0.00 (tahmini) | tum repo + Studio evi tasarimi; calisan koda dokunulmadi; docs_map kirmizi baska oturum dosyasi yuzunden |

## Sonuç ve sıradaki deneme

- En verimli: **buyuk-paket** (2.86). Varsayılan yöntem bu olsun; kanıt zayıfsa (<3 tur) bir tur daha dene.
- Hiç denenmeyen: `meclis` (council (cv council / Code Orange) before coding). Bir sonraki 4 turdan birinde **yalnız birini** dene ve etiketle.
- Ağırlıkları değiştirdiysen ya da yeni yöntem bulduysan gerekçesini tek satır DERSLER'e (`cv lesson`) yaz.
