# ARŞİV — eski ucuz model dalları (`cv/T-*`, 2026-11-14 … 2026-11-28)

> **Durum:** arşiv kaydı. Dallar **silinmedi**, git'te duruyor (sahibi 2026-11-29: "kalsın ama belli et").
> **Neden duruyorlar:** claudevolution'ın eski ucuz model (DeepSeek) düzeninde her tarif (`docs/tasks/T-NNN.md`) kendi
> dalında yazıldı; gözden geçirilen iş `master`'a ayrı commit olarak aktarıldı (dalın kendisi birleştirilmedi). Bu yüzden git bu dalları
> "birleştirilmiş" göstermez (`git branch --merged master` = 0). Örnek: T-120'nin `crates/uw_cli/src/coverage.rs`, T-132'nin `crates/uw_core/src/parse.rs` dosyası master'da; 137 dalın hepsi tek tek doğrulanmadı.
> **Neden silinmedi:** silmek geri alınamaz; bir hatanın kökü araştırılırken ucuz modelin ilk yazdığı hâli görmek
> gerekebilir. **Ne zaman kullanılır:** bir dosyanın eski hâlinin kaynağı aranırken (`git log cv/T-NNN`, `git diff master...cv/T-NNN`).
> **Yerini alan:** 2026-11-28'den beri ucuz model yok; kodu Claude doğrudan `master`'da yazar. Tarif ve raporlar: `docs/tasks/`.
> **Durum sütunu** `cv status` çıktısından (2026-11-29): done = rapor başarılı; blocked = ucuz model bitiremedi, iş Claude'a geçti.

| Dal | Son commit tarihi | Son commit | Görev durumu |
|---|---|---|---|
| `cv/T-004` | 2026-11-15 | T-004: done (first pass) | done |
| `cv/T-005` | 2026-11-15 | T-005: done (first pass) | done |
| `cv/T-006` | 2026-11-15 | T-006: done (first pass) | done |
| `cv/T-007` | 2026-11-15 | T-007: done (first pass) | done |
| `cv/T-008` | 2026-11-15 | T-008: done (first pass) | done |
| `cv/T-009` | 2026-11-15 | T-009: done (first pass) | done |
| `cv/T-010` | 2026-11-15 | T-010: done (fix) | done |
| `cv/T-011` | 2026-11-15 | T-011: done (first pass) | done |
| `cv/T-012` | 2026-11-15 | T-012: done (first pass) | done |
| `cv/T-013` | 2026-11-15 | T-013: done (first pass) | done |
| `cv/T-014` | 2026-11-15 | T-014: done (first pass) | done |
| `cv/T-015` | 2026-11-15 | T-015: done (first pass) | done |
| `cv/T-016` | 2026-11-15 | T-016: done (first pass) | done |
| `cv/T-017` | 2026-11-15 | T-017: done (first pass) | done |
| `cv/T-018` | 2026-11-15 | T-018: done (first pass) | done |
| `cv/T-019` | 2026-11-15 | T-019: done (first pass) | done |
| `cv/T-020` | 2026-11-15 | T-020: done (first pass) | done |
| `cv/T-021` | 2026-11-15 | T-021: done (first pass) | done |
| `cv/T-022` | 2026-11-15 | T-022: done (first pass) | done |
| `cv/T-023` | 2026-11-15 | T-023: done (first pass) | done |
| `cv/T-024` | 2026-11-15 | T-024: done (first pass) | done |
| `cv/T-025` | 2026-11-15 | T-025: done (first pass) | done |
| `cv/T-026` | 2026-11-15 | T-026: done (first pass) | done |
| `cv/T-027` | 2026-11-15 | T-027: done (first pass) | done |
| `cv/T-028` | 2026-11-15 | T-028: done (first pass) | done |
| `cv/T-029` | 2026-11-15 | T-029: done (first pass) | done |
| `cv/T-030` | 2026-11-15 | T-030: blocked (first pass) | blocked |
| `cv/T-031` | 2026-11-15 | T-031: blocked (fix) | blocked |
| `cv/T-032` | 2026-11-15 | T-032: blocked (fix) | blocked |
| `cv/T-033` | 2026-11-15 | T-033: done (first pass) | done |
| `cv/T-034` | 2026-11-15 | T-034: done (first pass) | done |
| `cv/T-035` | 2026-11-15 | T-035: done (first pass) | done |
| `cv/T-036` | 2026-11-15 | T-036: blocked (fix) | blocked |
| `cv/T-037` | 2026-11-15 | T-037: done (first pass) | done |
| `cv/T-038` | 2026-11-15 | T-038: done (first pass) | done |
| `cv/T-039` | 2026-11-15 | T-039: blocked (fix) | blocked |
| `cv/T-040` | 2026-11-15 | T-040: blocked (fix) | blocked |
| `cv/T-041` | 2026-11-15 | T-041: blocked (fix) | blocked |
| `cv/T-042` | 2026-11-15 | T-042: done (first pass) | done |
| `cv/T-043` | 2026-11-15 | T-043: done (first pass) | done |
| `cv/T-044` | 2026-11-15 | T-044: done (first pass) | done |
| `cv/T-045` | 2026-11-15 | T-045: done (first pass) | done |
| `cv/T-048` | 2026-11-15 | T-048: done (first pass) | done |
| `cv/T-049` | 2026-11-15 | T-049: done (fix) | done |
| `cv/T-050` | 2026-11-15 | T-050: done (first pass) | done |
| `cv/T-051` | 2026-11-15 | T-051: done (fix) | done |
| `cv/T-052` | 2026-11-15 | T-052: done (first pass) | done |
| `cv/T-053` | 2026-11-15 | T-053: done (first pass) | done |
| `cv/T-054` | 2026-11-15 | T-054: done (first pass) | done |
| `cv/T-055` | 2026-11-15 | T-055: done (fix) | done |
| `cv/T-056` | 2026-11-15 | T-056: done (first pass) | done |
| `cv/T-057` | 2026-11-15 | T-057: done (first pass) | done |
| `cv/T-058` | 2026-11-16 | T-058: done (first pass) | done |
| `cv/T-059` | 2026-11-16 | T-059: blocked (fix) | blocked |
| `cv/T-060` | 2026-11-16 | T-060: done (first pass) | done |
| `cv/T-061` | 2026-11-16 | T-061: done (fix) | done |
| `cv/T-062` | 2026-11-16 | T-062: done (fix) | done |
| `cv/T-063` | 2026-11-16 | T-063: done (first pass) | done |
| `cv/T-064` | 2026-11-16 | T-064: done (first pass) | done |
| `cv/T-065` | 2026-11-16 | T-065: done (first pass) | done |
| `cv/T-066` | 2026-11-16 | T-066: done (first pass) | done |
| `cv/T-067` | 2026-11-16 | T-067: done (first pass) | done |
| `cv/T-068` | 2026-11-16 | T-068: done (first pass) | done |
| `cv/T-069` | 2026-11-16 | T-069: done (first pass) | done |
| `cv/T-070` | 2026-11-16 | T-070: done (first pass) | done |
| `cv/T-071` | 2026-11-16 | T-071: done (first pass) | done |
| `cv/T-072` | 2026-11-16 | T-072: done (first pass) | done |
| `cv/T-073` | 2026-11-16 | T-073: done (first pass) | done |
| `cv/T-074` | 2026-11-16 | T-074: done (first pass) | done |
| `cv/T-075` | 2026-11-16 | T-075: done (first pass) | done |
| `cv/T-076` | 2026-11-16 | T-076: done (first pass) | done |
| `cv/T-077` | 2026-11-16 | T-077: done (first pass) | done |
| `cv/T-078` | 2026-11-16 | T-078: done (first pass) | done |
| `cv/T-079` | 2026-11-16 | T-079: done (first pass) | done |
| `cv/T-080` | 2026-11-16 | T-080: done (first pass) | done |
| `cv/T-081` | 2026-11-16 | T-081: done (first pass) | done |
| `cv/T-082` | 2026-11-16 | T-082: done (first pass) | done |
| `cv/T-083` | 2026-11-16 | T-083: done (first pass) | done |
| `cv/T-084` | 2026-11-16 | T-084: done (fix) | done |
| `cv/T-085` | 2026-11-16 | T-085: done (first pass) | done |
| `cv/T-086` | 2026-11-16 | T-086: done (first pass) | done |
| `cv/T-087` | 2026-11-16 | T-087: done (first pass) | done |
| `cv/T-088` | 2026-11-16 | T-088: done (first pass) | done |
| `cv/T-089` | 2026-11-16 | T-089: done (first pass) | done |
| `cv/T-090` | 2026-11-16 | T-090: done (first pass) | done |
| `cv/T-091` | 2026-11-16 | T-091: done (first pass) | done |
| `cv/T-092` | 2026-11-16 | T-092: done (first pass) | done |
| `cv/T-093` | 2026-11-16 | T-093: done (first pass) | done |
| `cv/T-094` | 2026-11-16 | T-094: done (first pass) | done |
| `cv/T-098` | 2026-11-16 | T-098: done (first pass) | done |
| `cv/T-099` | 2026-11-16 | T-099: done (fix) | done |
| `cv/T-100` | 2026-11-16 | T-100: done (fix) | done |
| `cv/T-101` | 2026-11-16 | T-101: done (first pass) | done |
| `cv/T-102` | 2026-11-16 | T-102: done (fix) | done |
| `cv/T-103` | 2026-11-16 | T-103: done (first pass) | done |
| `cv/T-104` | 2026-11-16 | T-104: done (first pass) | done |
| `cv/T-105` | 2026-11-16 | T-105: done (first pass) | done |
| `cv/T-106` | 2026-11-16 | T-106: done (fix) | done |
| `cv/T-107` | 2026-11-16 | T-107: done (first pass) | done |
| `cv/T-108` | 2026-11-16 | T-108: done (first pass) | done |
| `cv/T-109` | 2026-11-16 | T-109: done (first pass) | done |
| `cv/T-110` | 2026-11-16 | T-110: done (first pass) | done |
| `cv/T-111` | 2026-11-16 | T-111: done (first pass) | done |
| `cv/T-112` | 2026-11-16 | T-112: done (first pass) | done |
| `cv/T-113` | 2026-11-16 | T-113: done (first pass) | done |
| `cv/T-114` | 2026-11-16 | T-114: done (first pass) | done |
| `cv/T-115` | 2026-11-16 | Tarif T-115: denetim tur 2 | ? |
| `cv/T-116` | 2026-11-16 | T-116: done (first pass) | done |
| `cv/T-119` | 2026-11-21 | T-119: done (first pass) | done |
| `cv/T-120` | 2026-11-21 | T-120: done (first pass) | done |
| `cv/T-121` | 2026-11-21 | T-121: done (first pass) | done |
| `cv/T-122` | 2026-11-21 | T-122: done (first pass) | done |
| `cv/T-123` | 2026-11-21 | T-123: done (first pass) | done |
| `cv/T-126` | 2026-11-21 | T-126: blocked (fix) | blocked |
| `cv/T-128` | 2026-11-21 | T-128: done (first pass) | done |
| `cv/T-129` | 2026-11-21 | T-129: done (first pass) | done |
| `cv/T-138` | 2026-11-21 | T-138: done (first pass) | done |
| `cv/T-151` | 2026-11-21 | T-151: done (first pass) | done |
| `cv/T-152` | 2026-11-21 | T-152: done (first pass) | done |
| `cv/T-153` | 2026-11-21 | T-153: done (fix) | done |
| `cv/T-154` | 2026-11-21 | T-154: done (fix) | done |
| `cv/T-155` | 2026-11-21 | T-155: done (first pass) | done |
| `cv/T-156` | 2026-11-21 | T-156: done (first pass) | done |
| `cv/T-157` | 2026-11-21 | T-157: done (first pass) | done |
| `cv/T-158` | 2026-11-21 | T-158: done (first pass) | done |
| `cv/T-159` | 2026-11-21 | T-159: done (first pass) | done |
| `cv/T-160` | 2026-11-21 | T-160: done (first pass) | done |
| `cv/T-161` | 2026-11-21 | T-161: done (first pass) | done |
| `cv/T-162` | 2026-11-21 | T-162: done (first pass) | done |
| `cv/T-164` | 2026-11-21 | T-164: done (first pass) | done |
| `cv/T-165` | 2026-11-21 | T-165: done (first pass) | done |
| `cv/T-166` | 2026-11-21 | T-166: blocked (fix) | blocked |
| `cv/T-167` | 2026-11-22 | T-167: done (fix) | done |
| `cv/T-168` | 2026-11-22 | T-168: blocked (fix) | blocked |
| `cv/T-169` | 2026-11-22 | T-169: blocked (fix) | blocked |
| `cv/T-170` | 2026-11-22 | T-170: done (fix) | done |
| `cv/T-171` | 2026-11-22 | T-171: done (fix) | done |
