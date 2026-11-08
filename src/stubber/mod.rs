use crate::extractor::{Language, Symbol};

pub fn stub_symbol_body(symbol: &Symbol, is_focus: bool, stub_bodies: bool) -> (String, bool) {
    if is_focus || !stub_bodies {
        return (symbol.body.clone(), false);
    }

    if !symbol.kind.is_callable() {
        // Types, structs, traits, interfaces, imports remain intact
        return (symbol.body.clone(), false);
    }

    match symbol.language {
        Language::Rust | Language::Go | Language::JavaScript | Language::TypeScript => {
            if let Some(brace_idx) = symbol.body.find('{') {
                let sig_part = symbol.body[..brace_idx].trim_end();
                let stubbed = format!("{} {{\n    // ... implementation elided ...\n}}", sig_part);
                (stubbed, true)
            } else {
                (symbol.body.clone(), false)
            }
        }
        Language::Python => {
            if let Some(colon_idx) = find_python_sig_colon(&symbol.body) {
                let sig_part = symbol.body[..=colon_idx].trim_end();
                let stubbed = format!("{}\n    # ... implementation elided ...\n    pass", sig_part);
                (stubbed, true)
            } else {
                (symbol.body.clone(), false)
            }
        }
    }
}

fn find_python_sig_colon(body: &str) -> Option<usize> {
    let mut in_paren = 0;
    for (idx, c) in body.char_indices() {
        match c {
            '(' => in_paren += 1,
            ')' => {
                if in_paren > 0 {
                    in_paren -= 1;
                }
            }
            ':' if in_paren == 0 => return Some(idx),
            _ => {}
        }
    }
    body.find(':')
}
