# SAL-A14 — Görevde başlayan sayma görevden çıkınca ne oluyor + haritada gün bekleme (oyunda henüz denenmedi)

**Bu kart, CHECKUP'a entegratör tarafından taşınmak üzere hazırlanmış taslaktır; sahibi doğrudan buradan da oynayabilir.**
Simülatörde (`crates/uw_sim/tests/flow_run.rs`, 7 senaryo) hazırlığı yapıldı: görev saatiyle bekleyen akış görev içinde vadesinde sürüyor, görev bitince ilk harita turunda iptal oluyor, günle bekleyen akış haritada sürüyor. Aşağıdakiler oyunda gerçekten öyle mi, onu gösteriyor.

## K1 — Görev sayması görevden çıkınca yarım kalmalı (2 dk)

**Ne değişti:** Görev saatine (saniye) bağlı akışlar artık görev-bağımlı: görev bitince haritadaki ilk turda iptal ediliyorlar, yani yarım kalan sayma haritada kaldığı yerden sürmüyor — bir daha girilirse baştan başlar.

Kurmak için bir kez şunu çalıştır: `cargo run -q -p uw_cli --bin uw -- build examples/probes/wait_probe`, sonra launcher'da **wait_probe** modunu seçip **yeni oyun** aç. Bir sahneye (köy/sokak) gir, **K** tuşuna bas: "UW wait: 1 of 3" çıkmalı.

1. İlk satır çıkar çıkmaz **Tab** ile sahneden çık. Haritada bir süre bekle (10 sn kadar).
2. **Beklenen:** "2 of 3" / "3 of 3" satırları haritada **çıkmamalı** (sayma iptal oldu). Sahneye geri girip tekrar **K** basarsan sayma **1'den baştan** başlamalı.
3. Çıkarsa (satırlar haritada gelirse ya da hata çıkarsa) olduğu gibi yaz.

- **Sonuç:**

## K2 — Görev içindeyken sayma vadesinde bitmeli (2 dk)

**Ne değişti:** Aynı sayma görev içindeyken oyun saatiyle değil görev saatiyle ilerliyor; simülatörde 5 saniyelik beklemenin tam vadesinde sürdüğü kilitlendi, oyunda da öyle mi bakacağız.

1. Sahnede **K** tuşuna bas ve hiçbir şeye basmadan bekle.
2. **Beklenen:** "1 of 3", "2 of 3", "3 of 3" satırları yaklaşık **2 saniye arayla** gelmeli, sonra "one day starts at hour …" satırı çıkmalı.
3. Satırlar hiç gelmezse ya da hepsi birden gelirse yaz.

- **Sonuç:**

## K3 — Haritada bir gün bekleme (2 dk + bekleme)

**Ne değişti:** Haritadaki akışlar, aralık-0 basit tetikle her harita turunda adımlanıyor. Gün beklemesinin vadesi artık "sayaç ile günün saatinin büyüğü" alınıyor (eski 6 saat erken bitme düzeltmesi); simülatörde yeni oyunda vadenin saat 30'a kurulduğu doğrulandı.

1. K2'deki "one day starts at hour …" satırını gördükten sonra kampta bekleyerek (ya da haritada zaman geçirerek) bir gün ilerle.
2. **Beklenen:** "24 hours passed, time of day 6" satırı çıkmalı — ne 18/30 gibi erken/geç bir sayı, ne de hiç çıkmaması. (CHECKUP'taki D maddesiyle aynı deney; burada sonucu tekrar yazman yeterli.)

- **Sonuç:**

## K maddeleri (bu kartın kapsamı dışında, açık kalanlar)

- **K-A — Aralık-0 tetik duraklamada/menüde sayıyor mu?** Simülatör yalnız tetik gövdesini doğruladı (koşulsuz sayaç, her çağrıda bir artıyor). Motorun tetiği duraklamada ve menüde kaç kez ateşlediği simülatörde modellenemez; ayrı küçük sayaç probu gerekir. CHECKUP A6 maddeleri 6 ve 8 ile aynı soru — prob yazılınca buraya taşınacak.
- **K-B — Görev ortasında kaydet/yükle.** Görev-bağımlı akış beklerken kaydedip yüklemek simülatörde yok (kayıt dosyası kavramı simde modellenmiyor); yalnız oyunda denenebilir. Plan §9'daki "D3k-c görev ortası kaydet/yükle" maddesi olarak açık kalıyor.
- **K-C — Kare maliyeti (W3).** Aralık-0 adımlamanın FPS etkisi yalnız oyunda ölçülür; simülatörde adım sayısı sayılabilir ama kare süresi ölçülemez.
