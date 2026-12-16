# SAL-D18 — J7 terrain karar hazırlığı (2026-12-10, taban `6db0324`)

## Hüküm: `[-]` — J-D2 olumlu kanıtı yok, kapı kapalı

`uw terrain png2code` aracı **yazılmadı** ve araç speki de çıkarılmadı: J7'nin
kapısı olan J-D2 deneyi için repoda olumlu oyun kanıtı bulunamadı. Bu hüküm
"olumsuz deney yapıldı" demek değildir; **kanıtlanmadı** demektir. Kabul
edilen yedek yol geçerlidir: harita editörle üretilir, UW dosyayı yerleştirir
(kopyalama katmanı, araç üretimi değil).

Kapı kuralı: `docs/ROADMAP.md:929` — "J7 Yükseklik haritası → arazi kodu
(**yalnız J-D2 olumluysa**): `uw terrain png2code` küçük araç; olumsuzsa `[-]`
ve 'harita editörle, dosya yerleşir'"; aynı koşul `docs/ROADMAP.md:908`'de
(J-K3) ve saldırı planında `docs/bilgi/v1-yuzde50-saldiri-plani.md:153`
(SAL-D18 satırı) tekrarlanır.

## Kanıt incelemesi (bu şeritte arandı)

| Kaynak | Bulgu | Etiket |
|---|---|---|
| `docs/KNOWLEDGE.md` — `map.txt\|terrain\|arazi\|J-D2\|png2code` araması | **0 eşleşme.** Üretilmiş bir `map.txt`'nin oyunda açıldığına dair `[DENEY]` kaydı yok. | yokluk |
| `docs/CHECKUP.md` — aynı arama (+ `yükseklik`) | **0 eşleşme.** J-D2/J7 için sahibine oyun denemesi maddesi de yok (koşulmamış deney kuyruğu bile yok). | yokluk |
| `docs/bilgi/harita.md:4` | Native `map.txt` **okunmuş**: köşe sayısı + `x y z`, yüz sayısı + 6 sayı (`arazi_türü ? 3 k1 k2 k3`). İkinci alanın anlamı bilinmiyor, Native'de hep 0, doğrulanmadı. | [DENEY (okuma), 2026-11-15] |
| `docs/bilgi/harita.md:5` | "yükseklik haritası + arazi boyama → `map.txt` dönüştürücü **yapılabilir görünüyor**"; su seviyesi, kıyı, nehir/köprü, yol bulma ve performans sınırları **deneyle doğrulanmalı** diye açık bırakılmış (tasarım sonucu, oyun kanıtı değil). | [TASARIM] |
| `docs/bilgi/harita.md:3`, `docs/bilgi/anlam/bolgeler-ve-dogma.md:95-102` | Arazi türü kodları kitten: `rt_water 0 … rt_desert_forest 13` (`header_terrain_types.py:1-13`); `party_get_current_terrain` var ama "noktanın arazi türü" işlemi yok (Native geçici parti doğurur). | [KİT] |
| `docs/bilgi/motor-siniri-yollari.md:26` | `map.txt` arazisi MS dışı **sınır değil, araç işi**: "Harita düzenleyiciyle üretilip modla dağıtılır." (STRES_LND 7.1 karşılığı.) | [KİT/karar] |
| `docs/meclis/v2/STRES_LND.md:24,211` | 7.1 özel kampanya haritası **kısmen**: "`map.txt` arazi örgüsü MS dışı harita dosyası; parti yerleşimi/ikon/slot tam." | kısmen |

Yani var olanlar: dosya biçiminin okunması + arazi kodu listesi + tasarım
olasılığı. Eksik olan (kapının isteği): **üretilmiş haritanın oyunda
açılması, üzerinde yürünmesi, arazi türünün doğru okunması** — hiçbiri
kaydedilmemiş.

## Adlandırma tuzağı (araç yazılmadan önce netleşmeli)

Üç ayrı "terrain" var; J7 yalnızca birincisiyle ilgili:

1. **Kampanya haritası yüz arazi türü** (`rt_*`, `map.txt` yüz satırının 1.
   alanı) → J7'nin hedefi bu olmalıydı.
2. **Sahne `terrain_code`** (`kit-meta/records/scenes.toml:49-51`, `raw`):
   jeneratörden kopyalanan opak blob (`module_scenes.py:16`); ROADMAP J-K3(a)
   bunu kopya yolu olarak ayırır (`docs/ROADMAP.md:906`). Buna PNG'den kod
   üretmek J7 değildir.
3. **`.sco` sahne dosyası kopyası / J-3 sınavı** (`docs/ROADMAP.md:935`):
   "dosya klasöre konur, menüden girilir" — üretim değil yerleştirme; SAL-D05
   alanıdır, J-D2 kanıtı sayılmaz.

## Açık maddeler (K)

- **K1 — J-D2 deneyi tanımsız:** ROADMAP'te J-D1 adımı tanımlı
  (`docs/ROADMAP.md:914-915`) ama J-D2'nin protokolü ve başarı ölçüsü hiçbir
  yerde yazmıyor; yalnızca J7 koşulunda adı geçiyor. Deney tanımlanmadan
  "olumlu" kararı verilemez.
- **K2 — Yüz satırının 2. alanı:** anlamı bilinmiyor (Native'de hep 0).
  Üretici ilk sürümde 0 kopyalamak zorunda; farklı değerin motor etkisi
  denenmedi.
- **K3 — Su/kıyı/nehir/köprü ve yol bulma:** su seviyesi kuralı, `rt_bridge`
  (7) / `rt_river` (8) geçişi ve parti hızı/geçişi `harita.md:5`'te açıkça
  doğrulanmamış sayılıyor.
- **K4 — Boyut/performans sınırı:** köşe/yüz sayısı üst sınırı ve açılış
  maliyeti denenmedi.
- **K5 — Yön/ölçek kararları:** PNG ızgarası → `x y z` eşlemesi (eksen yönü,
  yükseklik ölçeği, üçgenleme köşegeni) hiçbiri seçilmedi; seçim, deney
  protokolünün parçası olmalı, bu şeritte yapılmadı.
- **K6 — Yedek yol kayıtlı:** J-D2 kapanana dek harita, düzenleyiciyle
  üretilip `assets/` üzerinden yerleştirilir (J5/J6 kopyalama katmanı);
  `png2code` komut adı depoda **yok** (kodda da belgede de yalnız ROADMAP
  koşul satırında geçiyor) — uydurulmuş bir araç varmış gibi davranılmadı.
- **K7 — Entegratör işi:** bu hükmün ROADMAP J7 satırına `[-]` olarak
  işlenmesi ve bu dosyanın `docs/HARITA.md` satırı (aşağıda eklendi;
  `docs_map` kapısı için şart).

## Yeniden açma koşulu (J-D2 olumlu sayılması için en az)

Küçük, kendi üretilmiş (PNG ya da elle yazılmış) bir `map.txt` mod klasörüne
konup oyunda: yeni oyun açılır, harita görünür, parti en az iki farklı arazi
türünde (örn. ova + su/dağ) doğru davranır/raporlanır, kaydet-yükle sonrası
aynı. Sonuç `docs/KNOWLEDGE.md`'ye `[DENEY]` ve CHECKUP'a Sonuç satırıyla
yazılmadan J7 aracına başlanmaz. Bu protokol bir **deney isteğidir**, araç
speki değildir; spek ancak olumlu deneyden sonra yazılır.
