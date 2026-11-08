use context_slice::extractor::{Language, Symbol, SymbolKind};
use context_slice::stubber::stub_symbol_body;

#[test]
fn test_rust_function_stubbing() {
    let sym = Symbol {
        id: "calc".to_string(),
        name: "calculate_tax".to_string(),
        kind: SymbolKind::Function,
        file_path: "calc.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 5,
        signature: "pub fn calculate_tax(amount: f64) -> f64".to_string(),
        body: "pub fn calculate_tax(amount: f64) -> f64 {\n    let rate = 0.2;\n    amount * rate\n}".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    // When focus symbol: body is not stubbed
    let (code_focus, stubbed_focus) = stub_symbol_body(&sym, true, true);
    assert!(!stubbed_focus);
    assert!(code_focus.contains("let rate = 0.2"));

    // When transitive dependency: body is stubbed
    let (code_dep, stubbed_dep) = stub_symbol_body(&sym, false, true);
    assert!(stubbed_dep);
    assert!(!code_dep.contains("let rate = 0.2"));
    assert!(code_dep.contains("// ... implementation elided ..."));
    assert!(code_dep.starts_with("pub fn calculate_tax(amount: f64) -> f64 {"));
}

#[test]
fn test_python_function_stubbing() {
    let sym = Symbol {
        id: "hash_pwd".to_string(),
        name: "hash_password".to_string(),
        kind: SymbolKind::Function,
        file_path: "sec.py".to_string(),
        language: Language::Python,
        line_start: 1,
        line_end: 4,
        signature: "def hash_password(password: str) -> str:".to_string(),
        body: "def hash_password(password: str) -> str:\n    import hashlib\n    return hashlib.sha256(password.encode()).hexdigest()".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let (code_dep, stubbed_dep) = stub_symbol_body(&sym, false, true);
    assert!(stubbed_dep);
    assert!(code_dep.contains("# ... implementation elided ..."));
    assert!(code_dep.contains("pass"));
    assert!(!code_dep.contains("hashlib.sha256"));
}

#[test]
fn test_struct_is_not_stubbed() {
    let sym = Symbol {
        id: "config".to_string(),
        name: "DatabaseConfig".to_string(),
        kind: SymbolKind::Struct,
        file_path: "db.rs".to_string(),
        language: Language::Rust,
        line_start: 1,
        line_end: 4,
        signature: "pub struct DatabaseConfig".to_string(),
        body: "pub struct DatabaseConfig {\n    pub host: String,\n    pub port: u16,\n}".to_string(),
        parent: None,
        calls: Vec::new(),
        type_refs: Vec::new(),
        doc_comment: None,
    };

    let (code, stubbed) = stub_symbol_body(&sym, false, true);
    assert!(!stubbed);
    assert!(code.contains("pub host: String"));
}
