use context_slice::extractor::{Language, Symbol, SymbolKind};
use context_slice::graph::SymbolGraph;
use context_slice::slicer::{slice_graph, SliceOptions};

fn build_test_graph() -> SymbolGraph {
    let mut graph = SymbolGraph::new();

    // A -> B -> C -> D
    let sym_a = Symbol {
        id: "src/app.rs::entrypoint".to_string(),
        name: "entrypoint".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/app.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 5,
        signature: "pub fn entrypoint()".to_string(),
        body: "pub fn entrypoint() {\n    helper_b();\n}".to_string(),
        parent: None,
        calls: vec!["helper_b".to_string()],
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sym_b = Symbol {
        id: "src/app.rs::helper_b".to_string(),
        name: "helper_b".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/app.rs".to_string(),
        language: Language::Rust,
        line_start: 7,
        line_end: 20,
        signature: "pub fn helper_b()".to_string(),
        body: "pub fn helper_b() {\n    let _x = 10;\n    let _y = 20;\n    let _z = _x + _y;\n    println!(\"debug: {}\", _z);\n    helper_c();\n}".to_string(),
        parent: None,
        calls: vec!["helper_c".to_string()],
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sym_c = Symbol {
        id: "src/lib.rs::helper_c".to_string(),
        name: "helper_c".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/lib.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 15,
        signature: "pub fn helper_c()".to_string(),
        body: "pub fn helper_c() {\n    let mut sum = 0;\n    for i in 0..100 {\n        sum += i;\n    }\n    println!(\"sum: {}\", sum);\n    leaf_d();\n}".to_string(),
        parent: None,
        calls: vec!["leaf_d".to_string()],
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sym_d = Symbol {
        id: "src/lib.rs::leaf_d".to_string(),
        name: "leaf_d".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/lib.rs".to_string(),
        language: Language::Rust,
        line_start: 17,
        line_end: 25,
        signature: "pub fn leaf_d()".to_string(),
        body: "pub fn leaf_d() {\n    println!(\"executing deep leaf node\");\n}".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sym_unrelated = Symbol {
        id: "src/unrelated.rs::unused".to_string(),
        name: "unused".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/unrelated.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 20,
        signature: "pub fn unused()".to_string(),
        body: "pub fn unused() {\n    // Large unused module\n    let data = [0u8; 1024];\n    println!(\"unused payload: {:?}\", data.len());\n}".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    graph.add_symbol(sym_a);
    graph.add_symbol(sym_b);
    graph.add_symbol(sym_c);
    graph.add_symbol(sym_d);
    graph.add_symbol(sym_unrelated);
    graph.resolve_dependencies();

    graph
}

#[test]
fn test_slicing_depth_0() {
    let graph = build_test_graph();
    let options = SliceOptions {
        targets: vec!["entrypoint".to_string()],
        max_depth: Some(0),
        stub_bodies: true,
        include_imports: false,
    };

    let res = slice_graph(&graph, &options);
    assert_eq!(res.symbols.len(), 1);
    assert_eq!(res.symbols[0].symbol.name, "entrypoint");
    assert!(res.symbols[0].is_focus);
    assert!(!res.symbols[0].is_stubbed);
}

#[test]
fn test_slicing_depth_1() {
    let graph = build_test_graph();
    let options = SliceOptions {
        targets: vec!["entrypoint".to_string()],
        max_depth: Some(1),
        stub_bodies: true,
        include_imports: false,
    };

    let res = slice_graph(&graph, &options);
    let names: Vec<&str> = res.symbols.iter().map(|s| s.symbol.name.as_str()).collect();
    assert_eq!(res.symbols.len(), 2);
    assert!(names.contains(&"entrypoint"));
    assert!(names.contains(&"helper_b"));
    assert!(!names.contains(&"helper_c"));
    assert!(!names.contains(&"unused"));

    let b = res.symbols.iter().find(|s| s.symbol.name == "helper_b").unwrap();
    assert!(b.is_stubbed);
    assert!(b.formatted_code.contains("// ... implementation elided ..."));
}

#[test]
fn test_slicing_unlimited_depth() {
    let graph = build_test_graph();
    let options = SliceOptions {
        targets: vec!["entrypoint".to_string()],
        max_depth: None,
        stub_bodies: true,
        include_imports: false,
    };

    let res = slice_graph(&graph, &options);
    let names: Vec<&str> = res.symbols.iter().map(|s| s.symbol.name.as_str()).collect();
    assert_eq!(res.symbols.len(), 4);
    assert!(names.contains(&"entrypoint"));
    assert!(names.contains(&"helper_b"));
    assert!(names.contains(&"helper_c"));
    assert!(names.contains(&"leaf_d"));
    assert!(!names.contains(&"unused"));

    assert!(res.stats.reduction_percentage > 0.0);
}

#[test]
fn test_slicing_cycle_termination() {
    let mut graph = SymbolGraph::new();

    let sym_1 = Symbol {
        id: "ping".to_string(),
        name: "ping".to_string(),
        kind: SymbolKind::Function,
        file_path: "loop.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 4,
        signature: "fn ping()".to_string(),
        body: "fn ping() { pong(); }".to_string(),
        parent: None,
        calls: vec!["pong".to_string()],
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sym_2 = Symbol {
        id: "pong".to_string(),
        name: "pong".to_string(),
        kind: SymbolKind::Function,
        file_path: "loop.rs".to_string(),
        language: Language::Rust,
        line_start: 6,
        line_end: 9,
        signature: "fn pong()".to_string(),
        body: "fn pong() { ping(); }".to_string(),
        parent: None,
        calls: vec!["ping".to_string()],
        type_refs: Vec::new(),
        doc_comment: None,
    };

    graph.add_symbol(sym_1);
    graph.add_symbol(sym_2);
    graph.resolve_dependencies();

    let options = SliceOptions {
        targets: vec!["ping".to_string()],
        max_depth: None,
        stub_bodies: true,
        include_imports: false,
    };

    // Should gracefully terminate without infinite loop
    let res = slice_graph(&graph, &options);
    assert_eq!(res.symbols.len(), 2);
}
