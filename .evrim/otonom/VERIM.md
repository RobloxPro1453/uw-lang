# Verim analizi (py/verim.py üretir; elle düzenleme, gerekçe KARARNAMELER/DERSLER'e)

Tarih: 2026-12-12 · kayıt: 74 tur · puan ağırlıkları: {'kapanan': 3.0, 'deney': 2.0, 'hata': 2.0, 'test': 0.1, 'belge': 0.02} (belge tavanı 3.0)

## Yöntem başına (bir tur birden çok yöntem taşıyabilir: etkiler karışık, eğilim olarak oku)

| Yöntem | Tur | Ort. verim (puan / 5s puanı) | Toplam kota5s | Toplam puan |
|---|---|---|---|---|
| paralel-50 | 3 | 2.29 | 59 | 134.8 |
| buyuk-paket | 4 | 1.99 | 54 | 107.3 |
| tek-akis | 8 | 1.52 | 60 | 91.2 |
| probe-dongusu | 2 | 0.94 | 37 | 34.7 |
| kucuk-adim-coderabbit | 1 | 0.72 | 30 | 21.7 |
| ana-yalniz-birlestir | 1 | 0.36 | 83 | 29.5 |
| paralel-worktree-4 | 1 | 0.36 | 83 | 29.5 |
| sonnet-belge | 1 | 0.36 | 83 | 29.5 |
| alt-ajan-denetim | 1 | 0.27 | 11 | 3.0 |
| alt-ajan-serit | 7 | 0.13 | 250 | 33.7 |
| 3 alt ajan eszamanli gece plani envanteri + ana ajan roadmap | 1 | 0.00 | 0 | 0.1 |
| 3 alt ajan paralel envanter + ana ajan tasarim | 1 | 0.00 | 0 | 0.4 |
| adim-commit | 46 | 0.00 | 0 | 1829.5 |
| coklu-ajan | 3 | 0.00 | 90 | 0.0 |
| hedefli-test | 46 | 0.00 | 0 | 1829.5 |
| meclis | 1 | 0.00 | 0 | 50.1 |
| olcum-once-fix | 45 | 0.00 | 0 | 1595.8 |
| sapma-notu | 1 | 0.00 | 0 | 233.7 |
| tek-yurutucu | 46 | 0.00 | 0 | 1829.5 |

## Turlar

| Tur | Son | Yöntem | kota5s | Puan | Verim | Not |
|---|---|---|---|---|---|---|
| 1 | 2026-12-06T16:26 | tek-akis | 11 | 2.7 | 0.25 (tahmini) | on game.<hook> 55 kanca + when atlama hatası; hook_probe |
| 2 | 2026-12-06T16:26 | probe-dongusu | 7 | 13.0 | 1.86 (tahmini) | C kancası, ok atma, C engel, menü yolu yok, kendi ekran; A2.2 kapandı |
| 3 | 2026-12-06T16:26 | alt-ajan-serit, probe-dongusu, kucuk-adim-coderabbit | 30 | 21.7 | 0.72 (tahmini) | override + kanca cevabı, 25 okuyucu (şerit), native_lock (şerit), krallık araştırması; oyun 3 hata + CodeRabbit 2 |
| 4 | 2026-12-06T16:26 | alt-ajan-denetim | 11 | 3.0 | 0.27 (tahmini) | temizlik: 507→53 canlı belge, _yerel/, probes/, BILGI_DIZINI |
| 5 | 2026-12-06T16:28 | tek-akis | 7 | 7.2 | 1.03 | verim döngüsü kuruldu (py/verim.py, KARARNAME), README/ROADMAP ilerleme yenilendi (v1 13,4→16,7) |
| 6 | 2026-12-06T19:41 | paralel-worktree-4, sonnet-belge, ana-yalniz-birlestir | 83 | 29.5 | 0.36 | 2 dalga, 9 alt ajan; ana bağlam %23; CodeRabbit 1. dalga 2 major düzeldi |
| 7 | 2026-12-07T13:52 | buyuk-paket, tek-akis | 13 | 42.4 | 3.26 | buyuk birlestirme: wait f(), Gemini G1-G3, C3.2k, merchant; alt ajansiz; kota pencere yenilenmesini gecti, yaklasik |
| 8 | 2026-12-07T17:29 | buyuk-paket, tek-akis | 14 | 34.8 | 2.49 | kucuk kalanlar tek pakette; alt ajansiz; CodeRabbit 1 major 3 minor duzeldi |
| 9 | 2026-12-07T19:00 | tek-akis | 8 | 0.1 | 0.01 (tahmini) | README yeniden tasarim + surum 0.2.0 yayini; pencere yenilenmesini gecti, yaklasik |
| 8 | 2026-12-09T22:25 | tek-akis | 7 | 4.0 | 0.57 (tahmini) | txt decompile-recompile arastirmasi: tag56 decode probu + native export build probu (33/34 txt bayt-ayni) |
| 9 | 2026-12-09T22:58 | alt-ajan-serit | 30 | 6.0 | 0.20 (tahmini) | uw decompile X1-X4: 10 alt ajan paralel, Native+LND canli test; kit_identity onceden kirmizi |
| 10 | 2026-12-09T23:39 | alt-ajan-serit | 35 | 6.0 | 0.17 (tahmini) | UW Studio decompile browser: 10 alt ajan, LND screenshot+self-test dogrulandi; tek exe 8.6MB |
| 11 | 2026-12-10T00:18 | alt-ajan-serit | 40 | 0.0 | 0.00 (tahmini) | Tauri Studio gecisi: 8 arastirma + 5 kod ajani, exe ekran goruntusu dogrulandi; decompile X5 ajani ayrica suruyor |
| 12 | 2026-12-10T00:41 | 3 alt ajan paralel envanter + ana ajan tasarim | 0 | 0.4 | 0.00 (tahmini) | tum repo + Studio evi tasarimi; calisan koda dokunulmadi; docs_map kirmizi baska oturum dosyasi yuzunden |
| 13 | 2026-12-10T01:39 | alt-ajan-serit | 45 | 0.0 | 0.00 (tahmini) | 12 lane temizlik+restructure: tum workspace yesil (kit_identity haric), studio exe ekran goruntusu dogrulandi |
| 14 | 2026-12-10T02:54 | alt-ajan-serit | 50 | 0.0 | 0.00 (tahmini) | 9 serit studio kullanim dalgasi + decompile standardi: workspace yesil (kit_identity haric), exe 7 ekran goruntusuyle dogrulandi |
| 15 | 2026-12-10T03:16 | alt-ajan-serit | 20 | 0.0 | 0.00 (tahmini) | Photocraft portable indirildi+gomme denendi: icinde gorunuyor ama winit konumu geri dayatiyor, roadmap'e birakildi (KNOWLEDGE notu) |
| 16 | 2026-12-10T03:18 | 3 alt ajan eszamanli gece plani envanteri + ana ajan roadmap | 0 | 0.1 | 0.00 (tahmini) | GECE-ROADMAP.md yazildi; docs_map yesil; kalici anlayisli ekip direktifi DERSLERe yazildi |
| 17 | 2026-12-10T03:21 | tek-akis | 0 | 0.0 | 0.00 (tahmini) | GECE-ROADMAP kotasiz 5 gun kampanyaya cevrildi retry7 photocraft duzeltildi |
| 18 | 2026-12-10T03:22 | tek-akis | 0 | 0.0 | 0.00 (tahmini) | roadmap tek kosuya cevrildi 5 gun dagitimi kaldirildi |
| 19 | 2026-12-10T04:07 | coklu-ajan | 30 | 0.0 | 0.00 (tahmini) | gece maratonu: 6 serit + supurme, 10 is commit, workspace 1392 passed (tek kit_identity), golden 84.8->7.5sn, B0.4 iskelet + build --json + sim + why |
| 20 | 2026-12-10T10:40 | coklu-ajan | 30 | 0.0 | 0.00 (tahmini) | devrim dalga1+2: 31 serit, B0.5/B1.1/B1.2/B1.4/C5.2/C5.3/E4/D6modulu/D3kd/F9/ms? kapilar tries/report/llm/sim genisletme, studio koruma+yazma |
| 21 | 2026-12-10T11:30 | coklu-ajan | 30 | 0.0 | 0.00 (tahmini) | devrim dalga3: 16 serit, B0.6M1/D6worms/ms{}33/F11/F12/E4flags/C8ornek/E13/graph/olaybekleme, studio veto+yazma donus |
| 22 | 2026-12-10T14:38 | buyuk-paket | 15 | 21.0 | 1.40 (tahmini) | wave5 (14 lane): C2.3/C2.4k/D6/L6/L7 kapandi, ilerleme standardi |
| 23 | 2026-12-10T14:38 | buyuk-paket | 12 | 9.0 | 0.75 (tahmini) | wave6 (12 lane): key waits, diplomacy overrides, farewell, fn-local lists, BRF crossfile+lazy |
| 24 | 2026-12-10T14:38 | paralel-50 | 25 | 64.1 | 2.56 (tahmini) | wave7 (50 lane): X5 32/32, checker in build, error catalog, keep-alive, sim 128 ops, gold cells 3, hardening 15+ bugs |
| 25 | 2026-12-10T15:53 | paralel-50 | 18 | 37.0 | 2.06 (tahmini) | wave8 (41 lane): B0.6 minting landed, D4k after sugar end-to-end + company migration, alex HUD migrated, evidence re-audit headline 34.6, flagship audit ALMOST |
| 26 | 2026-12-10T17:39 | paralel-50 | 16 | 33.7 | 2.11 (tahmini) | wave9 (32 lane): L1 party probe positive, D3k-b copies + D3k-c mission-bound, legacy converter phase0, parse depth guard (lane7 fixed), mint-death consumption, gate atomicity, E14 uw_record_patch crate, sim 148 ops, J-lite assets, K-lite std |
| 27 | 2026-12-11T04:46 | tek-yurutucu, hedefli-test, adim-commit, sapma-notu | 0 | 233.7 | 0.00 (tahmini) | Adim A-E recovery tour; kota olculemedi (sahip sinirsiz dedi); workspace gate 615s; GitHub push yok |
| 28 | 2026-12-11T09:43 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 41.1 | 0.00 (tahmini) | Tur2 T1-T6; verify limit5 567s->75s; GitHub push yok |
| 29 | 2026-12-11T10:57 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 64.7 | 0.00 (tahmini) | Tur2 tamami + Tur3 T7-T11 + Tur4 T12-T16; bos taban ilk tam derleme; GitHub push yok |
| 30 | 2026-12-11T12:27 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 49.8 | 0.00 (tahmini) | Tur5 T17-T20: legacy goldens batch1, E6 coded, factions wall sapma, verify batch measured not adopted |
| 31 | 2026-12-11T13:06 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 49.8 | 0.00 (tahmini) | Tur6 T21-T24: goldens batch2, items design, E5 coded, E15 spot run 1604s passed |
| 32 | 2026-12-11T13:17 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 49.8 | 0.00 (tahmini) | Tur7 T25-T28: factions v2 seated, goldens batch3 + dump fix, ref-fill measured, determinism spot 16s |
| 33 | 2026-12-11T13:54 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 231.8 | 0.00 (tahmini) | Tur8 T29-T32: items fill wired, goldens batch4, SAL-E05 66s, workspace gate 2198 green 12:13 (alex bless origin-comment only) |
| 34 | 2026-12-11T14:18 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit, meclis | 0 | 50.1 | 0.00 (tahmini) | Tur9 T33-T36: troops fill, goldens complete 21/28, council K4 deferred, str_is_empty generator fix values_kit green 64s |
| 35 | 2026-12-11T17:47 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 232.1 | 0.00 (tahmini) | Tur10 T37-T40: parties+templates fill, roundtrip_measure 21s, workspace gate 2201 green; owner pause after tour |
| 36 | 2026-12-11T20:35 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 237.9 | 0.00 (tahmini) | Tur11 polish P1-P6: help system, zero warnings, without() wired bugfix, Studio welcome card+palette, gate 2199 green 8:39 |
| 37 | 2026-12-11T20:51 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.3 | 0.00 (tahmini) | Tur12 Q1-Q4: studio labels+chunks 3702->1377KB, menus 217 fill, mission_templates 50 fill, native_lock spot 240s |
| 38 | 2026-12-11T20:59 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.4 | 0.00 (tahmini) | Tur13 R1-R4: scenes 554 + presentations 49 fill, dialogs feasibility design, override_tables spot 33s |
| 39 | 2026-12-11T21:20 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.6 | 0.00 (tahmini) | Tur14 S1-S4: 11 tables bulk fill 2287 positions, flagship caravan slice builds, dialogs break measured, build_json spot 35s |
| 40 | 2026-12-11T21:41 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.6 | 0.00 (tahmini) | Tur15 U1-U4: dialogs 2773 line-fill runtime branch, flagship prices+balance, triggers stay Native decision, roundtrip spot 655s |
| 41 | 2026-12-11T22:08 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.8 | 0.00 (tahmini) | Tur16 V1-V4: animations 670 fill exception retired, flagship price drift, studio lazy panels 1377->572KB, naming spot 686s |
| 42 | 2026-12-11T22:25 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.8 | 0.00 (tahmini) | Tur17 W1-W4: I1 checkup package, caravan-ledger integration, dead photocraft commands removed, roundtrip-names spot 653s |
| 43 | 2026-12-11T22:45 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.8 | 0.00 (tahmini) | Tur18 X1-X4: user dialogs before pilots verified, flagship ledger caravan count, studio editor audit mature, view_corpus spot 575s |
| 44 | 2026-12-11T22:47 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.8 | 0.00 (tahmini) | Tur19 Y1-Y4: 27-table inventory complete, flagship labels audited, studio flows audited, real_brf spot 6s |
| 45 | 2026-12-11T23:05 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 50.8 | 0.00 (tahmini) | Tur20 Z1-Z4: coverage refreshed 14.5pct, caravan drift pricing, studio MRU on welcome, coverage spot 450s; owner note display_message ephemeral |
| 46 | 2026-12-11T23:49 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 15.0 | 0.00 (tahmini) | Tur22 AB1-AB5: Apple-grade tokens+toolbar+explorer+welcome+rail+console/problems, photo hidden behind flag, standalone tauri-build exe screenshot-verified, values_kit spot 70s, close-button ACL+ask fix live-verified |
| 47 | 2026-12-12T00:13 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 9.0 | 0.00 (tahmini) | Tur23 AC2-AC4: all-panel VSCode chrome pass (tokens reverted, icon actions, empty-state cards stripped, translate banner/badges removed), AC3 dirty-close live verified both branches, AC4 roundtrip_measure 16s |
| 48 | 2026-12-12T00:54 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 6.0 | 0.00 (tahmini) | Tur25 core: E0306 verified intentional boundary (uw check lowers), sim trig +7 ops and position scale/xy-rotation +14 ops with class inventory 148->169, uw_sim green. UI paused per owner. |
| 49 | 2026-12-12T01:48 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 6.2 | 0.00 (tahmini) | Tur26: catalog producer audit complete (all codes have producers), E0306 boundary verified; golden coverage campaign waves 1-3: ops 14->30, game hooks 2->9, uw coverage overall 14.8->17.4, tags_without_proof 0, golden suite green without bless. |
| 50 | 2026-12-12T01:53 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.5 | 0.00 (tahmini) | Tur26 wave 4: five dedicated game-hook goldens (join cost, upgrade cost, prisoner price, date text, use string), hooks.toml channels verified in expected.ops; game 9->14, overall 17.4->19.0, tags_without_proof 0, golden green without bless. |
| 51 | 2026-12-12T01:58 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.6 | 0.00 (tahmini) | Tur26 wave 5: six dedicated game-hook goldens (companion/prisoner limits, upgrade xp, statistics line, prisoner-can-be-sold, morale), hooks.toml channels verified in expected.ops; game 14->20, overall 19.0->20.9, tags_without_proof 0, golden green without bless. |
| 52 | 2026-12-12T02:05 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.6 | 0.00 (tahmini) | Tur26 wave 6: six dedicated game-hook goldens (item buy/sell price factors, skill modifier, detect/undetect party, reset player party name); game 20->26, overall 20.9->22.8, tags_without_proof 0, golden green without bless. |
| 53 | 2026-12-12T02:10 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.5 | 0.00 (tahmini) | Tur26 wave 7: five event-hook goldens (quick start, multiplayer mission end, buy/sell item, battle end); game 26->31, overall 22.8->24.4, tags_without_proof 0, golden green without bless. Verim analysis: paralel-50 recommendation from tahmini data, single-executor kept per owner. |
| 54 | 2026-12-12T02:15 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.0 | 0.00 (tahmini) | Tur26 priority 2 prep: I1 CHECKUP package verified executable (uw new --empty + literal snippet kit-builds 32 files exit 0; examples/merchant copy builds green); kit warnings on two morale scripts recorded inside I1; no owner-play result marked. |
| 55 | 2026-12-12T02:16 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.2 | 0.00 (tahmini) | Tur26 priority 3: fn-value audit written into design doc section 8 (emit/Ty/parser claims re-verified in current code; fn_value_design+probe_lower green; B-fnv probe kit-builds green on temp copy); finding: call-resolution sites wider than design section 5.4; narrow slice 0 proposed (const-alias lowering + surface skeleton), no code without council. |
| 56 | 2026-12-12T02:21 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.5 | 0.00 (tahmini) | Tur26 wave 8: five game-hook goldens (context menu pair, mission template name, server option to string, duel offered); clean single-channel hooks complete, game 31->36, overall 24.4->26.0, tags_without_proof 0, golden green without bless. Remaining 13 game hooks are multi-channel or kit-ambiguous. |
| 57 | 2026-12-12T02:26 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.0 | 0.00 (tahmini) | Tur26 wave 9: tagged 41 proven ops in 7 rich goldens (atlas-intersected scan), ops 30->71, overall 26.0->26.7, tags_without_proof 0. Multi-channel research: answer forms (-> text, -> (text,bool), -> (text,color), -> (number,number)) implemented and unit-tested in overrides.rs; only goldens missing for 5 note hooks + item_extra_text (wave 10 candidates). |
| 58 | 2026-12-12T02:32 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.6 | 0.00 (tahmini) | Tur26 wave 10: six multi-channel game-hook goldens using answer forms (-> (text,bool) troop note, -> text for center/faction/quest/info notes, -> (text,color) item extra text with raw RGB); game 36->42, overall 26.7->28.7, tags_without_proof 0, golden green without bless. |
| 59 | 2026-12-12T02:35 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.3 | 0.00 (tahmini) | Tur26 wave 11: three CLI table goldens (factions.like, items.override, skills.like), tables 10->13, overall 28.7->29.8, tags_without_proof 0. Trial finding: legacy has no bare-new record form for schema tables (faction_new parse-refused, folder removed). Native-body reads: server_option answers trigger_result+reg0 (needs new lowering arm), console_command is s0 text with 2 params (-> text). Bless EOL-only rewrite of existing CLI goldens reverted after diff check (ignore-cr diff empty). |
| 60 | 2026-12-12T02:52 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 5.6 | 0.00 (tahmini) | Tur26 wave 12: hooks_meta dual-reg0 rule + regen (single-line toml diff), [trigger_result, reg0] lowering arm, unit test + 49-hook test extended, server_option and console_command goldens; game 42->44, overall 29.8->30.4, full uw_core green. Regression found and fixed in all_49 test (new channel combo). |
| 61 | 2026-12-12T03:00 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 6.7 | 0.00 (tahmini) | Tur26 waves 13-14: troops/parties override CLI goldens (tables 13->15; no legacy disable form exists, measured) and final five game hooks resolved from Native bodies (cheat_mode, game_type_mission_template, on_disembark, receive_network_message, receive_url_response), game axis 44->49 COMPLETE, overall 30.4->32.7, tags_without_proof 0. |
| 62 | 2026-12-12T03:04 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.0 | 0.00 (tahmini) | Tur26 wave 15: tagged 72 atlas-verified ops already pinned in 20 alex goldens (op-line scan intersected with atlas inventory), ops 71->143, overall 32.7->34.1, tags_without_proof 0, golden green without bless. Table new/disable/hook column language decision remains open (measured blockers recorded in DEVIR). |
| 63 | 2026-12-12T03:09 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.0 | 0.00 (tahmini) | Tur26 wave 16: tagged 59 atlas-verified ops in 19 remaining core goldens (atlas-intersected op-line scan), ops 143->202, overall 34.1->35.2, tags_without_proof 0, golden green without bless; rescan confirms no proven untagged ops remain in core goldens. |
| 64 | 2026-12-12T03:18 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.3 | 0.00 (tahmini) | Tur26 wave 17: three new goldens from kit-meta/easy/ops.json words (pos_family_ext 16 ops, item_stats_ext 9, party_counts_ext 5) with kit_atlas markers; scale/rotation reads are method-form (pos.scale_x(c)) per compiler hints; ops 202->232, overall 35.2->35.8, tags_without_proof 0, golden green without bless. |
| 65 | 2026-12-12T03:25 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.1 | 0.00 (tahmini) | Tur26 wave 18: agent_family_ext golden from ops.json easy words (28 agent ops: getters, setters, conditions, wielded/party/rider lets); whole-number setter values avoid W0302; ops 232->260, overall 35.8->36.3, tags_without_proof 0, golden green without bless. |
| 66 | 2026-12-12T03:36 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.1 | 0.00 (tahmini) | Tur26 wave 19: scene_prop_ext golden (13 ops: visibility/team/cur+max hp, fade in/out, enable_after_time, num_instances, is_valid, scene_prop_kind, instance); prop.scale word exists in ops.json but does not bind for instance subjects (tried 3 forms, trimmed); ops 260->273, overall 36.3->36.6, tags_without_proof 0. |
| 67 | 2026-12-12T03:44 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.2 | 0.00 (tahmini) | Tur26 wave 20: troop_inventory_ext (15 ops incl. slot getters/setters via two-arg method forms) and text_names_ext (6 str_store name ops via text.store_* interpolation calls); ops 273->294, overall 36.6->37.0, tags_without_proof 0, golden green without bless. |
| 68 | 2026-12-12T03:57 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.2 | 0.00 (tahmini) | Tur26 wave 21: party_ops_ext (51 ops) and slots_ext (10 slot_eq/ge ops) from ops.json easy words; two words do not bind (party.remove_prisoners params-empty in data, party ignore getter has no value) and were trimmed with DEVIR note; ops 294->355, overall 37.0->38.1, tags_without_proof 0. |
| 69 | 2026-12-12T04:16 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 8.1 | 0.00 (tahmini) | Tur26 wave 22 + merchant readiness: agent_ai_ext golden (38 ops; scripted_destination write does not bind, trimmed); found caravan.uw never imported since Tur14 (dead since birth), wired it in, found+fixed two record-reader bugs (encode_ref kind.name/bare-name acceptance, encode_flags dotted constant paths), merchant kit-builds green with caravan; subagent story H1-H3 draft (265 lines) reviewed, integrated (import story), full build green with locks. CHECKUP runbook added for owner single-evening pass. |
| 70 | 2026-12-12T04:31 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 8.6 | 0.00 (tahmini) | Tur26 waves 22-23 + merchant H6-H7: agent_ai_ext (38 ops), mission_cam_ext (15) and agent_anim_ext (5) goldens; story H6-H7 integrated via subagent draft reviewed+built green (Veyra meeting, empty chest, four endings skeleton; paper item skipped—no native paper item in atlas). Ops 355->413, overall 38.8->39.2, tags_without_proof 0. Known miscompile pinned: agent_set_invulnerable_shield emits value without agent operand (native signature takes agent only). |
| 71 | 2026-12-12T04:43 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 8.2 | 0.00 (tahmini) | Tur26 close-out slice: story H8 epilogue integrated (merchant build green, locks +1 var) completing H1-H8; fixed agent_set_invulnerable_shield misemission (subject-only native op classified as value-only setter; narrow kit.rs arm, golden updated, full uw_core green). |
| 72 | 2026-12-12T04:48 | tek-yurutucu, hedefli-test, olcum-once-fix, adim-commit | 0 | 3.2 | 0.00 (tahmini) | Tur26 wave 24: method-call setters attack_action/defend_action/scripted_destination bind via run-arm paths; prop.scale reads on prop params (not on instance locals); ops 413->417, overall 39.2->39.3. Story H1-H8 now complete in merchant (build green), awaiting owner CHECKUP runbook pass. |

## Sonuç ve sıradaki deneme

- En verimli: **paralel-50** (2.29). Varsayılan yöntem bu olsun; kanıt zayıfsa (<3 tur) bir tur daha dene.
- Ağırlıkları değiştirdiysen ya da yeni yöntem bulduysan gerekçesini tek satır DERSLER'e (`cv lesson`) yaz.
