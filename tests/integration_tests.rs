use std::fs;
use tempfile::tempdir;
use context_slice::graph::SymbolGraph;
use context_slice::slicer::{slice_graph, SliceOptions};

#[test]
fn test_multi_file_end_to_end_slicing() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let models_rs = r#"
pub struct User {
    pub id: u64,
    pub name: String,
}

pub struct Session {
    pub token: String,
    pub user: User,
}
"#;

    let auth_rs = r#"
use crate::models::{Session, User};

pub fn login(user: User) -> Session {
    generate_session(user)
}

fn generate_session(user: User) -> Session {
    Session {
        token: "tok_123".to_string(),
        user,
    }
}

pub fn unused_function() {
    println!("never called");
}
"#;

    let main_rs = r#"
use crate::auth::login;
use crate::models::User;

pub fn handle_login_request() {
    let u = User { id: 1, name: "Alice".to_string() };
    let _s = login(u);
}
"#;

    fs::write(root.join("models.rs"), models_rs).unwrap();
    fs::write(root.join("auth.rs"), auth_rs).unwrap();
    fs::write(root.join("main.rs"), main_rs).unwrap();

    let graph = SymbolGraph::build_from_paths(&[root]).expect("build graph");
    assert!(graph.symbols.len() >= 6);

    let options = SliceOptions {
        targets: vec!["handle_login_request".to_string()],
        max_depth: None,
        stub_bodies: true,
        include_imports: true,
    };

    let result = slice_graph(&graph, &options);

    let sliced_names: Vec<&str> = result.symbols.iter().map(|s| s.symbol.name.as_str()).collect();
    assert!(sliced_names.contains(&"handle_login_request"));
    assert!(sliced_names.contains(&"login"));
    assert!(sliced_names.contains(&"generate_session"));
    assert!(sliced_names.contains(&"User"));
    assert!(sliced_names.contains(&"Session"));
    assert!(!sliced_names.contains(&"unused_function"));

    // Check that handle_login_request has full body while transitive funcs are stubbed
    let handle_sym = result.symbols.iter().find(|s| s.symbol.name == "handle_login_request").unwrap();
    assert!(!handle_sym.is_stubbed);
    assert!(handle_sym.formatted_code.contains("let _s = login(u)"));

    let gen_sym = result.symbols.iter().find(|s| s.symbol.name == "generate_session").unwrap();
    assert!(gen_sym.is_stubbed);
    assert!(gen_sym.formatted_code.contains("// ... implementation elided ..."));
}

#[test]
fn test_cli_options_depth_and_stub_toggle() {
    let dir = tempdir().unwrap();
    let root = dir.path();

    let file_py = r#"
class PaymentProcessor:
    def charge(self, amount: float):
        self.call_gateway(amount)

    def call_gateway(self, amount: float):
        print(f"gateway charged {amount}")
"#;

    fs::write(root.join("payment.py"), file_py).unwrap();
    let graph = SymbolGraph::build_from_paths(&[root]).unwrap();

    // 1. With stub_bodies = false
    let opt_no_stub = SliceOptions {
        targets: vec!["charge".to_string()],
        max_depth: None,
        stub_bodies: false,
        include_imports: false,
    };
    let res_no_stub = slice_graph(&graph, &opt_no_stub);
    let gateway = res_no_stub.symbols.iter().find(|s| s.symbol.name == "call_gateway").unwrap();
    assert!(!gateway.is_stubbed);
    assert!(gateway.formatted_code.contains("gateway charged"));

    // 2. With stub_bodies = true
    let opt_stub = SliceOptions {
        targets: vec!["charge".to_string()],
        max_depth: None,
        stub_bodies: true,
        include_imports: false,
    };
    let res_stub = slice_graph(&graph, &opt_stub);
    let gateway_stubbed = res_stub.symbols.iter().find(|s| s.symbol.name == "call_gateway").unwrap();
    assert!(gateway_stubbed.is_stubbed);
    assert!(gateway_stubbed.formatted_code.contains("# ... implementation elided ..."));
}
