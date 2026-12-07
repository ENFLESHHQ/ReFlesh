mod app;

use std::path::PathBuf;
use std::process::ExitCode;

use reflesh_session::Session;
use reflesh_ui::resolve_output;

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let args = Args::parse()
        .map_err(|message| std::io::Error::new(std::io::ErrorKind::InvalidInput, message))?;
    let displays = display_info::DisplayInfo::all().ok();
    if args.list_monitors {
        list_monitors(displays.as_deref());
        return Ok(());
    }
    let project = args.project.as_deref().ok_or("--project est obligatoire")?;
    let decision = resolve_output(args.output_monitor, displays.as_ref().map(Vec::len));
    if let Some(warning) = &decision.warning {
        eprintln!("{warning}");
    }
    let session = Session::open(project)?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ReFlesh — Régie")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ReFlesh",
        options,
        Box::new(move |_cc| Ok(Box::new(app::ReFleshApp::new(session, decision)))),
    )?;
    Ok(())
}

fn list_monitors(displays: Option<&[display_info::DisplayInfo]>) {
    let Some(displays) = displays.filter(|list| !list.is_empty()) else {
        println!("aucun écran détecté");
        return;
    };
    for (index, display) in displays.iter().enumerate() {
        let primary = if display.is_primary {
            " (principal)"
        } else {
            ""
        };
        println!(
            "{index}: {}x{}{primary}  {}",
            display.width, display.height, display.friendly_name
        );
    }
}

struct Args {
    project: Option<PathBuf>,
    output_monitor: Option<usize>,
    list_monitors: bool,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = std::env::args().skip(1);
        let mut project = None;
        let mut output_monitor = None;
        let mut list_monitors = false;
        while let Some(arg) = args.next() {
            match arg.as_str() {
                "--project" => {
                    project = Some(PathBuf::from(
                        args.next().ok_or("--project attend un chemin")?,
                    ));
                }
                "--output-monitor" => {
                    output_monitor = Some(
                        args.next()
                            .ok_or("--output-monitor attend un index")?
                            .parse()
                            .map_err(|_| "index de moniteur invalide")?,
                    );
                }
                "--list-monitors" => list_monitors = true,
                other => return Err(format!("argument inconnu: {other}")),
            }
        }
        Ok(Self {
            project,
            output_monitor,
            list_monitors,
        })
    }
}
