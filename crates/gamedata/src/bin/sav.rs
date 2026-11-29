use std::process::ExitCode;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let cwd = std::env::current_dir().unwrap_or_default();
    let output = gamedata::cli::run(&args, &cwd);
    print!("{}", output.out);
    eprint!("{}", output.err);
    ExitCode::from(output.code.clamp(0, 255) as u8)
}
