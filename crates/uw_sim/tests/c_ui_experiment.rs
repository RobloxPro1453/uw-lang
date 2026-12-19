//! SAL-A10 / C6.1 Deney C-ui prep'i: iki salt-okunur sunum aynı anda ekranda durur mu?
//!
//! Soru (ROADMAP C6.1, `docs/ROADMAP.md:517`): iki `prsntf_read_only |
//! prsntf_manual_end_only` sunumu art arda açılırsa ikisi de görünür kalıyor
//! mu? Kalıyorsa her çubuk kendi sunumunu taşıyabilir; kalmıyorsa (çakışma)
//! çubuklar tek HUD sunumunda toplanmalı (`crates/uw_core/src/lower/ui.rs:1-2`
//! bugünkü tek `prsnt_uw_hud` düzeni de bu yüzden var).
//!
//! Bu dosya oyundaki cevabı **vermez**; simin bugünkü modelini deneyin
//! çalıştıracağı op dizisiyle sabitler, böylece sahibi oyunda ne görürse
//! görüşün simin varsayımıyla mı motor gerçeğiyle mi çeliştiği tek bakışta
//! belli olur:
//!
//! - Sim tek yuva tutar: `Vm.current_presentation: Option<i64>` +
//!   tek `presentation_duration`. `start_presentation` yuvayı ikinci
//!   sunumla ezer ve öncekinin overlay'lerini siler; bayraklar
//!   (read_only/manual_end_only) sunum kaydı alanıdır, simin kayıt
//!   tablosu olmadığından `Vm`'e hiç ulaşmaz
//!   (`kit-meta/records/presentations.toml:14-19`).
//! - Bu, `docs/KNOWLEDGE.md:106`'daki kayıtla aynıdır ("yeni
//!   `start_presentation` açık olanı kapatır", Deney 1) — C-ui deneyi
//!   tam da bunu oyunda sınardı. Simde "birlikte dururlar" sonucu çıkamaz:
//!   temsil edecek ikinci yuva yok.
//! - Gerçek keep-alive'ın bekçi koşulu simde artık modellenir:
//!   `lower/ui.rs:123-136` `keep_up_ops` ve `crates/uw_core/std/ui.uw:123-127`
//!   `keep_alive` `is_presentation_active` ister; V08 ile op desteklenir
//!   (son test bekçiyi ve arka-plan açılışını sınar). Deney-kısa devresi
//!   yine korumasız başlatma dizisidir.
//! - `on_load` gövdeleri için sunum tetik kaydı (`Vm::register_presentation`)
//!   vardır; bu senaryo iskeleti koşar: açılış + süre.
//!   İki sunumun kimliği alex'in gerçek ekranlarıdır
//!   (`prsnt_uw_stamina_stamina_hud`, `prsnt_uw_headcount_headcount_hud`;
//!   bayrakları `examples/alex/features/{stamina,headcount}.uw`).
//!
//! Sahibi kartı: `docs/bilgi/sal-a10-checkup.md` (entegratör CHECKUP'a işler).

use uw_sim::{Arg, Op, Vm};

mod common;
use common::{global, name, op};

/// İki ekranın `on_load` kuyruğundaki dayanma süresi
/// (`presentation_set_duration 999999`, `lower/ui.rs:426`).
const KEEP_UP_DURATION: i64 = 999_999;

const STAMINA_HUD: &str = "prsnt_uw_stamina_stamina_hud";
const HEADCOUNT_HUD: &str = "prsnt_uw_headcount_headcount_hud";

/// Bir sunumu açıp süresini veren `on_load` iskeleti (overlay'ler simde yok).
fn open(name_: &str) -> Vec<Op> {
    vec![
        op("start_presentation", vec![name(name_)]),
        op("presentation_set_duration", vec![Arg::Int(KEEP_UP_DURATION)]),
    ]
}

/// Deneyin kendisi: A açılır, B açılır. Simde B yuvada tek başına kalır —
/// A'nın izi ne yuvada ne sürede kalmaz. Oyunda ikisi de görünürse bu model
/// yanlış demektir (bkz. dosya başı); yalnız B görünürse model tutar.
#[test]
fn second_read_only_start_replaces_the_first_in_the_single_slot() {
    let mut vm = Vm::new();
    let stamina = vm.resolve_name(STAMINA_HUD);
    let headcount = vm.resolve_name(HEADCOUNT_HUD);
    assert_ne!(stamina, headcount);

    // A açık: yuva A, süre A'nınki.
    assert!(vm.run_ops(&open(STAMINA_HUD)).unwrap());
    assert_eq!(vm.current_presentation, Some(stamina), "A opened first");
    assert_eq!(vm.presentation_duration, KEEP_UP_DURATION);

    // B açılır: yuva B olur. A'ya dönüş yolu (liste/yığın) simde yok;
    // "ikisi de açık" durumu gösterilemez, ancak A'nın ezildiği sabitlenir.
    assert!(vm.run_ops(&open(HEADCOUNT_HUD)).unwrap());
    assert_eq!(vm.current_presentation, Some(headcount), "the second start owns the slot");
    assert_ne!(vm.current_presentation, Some(stamina), "A is no longer current");
    assert_eq!(vm.presentation_duration, KEEP_UP_DURATION, "B's duration is the one recorded");

    for n in ["start_presentation", "presentation_set_duration"] {
        assert!(supported_ops_contains(n), "{n} is listed");
    }
}

/// B'yi kapatmak (`presentation_set_duration 0`, `lower/ui.rs` ekranlarının
/// ve `vn_box`'ın kapanış biçimi) simde A'yı geri getirmez: süre 0 olur ve
/// yuva boşalır. Oyunda B kapanınca A görünür kalırsa motorun gerisinde
/// bir yığın var demektir — simin temsil edebileceği bir durum değil.
#[test]
fn closing_the_second_does_not_fall_back_to_the_first() {
    let mut vm = Vm::new();
    let stamina = vm.resolve_name(STAMINA_HUD);
    let headcount = vm.resolve_name(HEADCOUNT_HUD);

    let mut ops = open(STAMINA_HUD);
    ops.extend(open(HEADCOUNT_HUD));
    ops.push(op("presentation_set_duration", vec![Arg::Int(0)]));
    assert!(vm.run_ops(&ops).unwrap());

    assert_eq!(vm.presentation_duration, 0, "B was closed by duration 0");
    assert_eq!(
        vm.current_presentation,
        None,
        "closing B leaves the slot empty: the sim keeps no stack to fall back to"
    );
    assert_ne!(vm.current_presentation, Some(stamina));
    assert_ne!(vm.current_presentation, Some(headcount));
}

/// Korumasız keep-alive: iki özellik de her kare kendi ekranını açarsa
/// (alex'te stamina + headcount'in yaptığı gibi) simde son açan yuvayı alır
/// ve her kare yer değiştirir. Oyundaki karşılığı titreme/tek görünüm
/// öngörüsüdür; ikisi sabit görünürse öngörü çöker ve sim modeli değişir.
/// Bekçi (`is_presentation_active`) simde olmadığı için kareler korumasızdır.
#[test]
fn unguarded_keep_alive_frames_flip_the_single_slot_to_the_last_starter() {
    let mut vm = Vm::new();
    let stamina = vm.resolve_name(STAMINA_HUD);
    let headcount = vm.resolve_name(HEADCOUNT_HUD);

    // Bir kare: stamina başlar, headcount başlar (aynı karede iki çağrı).
    let frame = [
        op("start_presentation", vec![name(STAMINA_HUD)]),
        op("start_presentation", vec![name(HEADCOUNT_HUD)]),
    ];
    for _ in 0..2 {
        assert!(vm.run_ops(&frame).unwrap());
        assert_eq!(vm.current_presentation, Some(headcount), "the last starter of the frame owns the slot");
    }

    // Sıra tersine dönerse slot da tersine döner: birlikte var olma değil,
    // son yazan kazanır.
    let reversed = [
        op("start_presentation", vec![name(HEADCOUNT_HUD)]),
        op("start_presentation", vec![name(STAMINA_HUD)]),
    ];
    assert!(vm.run_ops(&reversed).unwrap());
    assert_eq!(vm.current_presentation, Some(stamina), "reversing the order reverses the slot");
}

/// V08 ile keep-alive'ın bekçisi (`is_presentation_active`,
/// `lower/ui.rs:126-135`, `std/ui.uw:124`) ve menüye özgü arka-plan açılışı
/// (`start_background_presentation`, `header_operations.py:364`) artık
/// modellenir: bekçi etkin sunumun kimliğini doğrular, ikinci bir açılış
/// yuvayı devralır; arka-plan açılışı da tek yuvayı kullanır (tahmin).
#[test]
fn the_keep_alive_guard_and_background_start_are_modeled() {
    let mut vm = Vm::new();
    let stamina = vm.resolve_name(STAMINA_HUD);
    let headcount = vm.resolve_name(HEADCOUNT_HUD);
    for op_name in ["is_presentation_active", "start_background_presentation"] {
        assert!(supported_ops_contains(op_name), "{op_name} is claimed");
    }
    // Guard: not active before start, active while A owns the slot, false after B replaces A.
    assert!(!vm.is_presentation_active(stamina));
    assert!(vm.run_ops(&open(STAMINA_HUD)).unwrap());
    assert!(vm.is_presentation_active(stamina));
    assert!(!vm.is_presentation_active(headcount));
    assert!(vm.run_ops(&open(HEADCOUNT_HUD)).unwrap());
    assert!(vm.is_presentation_active(headcount));
    assert!(!vm.is_presentation_active(stamina));
    // The compiler's `if not game.is_presentation_active(s)` guard skips the body for the live id.
    let guarded_ops = vec![
        op("try_begin", vec![]),
        Op::neg("is_presentation_active", vec![Arg::Int(stamina)]),
        op("assign", vec![global("restart"), Arg::Int(1)]),
        op("try_end", vec![]),
        op("try_begin", vec![]),
        Op::neg("is_presentation_active", vec![Arg::Int(headcount)]),
        op("assign", vec![global("restart_headcount"), Arg::Int(1)]),
        op("try_end", vec![]),
    ];
    assert!(vm.run_ops(&guarded_ops).unwrap());
    assert_eq!(
        (vm.global("restart"), vm.global("restart_headcount")),
        (1, 0),
        "the live screen's guard skips; the replaced screen is no longer active"
    );
    // Background start takes the single slot and closes the foreground one.
    assert!(vm
        .run_ops(&[
            op("start_presentation", vec![name(STAMINA_HUD)]),
            op("start_background_presentation", vec![name(HEADCOUNT_HUD)]),
        ])
        .unwrap());
    assert_eq!(vm.current_presentation, Some(headcount));
    assert!(vm.presentation_background);
    assert!(!vm.is_presentation_active(stamina));
    assert!(vm.run_ops(&[op("presentation_set_duration", vec![Arg::Int(0)])]).unwrap());
    assert_eq!(vm.current_presentation, None);
    assert!(!vm.presentation_background);
}

fn supported_ops_contains(name_: &str) -> bool {
    uw_sim::supported_ops().contains(&name_)
}
