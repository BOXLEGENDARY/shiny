use std::path::PathBuf;

/// Decompiling recurses with the nesting of the code, deeper than the default
/// thread stacks (2 MiB, and 1 MiB for the main thread on Windows) allow for.
pub const STACK_SIZE: usize = 64 * 1024 * 1024;

mod decompile;
pub use decompile::*;
mod serve;
pub use serve::*;

#[derive(Debug)]
pub enum Commands {
    Decompile { input: PathBuf, output: PathBuf, encode_key: u8 },
    Serve { port: u16, luau: bool },
}

#[derive(Debug)]
pub struct Cli { pub command: Commands }

impl Cli {
    pub fn parse() -> Result<Self, String> {
        let mut args = std::env::args().skip(1);
        let Some(command) = args.next() else { return Err(Self::usage()); };
        let rest = args.collect::<Vec<_>>();
        match command.as_str() {
            "decompile" => {
                let mut input = None;
                let mut output = None;
                let mut encode_key = default_encode_key();
                let mut i = 0;
                while i < rest.len() {
                    let arg = rest[i].as_str();
                    if arg == "-h" || arg == "--help" { return Err(Self::decompile_usage()); }
                    let value = rest.get(i + 1).ok_or_else(|| format!("missing value for {arg}"))?;
                    match arg {
                        "-i" | "--input" => input = Some(PathBuf::from(value)),
                        "-o" | "--output" => output = Some(PathBuf::from(value)),
                        "-e" | "--encode-key" => encode_key = value.parse().map_err(|_| format!("invalid encode key: {value}"))?,
                        _ => return Err(format!("unknown decompile option: {arg}\n{}", Self::decompile_usage())),
                    }
                    i += 2;
                }
                Ok(Self { command: Commands::Decompile {
                    input: input.ok_or_else(|| format!("missing --input\n{}", Self::decompile_usage()))?,
                    output: output.ok_or_else(|| format!("missing --output\n{}", Self::decompile_usage()))?,
                    encode_key,
                }})
            }
            "serve" => {
                let mut port = 3000u16;
                let mut luau = true;
                let mut i = 0;
                while i < rest.len() {
                    let arg = rest[i].as_str();
                    match arg {
                        "-h" | "--help" => return Err(Self::serve_usage()),
                        "--no-luau" => { luau = false; i += 1; },
                        "-p" | "--port" => {
                            let value = rest.get(i + 1).ok_or_else(|| format!("missing value for {arg}"))?;
                            port = value.parse().map_err(|_| format!("invalid port: {value}"))?;
                            i += 2;
                        }
                        _ => return Err(format!("unknown serve option: {arg}\n{}", Self::serve_usage())),
                    }
                }
                Ok(Self { command: Commands::Serve { port, luau } })
            }
            "-h" | "--help" | "help" => Err(Self::usage()),
            "--version" | "-V" => Err(format!("medal {}", env!("CARGO_PKG_VERSION"))),
            _ => Err(format!("unknown command: {command}\n{}", Self::usage())),
        }
    }

    fn usage() -> String {
        "Usage: medal <COMMAND>\n\nCommands:\n  decompile  Decompile raw or base64 Luau bytecode\n  serve      Start the local HTTP decompilation server\n  help       Print this message\n\nOptions:\n  -h, --help     Print help\n  -V, --version  Print version".to_owned()
    }
    fn decompile_usage() -> String {
        "Usage: medal decompile --input <PATH> --output <PATH> [--encode-key <KEY>]\n\nOptions:\n  -i, --input <PATH>       Input bytecode file\n  -o, --output <PATH>      Output source file\n  -e, --encode-key <KEY>   Luau bytecode encode key (default: 203)".to_owned()
    }
    fn serve_usage() -> String {
        "Usage: medal serve [--port <PORT>] [--no-luau]\n\nOptions:\n  -p, --port <PORT>  Listen port (default: 3000)\n      --no-luau      Disable the Luau decompile route".to_owned()
    }
}

pub const fn default_encode_key() -> u8 { 203 }
