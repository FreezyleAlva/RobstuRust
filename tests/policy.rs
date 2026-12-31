use robsturust::{
    bench::{Applied, Delta, Phase, PhaseBuilder, Reading},
    metrics::Sample,
    priority::{eligible, Change, Gate, Lease, Pressure, Release, Request, Windows, RELEASE_FLOOR},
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
#[test]
fn ram_is_released_once_per_minimized_period_and_only_when_worthwhile() {
    let mut r = Release::default();
    assert!(!r.due(false, u64::MAX));
    assert!(r.due(true, RELEASE_FLOOR));
    assert!(!r.due(true, u64::MAX));
    assert!(!r.due(false, u64::MAX));
    assert!(r.due(true, u64::MAX));
    let mut small = Release::default();
    assert!(!small.due(true, RELEASE_FLOOR - 1));
    assert!(!small.due(true, u64::MAX));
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
