use context_slice::extractor::{Language, Symbol, SymbolKind};
use context_slice::formatter::{format_slice_result, OutputFormat};
use context_slice::slicer::{SliceResult, SliceStats, SlicedSymbol};
use std::collections::HashMap;

#[test]
fn test_markdown_formatter() {
    let sym = Symbol {
        id: "main.rs::run".to_string(),
        name: "run".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/main.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 3,
        signature: "fn run()".to_string(),
        body: "fn run() { println!(\"go\"); }".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sliced = SlicedSymbol {
        symbol: sym,
        depth: 0,
        is_focus: true,
        is_stubbed: false,
        formatted_code: "fn run() { println!(\"go\"); }".to_string(),
    };

    let mut map = HashMap::new();
    map.insert("src/main.rs".to_string(), vec![sliced.clone()]);

    let res = SliceResult {
        focus_symbol_names: vec!["run".to_string()],
        symbols: vec![sliced],
        file_order: vec!["src/main.rs".to_string()],
        symbols_by_file: map,
        stats: SliceStats {
            total_repo_symbols: 5,
            sliced_symbols_count: 1,
            focus_symbols_count: 1,
            stubbed_symbols_count: 0,
            files_count: 1,
            raw_characters: 100,
            sliced_characters: 29,
            estimated_raw_tokens: 25,
            estimated_sliced_tokens: 8,
            tokens_saved: 17,
            reduction_percentage: 68.0,
        },
    };

    let md = format_slice_result(&res, OutputFormat::Markdown);
    assert!(md.contains("# Code Context Slice"));
    assert!(md.contains("`run`"));
    assert!(md.contains("File: `src/main.rs` (rust)"));
    assert!(md.contains("```rust"));
    assert!(md.contains("[FOCUS]"));

    let json = format_slice_result(&res, OutputFormat::Json);
    let parsed: serde_json::Value = serde_json::from_str(&json).expect("Must be valid JSON");
    assert_eq!(parsed["stats"]["tokens_saved"], 17);

    let raw = format_slice_result(&res, OutputFormat::Raw);
    assert!(raw.contains("File: src/main.rs"));

    let mermaid = format_slice_result(&res, OutputFormat::Mermaid);
    assert!(mermaid.contains("```mermaid"));
    assert!(mermaid.contains("graph TD"));
}
