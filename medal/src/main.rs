use crate::commands::{Cli, Commands, STACK_SIZE, decompile, serve};

mod commands;

fn main() {
    let cli = match Cli::parse() {
        Ok(cli) => cli,
        // help and version were asked for, anything else is a mistake
        Err(message) if message.starts_with("Usage:") || message.starts_with("medal ") => {
            println!("{message}");
            return;
        }
        Err(message) => {
            eprintln!("{message}");
            std::process::exit(2);
        }
    };
    let result = match cli.command {
        Commands::Decompile { input, output, encode_key } => std::thread::Builder::new()
            .stack_size(STACK_SIZE)
            .spawn(move || decompile(&input, &output, encode_key))
            .and_then(|thread| {
                thread
                    .join()
                    .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
            }),
        Commands::Serve { port, luau } => serve(port, luau),
    };
    if let Err(error) = result {
        eprintln!("error: {error}");
        std::process::exit(1);
    }
}
