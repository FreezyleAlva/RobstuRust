#[cfg(windows)]
mod win;

use robsturust::{
    cli::{Action, Options},
    plan, AppResult,
};
use std::{env, process::ExitCode};

fn run() -> AppResult<()> {
    let mut args: Vec<_> = env::args_os().skip(1).collect();
    if args.first().is_some_and(|a| a == "glb") {
        let (input, out) = robsturust::cli::glb_paths(args.into_iter().skip(1))?;
        let bytes = robsturust::glb::pack(&input, &out)?;
        println!(
            "{}  |  {:.2} MiB",
            out.display(),
            robsturust::metrics::mib(bytes)
        );
        return Ok(());
    }
    if args.is_empty() && std::io::IsTerminal::is_terminal(&std::io::stdin()) {
        println!("RobstuRust   /   Add-on eksternal untuk Roblox Studio   /   Windows x64\n");
        println!("  1   Boost        Kelola editor yang diminimalkan selama 30 menit");
        println!("  2   Normal       Buka Studio atau gunakan sesi yang sudah ada");
        println!("  3   Uji A/B      Ukur dua fase dengan plugin dan grafis sama");
        println!("  4   Rekam        Buat grafik RAM dan CPU, termasuk proses Play Test");
        println!("  5   Diagnosis    Lihat versi, proses dan RAM");
        println!("  6   Panduan      Semua perintah dan ekspor 3D");
        println!("\nMinimalkan editor yang tidak digunakan. Biarkan server dan klien tes terlihat.\nPilih nomor. Enter untuk Normal, q untuk keluar.");
        let mut s = String::new();
        if std::io::stdin()
            .read_line(&mut s)
            .map_err(|e| e.to_string())?
            == 0
        {
            return Ok(());
        }
        let action = match s.trim() {
            "1" => "boost",
            "2" | "" => "normal",
            "3" => "bench",
            "4" => "trace",
            "5" => "doctor",
            "6" => "help",
            "q" | "Q" => return Ok(()),
            _ => return Err("Pilih 1 sampai 6.".into()),
        };
        args.push(action.into());
        if action == "trace" || action == "bench" {
            let ext = if action == "bench" { "json" } else { "html" };
            let t = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_err(|e| e.to_string())?
                .as_secs();
            args.push("--out".into());
            args.push(format!("RobstuRust-{t}.{ext}").into());
        }
    }
    let options = Options::parse(args)?;
    match options.action {
        Action::Help => {
            print!("{}", include_str!("help.txt"));
            return Ok(());
        }
        Action::Version => {
            println!("{}", env!("CARGO_PKG_VERSION"));
            return Ok(());
        }
        _ => {}
    }
    let place = options
        .place
        .as_deref()
        .map(plan::local_place)
        .transpose()?;
    if options.dry_run {
        println!("{}  {:?}", plan::EXE, plan::arguments(place.as_deref()));
        return Ok(());
    }
    #[cfg(windows)]
    {
        win::run(&options, place.as_deref())
    }
    #[cfg(not(windows))]
    {
        Err("Menjalankan Studio memerlukan Windows x64.".into())
    }
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("RobstuRust | {e}");
            ExitCode::FAILURE
        }
    }
}
