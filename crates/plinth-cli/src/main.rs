//! `plinth-cli`：Plinth 工作区无 GUI 命令行入口。

mod commands;
mod identity;
mod outline;

use std::io::Write;
use std::process::ExitCode;

use plinth_config::Json;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let wants_json = args.iter().any(|arg| arg == "--json");

    match commands::run(&args) {
        Ok(output) => {
            if !output.is_empty() {
                let _ = std::io::stdout().write_all(output.as_bytes());
            }
            ExitCode::from(commands::ExitCode::Ok as u8)
        }
        Err(err) => {
            if wants_json {
                let mut fields = vec![
                    ("code", Json::String(err.code.to_owned())),
                    ("message", Json::String(err.message)),
                ];
                if let Some(hint) = err.hint {
                    fields.push(("hint", Json::String(hint.to_owned())));
                }
                let _ = writeln!(std::io::stderr(), "{}", Json::object(fields).write(0));
            } else {
                let _ = writeln!(std::io::stderr(), "error[{}]: {}", err.code, err.message);
                if let Some(hint) = err.hint {
                    let _ = writeln!(std::io::stderr(), "hint: {hint}");
                }
            }
            ExitCode::from(err.exit as u8)
        }
    }
}
