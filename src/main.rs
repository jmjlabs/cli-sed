use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::process::ExitCode;

use clap::Parser;
use cli_sed::{parse_script, run_sed};

#[derive(Parser, Debug)]
#[command(name = "cli-sed", version, about = "Stream editor for filtering and transforming text")]
struct Cli {
    /// Suppress automatic printing of pattern space
    #[arg(short = 'n', long = "quiet")]
    quiet: bool,

    /// Edit script (e.g. 's/old/new/g', '2,4p', '/^#/d')
    script: String,

    /// Input files (reads stdin when omitted or '-')
    files: Vec<String>,
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    let cmd = match parse_script(&cli.script) {
        Ok(c) => c,
        Err(msg) => {
            eprintln!("cli-sed: {msg}");
            return ExitCode::FAILURE;
        }
    };

    let inputs = if cli.files.is_empty() { vec!["-".to_string()] } else { cli.files };
    let stdout = io::stdout();
    let mut writer = BufWriter::new(stdout.lock());
    let mut had_error = false;

    for path in &inputs {
        let res = if path == "-" {
            let stdin = io::stdin();
            run_sed(stdin.lock(), &mut writer, &cmd, cli.quiet)
        } else {
            File::open(path).and_then(|f| run_sed(BufReader::new(f), &mut writer, &cmd, cli.quiet))
        };
        if let Err(err) = res {
            if err.kind() == io::ErrorKind::BrokenPipe {
                return ExitCode::SUCCESS;
            }
            eprintln!("cli-sed: {path}: {err}");
            had_error = true;
        }
    }

    let _ = writer.flush();
    if had_error { ExitCode::FAILURE } else { ExitCode::SUCCESS }
}
