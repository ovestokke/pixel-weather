#[cfg(target_os = "linux")]
mod linux;
#[cfg(target_os = "linux")]
mod met;
#[cfg(target_os = "linux")]
mod options;

#[cfg(target_os = "linux")]
fn main() -> std::process::ExitCode {
    use std::process::ExitCode;

    const USAGE: &str = "Usage: pixel-weather SOCKET_PATH MOTIF [--lat LAT --lon LON] [--status] [--place-label LABEL] [--hud-locale en|nb] [--temp-unit c|k] [--offline | --fixture | --met-user-agent UA]";
    let mut args = std::env::args_os().skip(1);
    let (path, motif) = (args.next(), args.next());
    if motif.is_none()
        && path
            .as_deref()
            .is_some_and(|arg| arg == "--help" || arg == "-h")
    {
        println!("{USAGE}");
        return ExitCode::SUCCESS;
    }
    if motif.is_none()
        && path
            .as_deref()
            .is_some_and(|arg| arg == "--version" || arg == "-V")
    {
        println!("pixel-weather {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    let (Some(path), Some(motif)) = (path, motif) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let Some(kind) = motif.to_str().and_then(pixel_weather::MotifKind::parse) else {
        eprintln!("Unknown motif: {}", motif.to_string_lossy());
        return ExitCode::from(2);
    };
    let Some(scene) = kind.build() else {
        eprintln!("Motif {} has not been ported yet.", kind.as_str());
        return ExitCode::from(2);
    };
    let options = match options::Options::parse(args) {
        Ok(options) => options,
        Err(err) => {
            eprintln!("pixel-weather: {err}");
            return ExitCode::from(2);
        }
    };
    match linux::serve(std::path::Path::new(&path), scene, options) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("pixel-weather: {err}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(not(target_os = "linux"))]
fn main() {
    eprintln!("The pixel-stream adapter requires Linux; the renderer is platform-independent.");
    std::process::exit(1);
}
