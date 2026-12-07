mod app;

use std::path::PathBuf;
use std::process::ExitCode;

use reflesh_session::Session;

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
    let session = Session::open(&args.project)?;
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("ReFlesh — Régie")
            .with_inner_size([1280.0, 800.0]),
        ..Default::default()
    };
    eframe::run_native(
        "ReFlesh",
        options,
        Box::new(move |_cc| Ok(Box::new(app::ReFleshApp::new(session, args.output_monitor)))),
    )?;
    Ok(())
}

struct Args {
    project: PathBuf,
    output_monitor: Option<usize>,
}

impl Args {
    fn parse() -> Result<Self, String> {
        let mut args = std::env::args().skip(1);
        let mut project = None;
        let mut output_monitor = None;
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
                other => return Err(format!("argument inconnu: {other}")),
            }
        }
        Ok(Self {
            project: project.ok_or("--project est obligatoire")?,
            output_monitor,
        })
    }
}
