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
//! - Sim tek yuva tutar: `Vm.current_presentation: Option<i64>`
//!   (`crates/uw_sim/src/lib.rs:324-327`) + tek `presentation_duration`.
//!   `start_presentation` (`src/ops.rs:1400-1405`) yuvayı ikinci sunumla
//!   ezer; bayraklar (read_only/manual_end_only) sunum kaydı alanıdır,
//!   simin kayıt tablosu olmadığından `Vm`'e hiç ulaşmaz
//!   (`kit-meta/records/presentations.toml:14-19`).
//! - Bu, `docs/KNOWLEDGE.md:94`'teki mevcut kayıtla aynıdır ("yeni
//!   `start_presentation` açık olanı kapatır") — ama kayıt motor kanıtı
//!   değildir; C-ui deneyi tam da bunu oyunda sınar. Simde "birlikte
//!   dururlar" sonucu çıkamaz: temsil edecek ikinci yuva yok.
//! - Gerçek keep-alive'ın bekçi koşulu simde yok: `lower/ui.rs:123-136`
//!   `keep_up_ops` ve `crates/uw_core/std/ui.uw:123-127` `keep_alive`
//!   `is_presentation_active` ister; op simde desteklenmez (son test sabitler).
//!   Deney-kısa devresi bu yüzden korumasız başlatma dizisidir.
//! - `on_load` gövdeleri (overlay yaratma/yerleştirme) de simde yoktur;
//!   yaratma op'ları `tests/c8_and_farewell.rs`'te reddedilmiş olarak
//!   sabittir. Senaryo bu yüzden yalnız iskeleti koşar: açılış + süre.
//!   İki sunumun kimliği alex'in gerçek ekranlarıdır
//!   (`prsnt_uw_stamina_stamina_hud`, `prsnt_uw_headcount_headcount_hud`;
//!   bayrakları `examples/alex/features/{stamina,headcount}.uw`).
//!
//! Sahibi kartı: `docs/bilgi/sal-a10-checkup.md` (entegratör CHECKUP'a işler).

use uw_sim::{Arg, Op, SimError, Vm};

/// İki ekranın `on_load` kuyruğundaki dayanma süresi
/// (`presentation_set_duration 999999`, `lower/ui.rs:426`).
const KEEP_UP_DURATION: i64 = 999_999;

const STAMINA_HUD: &str = "prsnt_uw_stamina_stamina_hud";
const HEADCOUNT_HUD: &str = "prsnt_uw_headcount_headcount_hud";

fn op(name: &str, args: Vec<Arg>) -> Op {
    Op::new(name, args)
}

fn name(s: &str) -> Arg {
    Arg::Name(s.into())
}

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
/// ve `vn_box`'ın kapanış biçimi) simde A'yı geri getirmez: süre 0 olur,
/// yuva yine B'dir. Oyunda B kapanınca A görünür kalırsa motorun gerisinde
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
        Some(headcount),
        "closing B does not restore A: the sim keeps no stack to fall back to"
    );
    assert_ne!(vm.current_presentation, Some(stamina));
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

/// Deneyin korumasız kalmasının nedeni: gerçek keep-alive'ın bekçisi ve
/// arka-kanal açılışı simde desteklenmez. `is_presentation_active`
/// (`lower/ui.rs:126-135`, `std/ui.uw:124`) ve menüye özgü
/// `start_background_presentation` (`header_operations.py:364`) sessizce
/// geçmemeli — ikisi de `UnsupportedOp` ile reddedilir. Bunlardan biri
/// simde açılırsa bu test kırılır ve yukarıdaki senaryo bekçili yazılmalı.
#[test]
fn the_keep_alive_guard_and_background_start_stay_refused() {
    let mut vm = Vm::new();
    for op_name in ["is_presentation_active", "start_background_presentation"] {
        assert_eq!(
            vm.run_ops(&[op(op_name, vec![name(STAMINA_HUD)])]),
            Err(SimError::UnsupportedOp(op_name.into())),
            "{op_name} is not modeled in the sim yet"
        );
        assert!(!supported_ops_contains(op_name), "{op_name} is not claimed");
    }
}

fn supported_ops_contains(name_: &str) -> bool {
    uw_sim::supported_ops().contains(&name_)
}
