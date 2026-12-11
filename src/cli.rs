use clap::{Args, Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(name = "ferrum", version, about = "QML shell runtime with hot reload")]
pub struct Cli {
    #[command(subcommand)]
    pub command: Command,
}

#[derive(Subcommand)]
pub enum Command {
    Run(RunArgs),
    Check(CheckArgs),
}

#[derive(Args)]
pub struct RunArgs {
    #[arg(env = "FERRUM_DIR")]
    pub dir: Option<PathBuf>,

    #[arg(long, default_value = "shell.qml", value_name = "FILE")]
    pub entry: PathBuf,

    #[arg(long)]
    pub cold: bool,

    #[arg(long, default_value_t = 120, value_name = "MS")]
    pub settle: u64,

    #[arg(long)]
    pub trace: bool,

    #[arg(long)]
    pub no_layers: bool,

    #[arg(long = "import", value_name = "DIR")]
    pub imports: Vec<PathBuf>,

    #[arg(long, value_name = "FILE", env = "FERRUM_CONFIG")]
    pub config: Option<PathBuf>,
}

#[derive(Args)]
pub struct CheckArgs {
    #[arg(env = "FERRUM_DIR")]
    pub dir: Option<PathBuf>,

    #[arg(long, default_value = "shell.qml", value_name = "FILE")]
    pub entry: PathBuf,

    #[arg(long, value_name = "FILE", env = "FERRUM_CONFIG")]
    pub config: Option<PathBuf>,
}
