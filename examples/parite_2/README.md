# parite_2 — Freelancer temsilî sistem parite sınavı (ROADMAP O0.2)

ROADMAP O0.2'nin ikinci gerçek mod parite dilimi: Warband açık kaynak efsanesi **Freelancer**'ın
temel askerlik döngüsü (lorda katılma diyaloğu + günlük maaş ve terfi merdiveni + izin/firar
kuralları + kamp hizmet defteri menüsü + `override script.game_get_troop_wage` kancası) saf UW ile
yazılmıştır.

## Kapsama haritası

| Sistem | Dosya | Mekanizma |
|---|---|---|
| kariyer + tetik + olay | `features/enlistment.uw` | `event promoted`/`deserted`, günlük `every 1 days` maaş/terfi/firar makinesi |
| kanca + override | `features/duties.uw` | `on enlistment.promoted`, `on enlistment.deserted`, `override script.game_get_troop_wage` |
| diyalog | `features/dialog.uw` | `reply lord_talk` + `talk freelancer_enlist_offer` / `freelancer_leave_grant` |
| menü + uzatma | `features/camp_menu.uw` | `menu freelancer_report` + `extend menu.camp` |

- **Satır kıyaslaması:** UW kod satırları ≈ **175**; Freelancer Module System karşılığı (enlistment + pay + promotion + leave/desertion + dialogs + camp menu + wage script) ≈ **580** satır (**oran ≈ 0,30**).
- **Otomatik kanıt:** `crates/uw_core/tests/parity_suite.rs` içinde hem tam derleme hem `uw_sim` VM davranış kanıtı (günlük maaş, 7. gün terfi olayı + ikramiye, izin tüketimi ve firar cezası).
