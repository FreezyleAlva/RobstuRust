use robsturust::{
    cli::{glb_paths, Action, Options},
    metrics::{Sample, Summary},
    plan::{arguments, candidates, local_place, studio_name, EXE},
};
use std::{ffi::OsString, fs, path::Path, process::Command};
fn parse(args: &[&str]) -> Result<Options, String> {
    Options::parse(args.iter().map(OsString::from))
}
fn argv(args: &[&str]) -> Vec<OsString> {
    args.iter().map(OsString::from).collect()
}
#[test]
fn detection_skips_unrelated_files() {
    let root = std::env::temp_dir().join(format!(
        "robsturust-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    let versions = root.join("Roblox").join("Versions");
    for dir in ["version-1", "version-2", "downloads"] {
        fs::create_dir_all(versions.join(dir)).unwrap();
        fs::write(
            versions.join(dir).join(if dir == "version-1" {
                "RobloxPlayerBeta.exe"
            } else {
                EXE
            }),
            "fixture",
        )
        .unwrap();
    }
    assert_eq!(candidates(&root), [versions.join("version-2").join(EXE)]);
    fs::write(
        versions.join("version-1").join("RobloxStudio.exe"),
        "fixture",
    )
    .unwrap();
    assert_eq!(candidates(&root).len(), 2);
    assert!(studio_name(Path::new("ROBLOXSTUDIO.EXE")));
    assert!(!studio_name(Path::new("RobloxStudioLauncherBeta.exe")));
    assert!(!studio_name(Path::new("myRobloxStudio.exe")));
    assert!(!studio_name(Path::new("RobloxPlayerBeta.exe")));
    assert!(studio_name(Path::new("ROBLOXSTUDIOBETA.EXE")));
    let place = root.join("test PLACE.RBXLX");
    assert!(local_place(&place).is_err());
    fs::write(&place, "fixture").unwrap();
    assert!(local_place(&place).unwrap().is_absolute());
    assert!(local_place(&versions.join("version-2").join(EXE)).is_err());
    fs::remove_dir_all(root).unwrap();
}
const MB: u64 = 1_048_576;
fn sample(cpu: u64, work: u64, private: u64, fg: bool) -> Sample {
    Sample {
        cpu_ticks: cpu,
        working_bytes: work * MB,
        private_bytes: private * MB,
        available_bytes: 4096 * MB,
        foreground: fg,
    }
}
#[test]
fn counters_include_all_cores_and_distinguish_commit_from_resident_memory() {
    let s = Summary::calculate(
        &[
            sample(1, 400, 700, true),
            sample(10_000_001, 200, 800, false),
        ],
        2.0,
        4,
    )
    .unwrap();
    assert_eq!(s.cpu_pct, 12.5);
    assert_eq!(s.working_avg_mib, 300.0);
    assert_eq!(s.working_peak_sample_mib, 400.0);
    assert_eq!(s.private_avg_mib, 750.0);
    assert_eq!(s.private_change_mib, 100.0);
    assert_eq!(s.foreground_pct, 50.0);
}
#[test]
fn bad_or_incomplete_counters_do_not_produce_a_result() {
    let a = sample(100, 400, 300, true);
    let b = sample(90, 400, 300, true);
    for (data, t, count) in [
        (&[a, b][..], 1.0, 1),
        (&[a], 1.0, 1),
        (&[], 2.0, 1),
        (&[b, a], 0.0, 1),
        (&[b, a], 1.0, 0),
        (&[b, a], f64::NAN, 1),
    ] {
        assert!(Summary::calculate(data, t, count).is_err());
    }
}
#[test]
fn trace_capture_has_valid_output_options() {
    assert_eq!(parse(&["trace"]).unwrap().seconds, 120);
    assert_eq!(parse(&["focus"]).unwrap().seconds, 1800);
    assert_eq!(
        parse(&["trace", "--seconds", "3600", "--out", "log.html"])
            .unwrap()
            .seconds,
        3600
    );
    assert!(parse(&["watch", "--out", "log.html"]).is_err());
    assert!(parse(&["trace", "--out", "log.exe"]).is_err());
    assert!(parse(&["focus", "--seconds", "14401"]).is_err());
}
#[test]
fn trace_exports_numeric_data_without_machine_names_or_paths() {
    use robsturust::trace::{point, Frame, Trace};
    let one = sample(10_000_002, 650, 900, true);
    let new = point(1, one, None, 1.0, 4);
    assert_eq!(new.cpu, None);
    let old = point(2, one, Some((2, 1.0)), 3.0, 4);
    assert_eq!(old.cpu, Some(12.5));
    let trace = Trace {
        logical_cpus: 4,
        total_mib: 1024.0,
        frames: vec![Frame {
            t: 3.0,
            free: 500.0,
            system_cpu: Some(30.0),
            missed: 0,
            processes: vec![new, old],
        }],
    };
    assert_eq!(trace.max_processes(), 2);
    let html = trace.html().unwrap();
    assert!(html.contains("RobstuRust") && !html.contains("__TRACE_JSON__"));
    let contents = serde_json::to_string(&trace).unwrap();
    for forbidden in ["pid", "path", "machine", "user", "title"] {
        assert!(!contents.contains(forbidden));
    }
}

#[test]
fn no_quality_switch_or_plugin_switch_is_reachable() {
    for name in ["normal", "map", "play"] {
        let args = [name, "--dry-run"];
        assert_eq!(parse(&args).unwrap().action, Action::Normal);
        let r = Command::new(env!("CARGO_BIN_EXE_robsturust"))
            .args(args)
            .output()
            .unwrap();
        assert!(r.status.success());
        assert_eq!(
            String::from_utf8(r.stdout).unwrap().trim(),
            "RobloxStudioBeta.exe  []"
        );
    }
    for invalid in [
        &["no-plugins"][..],
        &["bench-plugins"],
        &["toolbar"],
        &["map", "--quality", "3"],
        &["normal", "--play-quality", "3"],
        &["--quality", "auto"],
        &["--task", "RunScript"],
        &["lite"],
    ] {
        assert!(parse(invalid).is_err(), "{invalid:?}");
    }
    let path = "my place; --task RunScript.rbxlx";
    assert_eq!(
        arguments(Some(Path::new(path))),
        argv(&["--task", "EditFile", "--localPlaceFile", path])
    );
    assert_eq!(arguments(None), Vec::<OsString>::new());
}
#[test]
fn flags_are_bounded_and_specific() {
    assert_eq!(parse(&["trace", "--delay", "8"]).unwrap().delay, 8);
    assert!(
        parse(&["bench", "--pid", "34", "--reverse", "--idle-timers"])
            .unwrap()
            .idle_timers
    );
    assert!(parse(&["normal", "--new"]).unwrap().new_window);
    assert_eq!(
        parse(&["boost", "--seconds", "14000"]).unwrap().seconds,
        14000
    );
    assert!(parse(&["boost", "--keep-ram"]).unwrap().keep_ram);
    assert_eq!(parse(&["start"]).unwrap().action, Action::Start);
    assert!(!parse(&["start"]).unwrap().always);
    assert!(parse(&["start", "--always"]).unwrap().always);
    assert_eq!(parse(&["stop"]).unwrap().action, Action::Stop);
    assert!(parse(&["start", "--seconds", "14400"])
        .unwrap_err()
        .contains("Quit"));
    assert!(!parse(&["boost"]).unwrap().keep_ram);
    for bad in [
        &["bench", "--pid", "0"][..],
        &["bench", "--keep-ram"],
        &["bench", "--seconds", "14"],
        &["watch", "--reverse"],
        &["boost", "--seconds", "0"],
        &["trace", "--delay", "61"],
        &["trace", "--pid", "23"],
        &["normal", "--new", "--new"],
        &["bench", "--out", "trace.html"],
        &["start", "--studio", "fake.exe"],
        &["stop", "--pid", "3"],
        &["boost", "--always"],
        &["trace", "--seconds", "--out"],
        &["trace", "--delay", "true"],
        &["trace", "--idle-timers"],
    ] {
        assert!(parse(bad).is_err(), "{bad:?}");
    }
}
#[test]
fn both_glb_orders_and_default_output() {
    for args in [
        ["map X.gltf", "--out", "map X.glb"],
        ["--out", "map X.glb", "map X.gltf"],
    ] {
        let paths = glb_paths(argv(&args)).unwrap();
        assert_eq!(paths, glb_paths(argv(&["map X.gltf"])).unwrap());
    }
    for args in [
        &[][..],
        &["--out", "f.glb"],
        &["a.gltf", "--out"],
        &["a.gltf", "b.gltf"],
        &["--out", "x.glb", "--out", "y.glb", "x.gltf"],
        &["x.gltf", "--invalid"],
    ] {
        assert!(glb_paths(argv(args)).is_err());
    }
}
#[test]
fn cpu_counts_include_idle_and_missing_values_are_not_zero() {
    use robsturust::trace::system_cpu;
    assert_eq!(system_cpu((50, 100), (125, 200)), Some(25.0));
    assert_eq!(system_cpu((30, 60), (30, 60)), None);
    assert_eq!(system_cpu((10, 60), (6, 70)), None);
    assert_eq!(system_cpu((50, 60), (90, 85)), None);
}
