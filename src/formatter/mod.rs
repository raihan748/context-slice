use std::fmt::Write as _;
use clap::ValueEnum;
use serde::{Deserialize, Serialize};

use crate::graph::SymbolGraph;
use crate::slicer::SliceResult;

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OutputFormat {
    Markdown,
    Json,
    Raw,
    Mermaid,
}

pub fn format_slice_result(result: &SliceResult, format: OutputFormat) -> String {
    match format {
        OutputFormat::Markdown => format_markdown(result),
        OutputFormat::Json => serde_json::to_string_pretty(result).unwrap_or_else(|_| "{}".to_string()),
        OutputFormat::Raw => format_raw(result),
        OutputFormat::Mermaid => format_mermaid_from_slice(result),
    }
}

pub fn format_markdown(result: &SliceResult) -> String {
    let mut out = String::new();
    let focus_str = if result.focus_symbol_names.is_empty() {
        "None".to_string()
    } else {
        result.focus_symbol_names.iter().map(|s| format!("`{}`", s)).collect::<Vec<_>>().join(", ")
    };

    let _ = writeln!(out, "# Code Context Slice");
    let _ = writeln!(out, "> Minimal LLM prompt context extracted via symbol dependency graph.\n");
    let _ = writeln!(out, "### Slicing Summary");
    let _ = writeln!(out, "- **Focus Symbols**: {}", focus_str);
    let _ = writeln!(out, "- **Files Included**: {}", result.stats.files_count);
    let _ = writeln!(out, "- **Symbols Sliced**: {} ({} focus, {} dependencies)", 
        result.stats.sliced_symbols_count, 
        result.stats.focus_symbols_count,
        result.stats.sliced_symbols_count.saturating_sub(result.stats.focus_symbols_count)
    );
    let _ = writeln!(out, "- **Stubbed Bodies**: {}", result.stats.stubbed_symbols_count);
    let _ = writeln!(out, "- **Token Savings**: ~{} tokens saved ({:.1}% reduction)\n", 
        result.stats.tokens_saved, 
        result.stats.reduction_percentage
    );

    for file_path in &result.file_order {
        if let Some(symbols) = result.symbols_by_file.get(file_path) {
            if symbols.is_empty() {
                continue;
            }
            let lang = symbols[0].symbol.language;
            let fence = lang.markdown_fence();
            let comment_pfx = lang.comment_prefix();

            let _ = writeln!(out, "## File: `{}` ({})\n", file_path, lang.name());
            let _ = writeln!(out, "```{}", fence);

            for (idx, item) in symbols.iter().enumerate() {
                if idx > 0 {
                    let _ = writeln!(out);
                }

                let tag = if item.is_focus {
                    "[FOCUS]"
                } else if item.is_stubbed {
                    "[DEPENDENCY: STUBBED]"
                } else {
                    "[DEPENDENCY: FULL]"
                };

                let _ = writeln!(
                    out,
                    "{} L{}-L{} ({}: {}) {}",
                    comment_pfx,
                    item.symbol.line_start,
                    item.symbol.line_end,
                    item.symbol.kind.as_str(),
                    item.symbol.name,
                    tag
                );

                if let Some(ref doc) = item.symbol.doc_comment {
                    let _ = writeln!(out, "{}", doc);
                }

                let _ = writeln!(out, "{}", item.formatted_code);
            }

            let _ = writeln!(out, "```\n");
        }
    }

    out
}

pub fn format_raw(result: &SliceResult) -> String {
    let mut out = String::new();

    for file_path in &result.file_order {
        if let Some(symbols) = result.symbols_by_file.get(file_path) {
            let _ = writeln!(out, "// ================================================================");
            let _ = writeln!(out, "// File: {}", file_path);
            let _ = writeln!(out, "// ================================================================");

            for item in symbols {
                let _ = writeln!(out, "\n{}", item.formatted_code);
            }
            let _ = writeln!(out);
        }
    }

    out
}

pub fn format_mermaid_from_slice(result: &SliceResult) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "```mermaid");
    let _ = writeln!(out, "graph TD");

    for s in &result.symbols {
        let clean_id = sanitize_mermaid_id(&s.symbol.id);
        let label = format!("{}\\n({})", s.symbol.name, s.symbol.kind.as_str());
        if s.is_focus {
            let _ = writeln!(out, "    {}[[\"★ {}\"]]:::focus", clean_id, label);
        } else if s.is_stubbed {
            let _ = writeln!(out, "    {}[\"⚡ {}\"]:::stubbed", clean_id, label);
        } else {
            let _ = writeln!(out, "    {}[\"{}\"]", clean_id, label);
        }
    }

    let _ = writeln!(out, "    classDef focus fill:#22c55e,stroke:#15803d,stroke-width:2px,color:#ffffff;");
    let _ = writeln!(out, "    classDef stubbed fill:#3b82f6,stroke:#1d4ed8,stroke-width:1px,color:#ffffff,stroke-dasharray: 5 5;");
    let _ = writeln!(out, "```");
    out
}

pub fn generate_graph_mermaid(graph: &SymbolGraph, root_symbols: &[String]) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "```mermaid");
    let _ = writeln!(out, "graph TD");

    let roots: Vec<String> = if root_symbols.is_empty() {
        graph.symbols.keys().cloned().collect()
    } else {
        root_symbols.iter().flat_map(|r| graph.find_symbols_by_name(r)).collect()
    };

    for id in &roots {
        if let Some(sym) = graph.symbols.get(id) {
            let clean_from = sanitize_mermaid_id(id);
            let _ = writeln!(out, "    {}[[\"{}\"]]:::root", clean_from, sym.name);

            for edge in graph.dependencies_of(id) {
                let clean_to = sanitize_mermaid_id(&edge.to);
                let edge_label = edge.kind.as_str();
                let _ = writeln!(out, "    {} -->|{}| {}", clean_from, edge_label, clean_to);
            }
        }
    }

    let _ = writeln!(out, "    classDef root fill:#10b981,stroke:#047857,stroke-width:2px,color:#fff;");
    let _ = writeln!(out, "```");
    out
}

fn sanitize_mermaid_id(id: &str) -> String {
    id.chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect()
}
