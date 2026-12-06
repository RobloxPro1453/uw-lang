# Tur ölçümleri

Bu dosya `cv round` tarafından üretilir, elle düzenlenmez. Ham veri: `.evrim/metrics.jsonl`. Alanlar: paketteki `core/metrics/README.md`.

- **Claude yükü:** (çıktı × 20 + önbellekten okuma × 0.2 + önbelleğe yazma × 8 + girdi × 4) / 1 M, model katsayısıyla. Kota tüketimiyle orantılı kabul edilir.
- **Kod satırı:** turun başı ile sonu arasında `crates/`, `examples/`, `tests/` altına eklenen satırlar.
- **Tarif / kod:** ucuz modele yazılan tarif satırı / kod satırı. 0,5 üstü: iş Claude'da kalmalıydı.
- **Adım (boşa):** "blocked" biten çalıştırmaların adımları boşa sayılır.

| Tur | Tarih | Tür | Mod | Çağrı | Claude yükü | Bağlam ort / son | Kod satırı | Yük / 100 satır | Ucuz iş / çalıştırma | İlk denemede | Adım (boşa) | Ucuz $ | Tarif / kod | Süre dk | Kota % | Not |
|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 1 | 2026-11-15 | paket | hybrid | 52 | 3,88 | 161k / 218k | 2380 | 0,163 | 3 / 3 | 2/3 | 63 (43%) | 0,042 | 0,06 | 16 | 44 → 45 | israf: T-002 DeepSeek blocked, Claude rewrote |
| 2 | 2026-11-15 | paket | hybrid | 58 | 4,07 | 156k / 215k | 668 | 0,61 | 0 / 0 | - | 0 (-) | 0 | 0 | 17 | 46 → - |  |
| 3 | 2026-11-15 | paket | hybrid | 32 (2 yan) | 4,52 | 382k / 417k | 1826 | 0,248 | 0 / 0 | - | 0 (-) | 0 | 0 | 11 | 49 → - |  |
| 4 | 2026-11-15 | paket | hybrid | 24 | 3,4 | 498k / 514k | 1098 | 0,309 | 7 / 8 | 6/7 | 152 (10%) | 0,096 | 0,29 | 10 | 51 → 53 |  |
| 5 | 2026-11-15 | paket | hybrid | 70 | 4,43 | 168k / 222k | 2789 | 0,159 | 10 / 10 | 10/10 | 316 (0%) | 0,189 | 0,18 | 25 | 66 → 67 | hata: 3 gerçek atlas testi şeritte atlandı, birleşince kırıldı (düzeltildi) |
| 6 | 2026-11-15 | paket | hybrid | 42 | 2,36 | 142k / 170k | 262 | 0,9 | 0 / 0 | - | 0 (-) | 0 | 0 | 7 | 68 → 68 |  |
| 7 | 2026-11-16 | paket | hybrid | 39 | 2,61 | 213k / 237k | 909 | 0,287 | 4 / 4 | 4/4 | 230 (0%) | 0,121 | 0,27 | 51 | 76 → 78 |  |
| 8 | 2026-11-21 | paket | hybrid | 146 (30 yan) | 16,24 | 314k / 414k | 3318 | 0,49 | 13 / 18 | 9/13 | 1384 (15%) | 1,022 | 0,27 | 128 | 29 → 36 |  |
| 9 | 2026-11-21 | paket | hybrid | 154 (14 yan) | 9,54 | 192k / 302k | 5715 | 0,167 | 29 / 36 | 24/29 | 2047 (6%) | 1,63 | 0,28 | 116 | 38 → 41 | hata: T-130/T-131 aynı crate'i ayrı yazdı (elle birleştirildi); şerit ajanı target/ altını göremedi (junction ile çözüldü); israf: ilk 14 tarama eski yol tarifiyle başladı; 2 iş yeniden koşuldu |
| 10 | 2026-11-21 | paket | hybrid | 58 | 5,67 | 354k / 393k | 688 | 0,825 | 4 / 8 | 0/4 | 250 (68%) | 0,161 | 0,28 | 19 | 41 → 42 | hata: manual.toml okuyucusu adı önceki işleme bağlıyordu (düzeltildi); T-168 iki deneme dosyası bıraktı |
| 11 | 2026-11-21 | paket | hybrid | 40 | 3,97 | 184k / 239k | 1192 | 0,333 | 0 / 0 | - | 0 (-) | 0 | 0 | 21 | 44 → 45 |  |
| 12 | 2026-11-21 | paket | hybrid | 21 | 2,21 | 274k / 294k | 719 | 0,307 | 0 / 0 | - | 0 (-) | 0 | 0 | 16 | 45 → 46 |  |
| 13 | 2026-11-21 | paket | hybrid | 42 | 4,34 | 348k / 382k | 548 | 0,792 | 0 / 0 | - | 0 (-) | 0 | 0 | 22 | 46 → 47 | hata: neq/lt/le takma adı; ajan alanı başlangıç değeri eksikti |
| 14 | 2026-11-22 | paket | hybrid | 61 | 4,41 | 182k / 246k | 367 | 1,2 | 1 / 1 | 0/1 | 29 (0%) | 0,016 | 0 | 18 | 53 → 55 |  |
| 15 | 2026-11-28 | paket | hybrid | 58 | 3,77 | 176k / 217k | 329 | 1,146 | 0 / 0 | - | 0 (-) | 0 | 0 | 14 | 18 → - |  |
| 16 | 2026-12-05 | paket | hybrid | 93 | 6,14 | 198k / 265k | 675 | 0,909 | 0 / 0 | - | 0 (-) | 0 | 0 | 38 | 0 → - |  |
| 17 | 2026-12-05 | paket | hybrid | 5 | 0,21 | 121k / 123k | 907 | 0,023 | 0 / 0 | - | 0 (-) | 0 | 0 | 3 | 8 → 8 | israf: kota freni: 2 dal birlesmeden kaldi |
| 18 | 2026-12-05 | paket | hybrid | 62 | 3,19 | 167k / 203k | 1653 | 0,193 | 0 / 0 | - | 0 (-) | 0 | 0 | 26 | 8 → 10 | hata: birlestirme 2 anlam hatasi (for_head imzasi, while icinde demet donusu); CodeRabbit 2 gercek major |
| 19 | 2026-12-05 | paket | hybrid | 1591 (965 yan) | 126,97 | 286k / 458k | 21540 | 0,589 | 0 / 0 | - | 0 (-) | 0 | 0 | 1318 | 20 → - |  |

## Son 5 turun ortalaması

| Claude yükü | Çağrı | Yük / 100 satır | Tarif / kod | Ucuz $ | Süre dk |
|---|---|---|---|---|---|
| 28,05 | 361,8 | 0,57 | 0 | 0 | 279,68 |
