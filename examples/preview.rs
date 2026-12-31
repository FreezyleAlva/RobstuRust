//! Run with cargo run --example preview to inspect the offline UI with synthetic data.
use robsturust::trace::{Frame, Point, Trace};
fn main() {
    let frames = (0..=120)
        .map(|i| {
            let x = i as f64;
            let play = (20..53).contains(&i) || (69..105).contains(&i);
            let extra = if play { 520.0 } else { 0.0 };
            let mut processes = vec![Point {
                id: 1,
                resident: Some(900.0 + x + extra),
                ram: 1230.0 + x * 1.1 + extra + 20.0 * (x / 3.0).sin(),
                private: 1470.0 + x * 1.7 + extra + 30.0 * (x / 3.0).sin(),
                cpu: Some(if play { 22.1 } else { 3.4 }),
                focused: true,
            }];
            if (21..105).contains(&i) {
                processes.push(Point {
                    id: 2,
                    resident: Some(620.0 + x),
                    ram: 950.0 + 5.0 * x,
                    private: 1070.0 + 4.0 * x + 30.0 * (x / 6.0).cos(),
                    cpu: Some(4.8),
                    focused: false,
                });
            }
            let free = 6100.0 - processes.iter().map(|p| p.ram).sum::<f64>();
            Frame {
                t: x,
                system_cpu: Some(if play { 43.0 } else { 23.0 }),
                free,
                missed: 0,
                processes,
            }
        })
        .collect();
    let trace = Trace {
        logical_cpus: 8,
        total_mib: 8192.0,
        frames,
    };
    let html = trace
        .html()
        .unwrap()
        .replace("LAPORAN LOKAL", "CONTOH DATA SIMULASI")
        .replace("Kinerja Roblox Studio", "Simulasi kinerja Roblox Studio");
    std::fs::write("examples/preview.html", html).unwrap();
}
