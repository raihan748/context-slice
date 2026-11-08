//! context-slice: Call-graph & symbol dependency slicer for feeding exact minimal context to LLMs.

pub mod cli;
pub mod extractor;
pub mod formatter;
pub mod graph;
pub mod lang;
pub mod slicer;
pub mod stubber;

pub use extractor::{Language, Symbol, SymbolKind};
pub use formatter::{format_slice_result, OutputFormat};
pub use graph::{DependencyEdge, DependencyKind, SymbolGraph};
pub use slicer::{slice_graph, SliceOptions, SliceResult, SliceStats, SlicedSymbol};
pub use stubber::stub_symbol_body;

pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const NAME: &str = env!("CARGO_PKG_NAME");
