# parite_3 — Floris / Bannerpage temsilî sistem parite sınavı (ROADMAP O0.2)

ROADMAP O0.2'nin üçüncü gerçek mod parite dilimi: **Floris Mod Pack / Bannerpage / PBOD**
sistemlerinin temsili çekirdeği (savaş morali ve toparlanma sınıfı + üst düzey fonksiyonlu
yoldaş levazım ganimet ayrıştırması + turnuva bahis defteri menü/diyalog + yerli `screen`
morale HUD sunumu) saf UW ile yazılmıştır.

## Kapsama haritası

| Sistem | Dosya | Mekanizma |
|---|---|---|
| sınıf + `when` + `every` + `std.settings` | `features/morale.uw` | `class BannerState`, `when mission.is_active`, `on mission.agent_killed_or_wounded`, `every 5 seconds` |
| üst düzey `fn` + `std.list` | `features/quartermaster.uw` | `list.sort_desc`, `list.count_where`, `list.sum_by` (birinci sınıf `fn` değerleri) |
| menü + diyalog + bahis | `features/tournament.uw` | `menu warband_ledger_menu`, `extend menu.town`, `reply/talk arena_master_talk` |
| sunum HUD | `features/hud.uw` | `screen battle_morale_hud` (`on load` + `on run`) |

- **Satır kıyaslaması:** UW kod satırları ≈ **205**; Floris/PBOD Module System karşılığı (morale triggers + rally script + auto-loot sorter + tournament betting + morale presentation) ≈ **740** satır (**oran ≈ 0,28**).
- **Otomatik kanıt:** `crates/uw_core/tests/parity_suite.rs` içinde hem tam derleme hem `uw_sim` VM davranış kanıtı (savaş morali nabzı/toparlanma, levazım ganimet sıralama & otomatik satış geliri, 3 turluk turnuva bahis ödemesi).
