//! FantasyGenerator — Hubert's own fantasy map app (pure Rust + egui).
//!
//! Groundwork stage: `.map` parser, geometry reconstruction, headless
//! check/render CLI, and a minimal egui shell. UI/UX design is pending
//! Hubert's answers to the design questions; do not treat the shell
//! layout as final.

mod app;
mod labels;
mod map;
mod render;

use std::path::PathBuf;
use std::process::ExitCode;

fn print_usage() {
    eprintln!("Usage:");
    eprintln!("  fantasy-generator [file.map]                 open the app (optionally with a map)");
    eprintln!("  fantasy-generator --check <file.map>         parse and print a summary");
    eprintln!("  fantasy-generator --render <file.map> <out.png>  render a PNG headlessly");
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(|s| s.as_str()) {
        Some("--check") => {
            let Some(path) = args.get(1) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            match map::MapData::load(&PathBuf::from(path)) {
                Ok(map) => {
                    print!("{}", map.summary());
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--render") => {
            let (Some(path), Some(out)) = (args.get(1), args.get(2)) else {
                print_usage();
                return ExitCode::FAILURE;
            };
            match map::MapData::load(&PathBuf::from(path))
                .map_err(|e| e.to_string())
                .and_then(|m| {
                    render::render_png(&m, render::Layers::default(), 0.75, &PathBuf::from(out))
                        .map_err(|e| e.to_string())
                }) {
                Ok(()) => {
                    println!("wrote {out}");
                    ExitCode::SUCCESS
                }
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
        Some("--help" | "-h") => {
            print_usage();
            ExitCode::SUCCESS
        }
        _ => {
            let initial = args.first().map(PathBuf::from);
            let options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([1100.0, 800.0])
                    .with_title("FantasyGenerator"),
                ..Default::default()
            };
            match eframe::run_native(
                "FantasyGenerator",
                options,
                Box::new(move |_cc| Ok(Box::new(app::App::new(initial)))),
            ) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    eprintln!("error: {e}");
                    ExitCode::FAILURE
                }
            }
        }
    }
}
