use clap::Parser;
use std::path::PathBuf;
use crate::formatter::OutputFormat;

#[derive(Parser, Debug)]
#[command(
    name = "context-slice",
    author = "Raihan <raihan@users.noreply.github.com>",
    version,
    about = "Call-graph & symbol dependency slicer for feeding exact minimal context to LLMs",
    long_about = "Analyzes source code across Rust, Go, Python, and JavaScript/TypeScript,\n\
                  builds a symbol dependency call-graph, and slices only transitively reachable\n\
                  symbols around focus functions with interface stubbing for maximum token efficiency."
)]
pub struct Cli {
    /// Target symbol(s) to slice around (e.g. function name, struct name)
    #[arg(short = 's', long = "symbol", required = true, num_args = 1..)]
    pub symbols: Vec<String>,

    /// Maximum dependency traversal depth (0 = focus symbol only, 1 = direct deps, etc.)
    #[arg(short = 'd', long = "depth")]
    pub depth: Option<usize>,

    /// Prune dependency function bodies to signatures (default: true)
    #[arg(long = "stub-bodies", default_value_t = true, action = clap::ArgAction::Set)]
    pub stub_bodies: bool,

    /// Disable body stubbing (retains all transitive implementation bodies)
    #[arg(long = "no-stub-bodies", action = clap::ArgAction::SetTrue)]
    pub no_stub_bodies: bool,

    /// Output format
    #[arg(short = 'f', long = "format", value_enum, default_value = "markdown")]
    pub format: OutputFormat,

    /// Print token reduction metrics and slicing statistics to stderr
    #[arg(long = "stats", default_value_t = false)]
    pub stats: bool,

    /// Write output to file instead of stdout
    #[arg(short = 'o', long = "output")]
    pub output: Option<PathBuf>,

    /// Omit import statements from context blocks
    #[arg(long = "no-imports", default_value_t = false)]
    pub no_imports: bool,

    /// Generate Mermaid call-graph diagram
    #[arg(long = "visualize", default_value_t = false)]
    pub visualize: bool,

    /// Paths to files or directories to index (defaults to current directory ".")
    #[arg(default_value = ".")]
    pub paths: Vec<PathBuf>,
}
