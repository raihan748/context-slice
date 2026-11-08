use context_slice::extractor::{Language, Symbol, SymbolKind};
use context_slice::graph::{DependencyKind, SymbolGraph};

#[test]
fn test_graph_construction_and_indexing() {
    let mut graph = SymbolGraph::new();

    let sym_a = Symbol {
        id: "src/a.rs::func_a".to_string(),
        name: "func_a".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/a.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 5,
        signature: "pub fn func_a()".to_string(),
        body: "pub fn func_a() {\n    func_b();\n}".to_string(),
        parent: None,
        calls: vec!["func_b".to_string()],
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sym_b = Symbol {
        id: "src/b.rs::func_b".to_string(),
        name: "func_b".to_string(),
        kind: SymbolKind::Function,
        file_path: "src/b.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 4,
        signature: "pub fn func_b()".to_string(),
        body: "pub fn func_b() {\n    println!(\"hello\");\n}".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: vec!["MyStruct".to_string()],
        doc_comment: None,
    };

    let sym_struct = Symbol {
        id: "src/b.rs::MyStruct".to_string(),
        name: "MyStruct".to_string(),
        kind: SymbolKind::Struct,
        file_path: "src/b.rs".to_string(),
        language: Language::Rust,
        line_start: 6,
        line_end: 8,
        signature: "pub struct MyStruct".to_string(),
        body: "pub struct MyStruct {\n    pub val: i32,\n}".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    graph.add_symbol(sym_a);
    graph.add_symbol(sym_b);
    graph.add_symbol(sym_struct);
    graph.resolve_dependencies();

    let matches = graph.find_symbols_by_name("func_a");
    assert_eq!(matches.len(), 1);
    assert_eq!(matches[0], "src/a.rs::func_a");

    let edges = graph.dependencies_of("src/a.rs::func_a");
    assert_eq!(edges.len(), 1);
    assert_eq!(edges[0].to, "src/b.rs::func_b");
    assert_eq!(edges[0].kind, DependencyKind::Calls);

    let b_edges = graph.dependencies_of("src/b.rs::func_b");
    assert_eq!(b_edges.len(), 1);
    assert_eq!(b_edges[0].to, "src/b.rs::MyStruct");
    assert_eq!(b_edges[0].kind, DependencyKind::UsesType);
}

#[test]
fn test_graph_multi_symbol_resolution() {
    let mut graph = SymbolGraph::new();

    let sym1 = Symbol {
        id: "pkg/calc.go::Compute".to_string(),
        name: "Compute".to_string(),
        kind: SymbolKind::Function,
        file_path: "pkg/calc.go".to_string(),
        language: Language::Go,
        line_start: 5,
        line_end: 10,
        signature: "func Compute() int".to_string(),
        body: "func Compute() int { return 42 }".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let sym2 = Symbol {
        id: "main.go::Main".to_string(),
        name: "Main".to_string(),
        kind: SymbolKind::Function,
        file_path: "main.go".to_string(),
        language: Language::Go,
        line_start: 1,
        line_end: 5,
        signature: "func Main()".to_string(),
        body: "func Main() { Compute() }".to_string(),
        parent: None,
        calls: vec!["Compute".to_string()],
        type_refs: Vec::new(),
        doc_comment: None,
    };

    graph.add_symbol(sym1);
    graph.add_symbol(sym2);
    graph.resolve_dependencies();

    let deps = graph.dependencies_of("main.go::Main");
    assert_eq!(deps.len(), 1);
    assert_eq!(deps[0].to, "pkg/calc.go::Compute");
}
