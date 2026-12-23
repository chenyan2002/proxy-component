use clap::{Parser, ValueEnum};

mod codegen;
mod compose;
mod instrument;
mod project;
mod proxy_wit;
mod traits;
mod wit_util;

#[cfg(feature = "run")]
mod run;

#[cfg(test)]
mod tests {
    mod codegen;
}

#[derive(Parser)]
#[command(version, about)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}
#[derive(ValueEnum, Clone)]
pub enum Mode {
    Record,
    Replay,
    Fuzz,
    Dialog,
}

#[derive(Parser)]
enum Commands {
    /// Instrument a component with proxying capabilities.
    Instrument(instrument::InstrumentArgs),
    #[cfg(feature = "run")]
    /// Run a proxied component.
    Run(run::RunArgs),
}

fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    match cli.command {
        Commands::Instrument(args) => instrument::run(args),
        #[cfg(feature = "run")]
        Commands::Run(args) => run::run(args),
    }
}

impl Mode {
    /// Whether the generated components play the host, by mocks of its resources, rather than
    /// forward to it. The match lists every mode, so that a new mode has to choose.
    pub fn mocks_host(&self) -> bool {
        match self {
            Mode::Replay | Mode::Fuzz | Mode::Dialog => true,
            Mode::Record => false,
        }
    }
    /// Whether the imports component holds the runtime (see docs/p3-thin-abi.md), which records
    /// or replays the trace.
    pub fn has_runtime(&self) -> bool {
        match self {
            Mode::Record | Mode::Replay => true,
            Mode::Fuzz | Mode::Dialog => false,
        }
    }
    /// The snapshot directory of the mode's generated sources.
    #[cfg(test)]
    fn to_str(&self) -> &str {
        match self {
            Mode::Record => "record",
            Mode::Replay => "replay",
            Mode::Fuzz => "fuzz",
            Mode::Dialog => "dialog",
        }
    }
}
