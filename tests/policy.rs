use robsturust::{
    bench::{Applied, Delta, Phase, PhaseBuilder, Reading},
    metrics::Sample,
    priority::{
        eligible, kernel_is_heavy, Change, Cohort, Gate, Lease, Pressure, Release, Request, View,
        Windows, COOLDOWN, OPEN_FLOOR, PATIENCE, PAUSE, RELEASE_FLOOR,
    },
};
use std::time::Duration;
const MINI: Windows = Windows {
    minimized: true,
    visible: false,
};
const OPEN: Windows = Windows {
    minimized: false,
    visible: true,
};
#[test]
fn only_initial_standalone_windows_are_candidates() {
    let set = [(2, 1), (4, 2), (5, 4), (6, 1), (7, 1)];
    let window = |pid| match pid {
        2 => MINI,
        4..=6 => OPEN,
        _ => Windows::default(),
    };
    assert_eq!(eligible(&set, None, window), [2, 6]);
    assert_eq!(eligible(&set, Some(6), window), [6]);
    for pid in [4, 5, 7, 100] {
        assert!(eligible(&set, Some(pid), window).is_empty())
    }
}
#[test]
fn never_target_a_visible_or_focused_editor_even_with_another_window_minimized() {
    let mut gate = Gate::default();
    let mut step = |seconds, w, fg| gate.evaluate(Duration::from_secs(seconds), w, fg, 3, true);
    for (second, w, fg) in [
        (0, MINI, 5),
        (7, MINI, 5),
        (8, OPEN, 5),
        (40, MINI, 5),
        (47, MINI, 5),
    ] {
        assert_eq!(step(second, w, fg), Request::default());
    }
    assert_eq!(
        step(48, MINI, 5),
        Request {
            cpu: true,
            memory: true
        }
    );
    for (w, fg) in [
        (MINI, 3),
        (MINI, 0),
        (Windows::default(), 5),
        (
            Windows {
                minimized: true,
                visible: true,
            },
            5,
        ),
    ] {
        assert_eq!(step(100, w, fg), Request::default());
        assert_eq!(step(110, MINI, 5), Request::default());
        assert!(step(119, MINI, 5).cpu);
    }
}
#[test]
fn memory_priority_is_adaptive_and_cannot_be_changed_by_pressure_alone() {
    let mut p = Pressure::default();
    for (free, expect) in [
        (15, false),
        (14, true),
        (16, true),
        (21, true),
        (22, false),
        (18, false),
    ] {
        assert_eq!(p.update(free, 100), expect)
    }
    assert!(!p.update(0, 0));
    assert!(!p.update(u64::MAX, u64::MAX));
    let mut gate = Gate::default();
    gate.evaluate(Duration::ZERO, MINI, 5, 1, false);
    assert_eq!(
        gate.evaluate(Duration::from_secs(9), MINI, 5, 1, false),
        Request {
            cpu: true,
            memory: false
        }
    );
    assert_eq!(
        gate.evaluate(Duration::from_secs(10), OPEN, 5, 1, true),
        Request::default()
    );
}
#[test]
fn nondefault_settings_are_never_overwritten() {
    use Change::*;
    assert_eq!(Lease::Free.decide(5, 5, 4, true), Apply);
    assert_eq!(Lease::Free.decide(4, 5, 4, true), Retire);
    assert_eq!(Lease::Owned.decide(4, 5, 4, false), Restore);
    assert_eq!(Lease::Owned.decide(4, 5, 4, true), Leave);
    assert_eq!(Lease::Owned.decide(3, 5, 4, false), Retire);
    assert_eq!(Lease::Owned.decide(5, 5, 4, true), Retire);
    assert_eq!(Lease::Retired.decide(5, 5, 4, true), Leave);
}
const GB: u64 = 1 << 30;
/// The user is typing in Studio unless a test says otherwise.
fn view(now: u64, resident: u64) -> View {
    View {
        now: Duration::from_secs(now),
        minimized: false,
        behind: false,
        idle: Duration::ZERO,
        resident,
    }
}
fn minimized(now: u64, resident: u64) -> View {
    View {
        minimized: true,
        ..view(now, resident)
    }
}
fn behind(now: u64, resident: u64) -> View {
    View {
        behind: true,
        ..view(now, resident)
    }
}
fn paused(now: u64, resident: u64) -> View {
    View {
        idle: PAUSE,
        ..view(now, resident)
    }
}
#[test]
fn a_minimized_editor_is_released_on_arrival_and_not_again() {
    let mut r = Release::default();
    assert!(r.due(minimized(0, RELEASE_FLOOR)));
    assert!((1..100).all(|s| !r.due(minimized(s, RELEASE_FLOOR))));
    assert!(!r.due(view(100, OPEN_FLOOR)));
    assert!(r.due(minimized(101, OPEN_FLOOR)));
    let mut small = Release::default();
    assert!(!small.due(minimized(0, RELEASE_FLOOR - 1)));
}
#[test]
fn work_in_another_program_releases_studio_even_while_typing() {
    let mut r = Release::default();
    assert!((0..30).all(|s| !r.due(view(s, 2 * GB))));
    // A quick look at another window is not enough.
    assert!(!r.due(behind(30, 2 * GB)) && !r.due(behind(31, 2 * GB)));
    assert!(!r.due(view(32, 2 * GB)));
    assert!((33..36).all(|s| !r.due(behind(s, 2 * GB))));
    assert!(r.due(behind(36, 2 * GB)));
    let mut medium = Release::default();
    assert!((0..100).any(|s| medium.due(behind(s, RELEASE_FLOOR))));
}
#[test]
fn an_editor_in_front_waits_for_loading_and_for_a_pause() {
    let mut r = Release::default();
    // Loading. The size keeps changing, so nothing happens even when idle.
    assert!((0..40).all(|s| !r.due(paused(s, GB + s * (64 << 20)))));
    // Stable, but the user is working.
    assert!((40..70).all(|s| !r.due(view(s, 4 * GB))));
    assert!(r.due(paused(70, 4 * GB)));
    // It reads back what it uses. That size becomes the new baseline.
    assert!((71..2000).all(|s| !r.due(paused(s, 2 * GB))));
    // Real growth later is released again.
    assert!((2000..2020).any(|s| r.due(paused(s, 3 * GB))));
    let mut small = Release::default();
    assert!((0..100).all(|s| !small.due(paused(s, OPEN_FLOOR - 1))));
}
#[test]
fn a_process_that_never_holds_still_is_not_forgotten() {
    let mut r = Release::default();
    let moving = |s: u64| 2 * GB + (s / 10 % 2) * GB;
    let first = (0..200).find(|&s| r.due(behind(s, moving(s))));
    assert_eq!(first, Some(PATIENCE.as_secs()));
}
#[test]
fn growth_is_not_released_before_the_cooldown() {
    let mut r = Release::default();
    let size = |s: u64| if s < 60 { GB } else { 4 * GB };
    assert!(r.due(minimized(0, 4 * GB)));
    assert!((1..COOLDOWN.as_secs()).all(|s| !r.due(minimized(s, size(s)))));
    assert!(r.due(minimized(COOLDOWN.as_secs(), 4 * GB)));
}
#[test]
fn newcomers_join_once_and_playtest_children_never_do() {
    let mut c = Cohort::default();
    let open = |_| OPEN;
    assert_eq!(c.newcomers(&[(2, 1)], &[], None, open), [2]);
    assert!(c.newcomers(&[(2, 1)], &[2], None, open).is_empty());
    // 5 was started by editor 2. It stays out after 2 has closed.
    assert_eq!(
        c.newcomers(&[(2, 1), (5, 2), (9, 1)], &[2], None, open),
        [9]
    );
    assert!(c.newcomers(&[(5, 2), (9, 1)], &[9], None, open).is_empty());
    c.refuse(9);
    assert!(c.newcomers(&[(9, 1)], &[], None, open).is_empty());
    // Windows can reuse a PID once the first process is gone.
    assert!(c.newcomers(&[], &[], None, open).is_empty());
    assert_eq!(c.newcomers(&[(9, 1)], &[], None, open), [9]);
    assert!(c
        .newcomers(&[(7, 1)], &[], None, |_| Windows::default())
        .is_empty());
    assert_eq!(c.newcomers(&[(7, 1), (8, 1)], &[], Some(8), open), [8]);
}
#[test]
fn kernel_warning_needs_both_size_and_share() {
    const MB: u64 = 1 << 20;
    assert!(kernel_is_heavy(5088 * MB, 10169 * MB));
    assert!(!kernel_is_heavy(500 * MB, 2048 * MB));
    assert!(!kernel_is_heavy(2048 * MB, 65536 * MB));
    assert!(!kernel_is_heavy(2048 * MB, 0));
}
fn phase(active: bool, missing: bool, fg: bool) -> Phase {
    let mut builder = PhaseBuilder::default();
    for i in 0..=2 {
        let values = [0, 1].map(|id| Reading {
            usage: Sample {
                cpu_ticks: i * 10_000_000 * (1 + u64::from(active)),
                working_bytes: 200 << 20,
                private_bytes: 300 << 20,
                available_bytes: 600 << 20,
                foreground: id == 0 && fg,
            },
            private_resident: if missing && i == 1 {
                None
            } else {
                Some((110 + 50 * u64::from(active)) << 20)
            },
            faults: (u32::MAX - 1).wrapping_add(4 * i as u32),
        });
        builder
            .record(
                &values,
                Applied {
                    eco_qos: usize::from(active),
                    ..Default::default()
                },
            )
            .unwrap();
    }
    builder.finish(2., 8).unwrap()
}
#[test]
fn no_invented_savings_for_inactive_policy_or_focus_loss() {
    assert!(Delta::between(&phase(false, false, true), &phase(false, false, true)).is_err());
    assert!(Delta::between(&phase(false, false, false), &phase(true, false, true)).is_err());
    assert!(Delta::between(&phase(true, false, true), &phase(true, false, true)).is_err());
}
#[test]
fn paired_aggregate_keeps_regressions_and_unavailable_private_ram() {
    let a = phase(false, false, true);
    let b = phase(true, false, true);
    assert_eq!(a.total.working_avg_mib, 400.);
    assert_eq!(b.total.private_avg_mib, 600.);
    assert_eq!(a.faults_per_second, 8.);
    let delta = Delta::between(&a, &b).unwrap();
    assert_eq!(delta.cpu_points, 25.);
    assert_eq!(delta.private_resident_mib, Some(100.));
    assert_eq!(
        Delta::between(&a, &phase(true, true, true))
            .unwrap()
            .private_resident_mib,
        None
    );
}
