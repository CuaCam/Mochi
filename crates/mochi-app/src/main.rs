//! Mochi desktop companion: entry point and command line.

mod app;
mod bench;
mod plugins;
mod present;
mod runner;
mod text;

use mochi_core::config::Config;
use mochi_core::paths::AppPaths;

const HELP: &str = "\
mochi - a lightweight desktop companion

USAGE:
    mochi [OPTIONS]
    mochi remind <minutes> <text...>   Add a reminder (picked up by the running app)
    mochi plugin list|allow <id> [--yes]|revoke <id>   Manage plugins
    mochi paths                        Print where configuration and data live
    mochi capabilities                 Print what this desktop supports

OPTIONS:
    --count <N>         Show N companions at once (uses presets)
    --activity <0..1>   Override the activity level for this run
    --exit-after <SEC>  Quit after SEC seconds
    --bench <SEC>       Run SEC seconds and print CPU/RAM/FPS statistics
    --screenshot <PNG>  Save the first companion's frame after 2 s (testing)
    --reset-settings    Reset settings to defaults and exit
    --version, --help
";

#[derive(Debug, Default, Clone)]
pub struct Cli {
    pub count: Option<usize>,
    pub activity: Option<f32>,
    pub exit_after: Option<f32>,
    pub bench: Option<f32>,
    pub screenshot: Option<std::path::PathBuf>,
}

fn parse_args(args: &[String]) -> Result<Cli, String> {
    let mut cli = Cli::default();
    let mut it = args.iter();
    let num = |v: Option<&String>, name: &str| -> Result<f32, String> {
        v.ok_or(format!("{name} needs a value"))?.parse::<f32>().map_err(|_| format!("{name}: not a number"))
    };
    while let Some(a) = it.next() {
        match a.as_str() {
            "--count" => cli.count = Some(num(it.next(), "--count")?.clamp(1.0, 8.0) as usize),
            "--activity" => cli.activity = Some(num(it.next(), "--activity")?.clamp(0.0, 1.0)),
            "--exit-after" => cli.exit_after = Some(num(it.next(), "--exit-after")?.max(0.5)),
            "--bench" => cli.bench = Some(num(it.next(), "--bench")?.max(1.0)),
            "--screenshot" => cli.screenshot = Some(it.next().ok_or("--screenshot needs a path")?.into()),
            other => return Err(format!("unknown option {other:?} (see --help)")),
        }
    }
    Ok(cli)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let paths = AppPaths::discover();

    match args.first().map(String::as_str) {
        Some("--help" | "-h") => return print!("{HELP}"),
        Some("--version" | "-V") => return println!("mochi {}", env!("CARGO_PKG_VERSION")),
        Some("paths") => {
            println!("config: {}\ndata:   {}", paths.config_dir.display(), paths.data_dir.display());
            return;
        }
        Some("capabilities") => return app::print_capabilities(),
        Some("plugin") => return plugins::cli(&paths, &args[1..]),
        Some("remind") => return app::cli_remind(&paths, &args[1..]),
        Some("--reset-settings") => {
            let mut cfg = Config::default();
            cfg.reset();
            match cfg.save(&paths.config_file()) {
                Ok(()) => println!("settings reset: {}", paths.config_file().display()),
                Err(e) => eprintln!("could not reset settings: {e}"),
            }
            return;
        }
        _ => {}
    }
    match parse_args(&args) {
        Ok(cli) => {
            if let Err(e) = app::run(paths, cli) {
                eprintln!("mochi: {e}");
                std::process::exit(1);
            }
        }
        Err(e) => {
            eprintln!("mochi: {e}");
            std::process::exit(2);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a(s: &[&str]) -> Vec<String> {
        s.iter().map(|x| x.to_string()).collect()
    }

    #[test]
    fn parses_options() {
        let c = parse_args(&a(&["--count", "3", "--activity", "2", "--bench", "10"])).unwrap();
        assert_eq!(c.count, Some(3));
        assert_eq!(c.activity, Some(1.0));
        assert_eq!(c.bench, Some(10.0));
    }

    #[test]
    fn rejects_bad_input() {
        assert!(parse_args(&a(&["--nope"])).is_err());
        assert!(parse_args(&a(&["--count"])).is_err());
        assert!(parse_args(&a(&["--count", "x"])).is_err());
    }
}
