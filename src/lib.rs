//! context-slice: Call-graph & symbol dependency slicer for feeding exact minimal context to LLMs.

pub mod extractor;
pub mod lang;
pub mod graph;

pub use extractor::{Language, Symbol, SymbolKind};
pub use graph::{DependencyEdge, DependencyKind, SymbolGraph};

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NAME: &str = env!("CARGO_PKG_NAME");
