use crate::extractor::{Language, Symbol, SymbolKind};
use regex::Regex;
use std::sync::OnceLock;

static RE_CALL: OnceLock<Regex> = OnceLock::new();
static RE_TYPE: OnceLock<Regex> = OnceLock::new();

fn call_regex() -> &'static Regex {
    RE_CALL.get_or_init(|| Regex::new(r"([a-zA-Z_][a-zA-Z0-9_]*(?:\.[a-zA-Z_][a-zA-Z0-9_]*)*)\s*\(").unwrap())
}

fn type_regex() -> &'static Regex {
    RE_TYPE.get_or_init(|| Regex::new(r"\b([A-Z][a-zA-Z0-9_]*)\b").unwrap())
}

pub fn extract_go_symbols(file_path: &str, content: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut current_line = 0;

    let mut doc_accumulator: Vec<String> = Vec::new();

    while current_line < lines.len() {
        let line = lines[current_line].trim();

        // Collect doc comments
        if line.starts_with("//") {
            doc_accumulator.push(lines[current_line].to_string());
            current_line += 1;
            continue;
        }

        if line.is_empty() {
            doc_accumulator.clear();
            current_line += 1;
            continue;
        }

        let doc_comment = if !doc_accumulator.is_empty() {
            let dc = doc_accumulator.join("\n");
            doc_accumulator.clear();
            Some(dc)
        } else {
            None
        };

        // 1. Imports
        if line.starts_with("import (") {
            let start = current_line;
            let mut end = current_line;
            while end < lines.len() && !lines[end].trim().starts_with(')') {
                end += 1;
            }
            let body = lines[start..=end.min(lines.len() - 1)].join("\n");
            symbols.push(Symbol {
                id: Symbol::make_id(file_path, None, "import_block"),
                name: "import".to_string(),
                kind: SymbolKind::Import,
                file_path: file_path.to_string(),
                language: Language::Go,
                line_start: start + 1,
                line_end: end + 1,
                signature: body.clone(),
                body,
                parent: None,
                calls: Vec::new(),
                type_refs: Vec::new(),
                doc_comment,
            });
            current_line = end + 1;
            continue;
        } else if line.starts_with("import ") {
            let body = line.to_string();
            symbols.push(Symbol {
                id: Symbol::make_id(file_path, None, &format!("import:{}", current_line)),
                name: line.replace("import", "").trim().to_string(),
                kind: SymbolKind::Import,
                file_path: file_path.to_string(),
                language: Language::Go,
                line_start: current_line + 1,
                line_end: current_line + 1,
                signature: body.clone(),
                body,
                parent: None,
                calls: Vec::new(),
                type_refs: Vec::new(),
                doc_comment,
            });
            current_line += 1;
            continue;
        }

        // 2. Functions and Methods: `func ...`
        if line.starts_with("func ") {
            let start = current_line;
            let (is_method, receiver, name, sig) = parse_func_signature(lines.as_slice(), start);

            if let Some(end) = crate::lang::rust::find_block_end(&lines, start) {
                let body = lines[start..=end].join("\n");
                let kind = if is_method { SymbolKind::Method } else { SymbolKind::Function };
                let calls = extract_go_calls(&body, &name);
                let type_refs = extract_go_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, receiver.as_deref(), &name),
                    name,
                    kind,
                    file_path: file_path.to_string(),
                    language: Language::Go,
                    line_start: start + 1,
                    line_end: end + 1,
                    signature: sig,
                    body,
                    parent: receiver,
                    calls,
                    type_refs,
                    doc_comment,
                });
                current_line = end + 1;
                continue;
            }
        }

        // 3. Types: `type Name struct`, `type Name interface`, `type Name ...`
        if line.starts_with("type ") {
            let start = current_line;
            let after_type = line[5..].trim();
            let name = after_type.split_whitespace().next().unwrap_or("").to_string();

            if after_type.contains("struct") || after_type.contains("interface") {
                let kind = if after_type.contains("interface") {
                    SymbolKind::Interface
                } else {
                    SymbolKind::Struct
                };

                if let Some(end) = crate::lang::rust::find_block_end(&lines, start) {
                    let body = lines[start..=end].join("\n");
                    let sig = line.split('{').next().unwrap_or(line).trim().to_string();
                    let type_refs = extract_go_types(&body);

                    symbols.push(Symbol {
                        id: Symbol::make_id(file_path, None, &name),
                        name,
                        kind,
                        file_path: file_path.to_string(),
                        language: Language::Go,
                        line_start: start + 1,
                        line_end: end + 1,
                        signature: sig,
                        body,
                        parent: None,
                        calls: Vec::new(),
                        type_refs,
                        doc_comment,
                    });
                    current_line = end + 1;
                    continue;
                }
            } else {
                // Type alias / definition on single line
                let body = line.to_string();
                let type_refs = extract_go_types(&body);
                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &name),
                    name,
                    kind: SymbolKind::TypeAlias,
                    file_path: file_path.to_string(),
                    language: Language::Go,
                    line_start: current_line + 1,
                    line_end: current_line + 1,
                    signature: line.to_string(),
                    body,
                    parent: None,
                    calls: Vec::new(),
                    type_refs,
                    doc_comment,
                });
                current_line += 1;
                continue;
            }
        }

        current_line += 1;
    }

    symbols
}

fn parse_func_signature(lines: &[&str], start: usize) -> (bool, Option<String>, String, String) {
    let mut sig_parts = Vec::new();
    let mut idx = start;
    while idx < lines.len() {
        let l = lines[idx];
        sig_parts.push(l);
        if l.contains('{') {
            break;
        }
        idx += 1;
    }
    let full_sig = sig_parts.join(" ");
    let before_brace = full_sig.split('{').next().unwrap_or(&full_sig).trim().to_string();

    let after_func = before_brace.trim_start_matches("func").trim();
    if after_func.starts_with('(') {
        // Method with receiver: `(r *Receiver) MethodName(...) ...`
        if let Some(close_recv) = after_func.find(')') {
            let recv_part = &after_func[1..close_recv].trim();
            let recv_type = recv_part.split_whitespace().last().unwrap_or("").trim_start_matches('*');
            let after_recv = after_func[close_recv + 1..].trim();
            let method_name = after_recv.split('(').next().unwrap_or("").trim();
            return (true, Some(recv_type.to_string()), method_name.to_string(), before_brace);
        }
    }

    // Normal function
    let func_name = after_func.split('(').next().unwrap_or("").trim();
    (false, None, func_name.to_string(), before_brace)
}

fn extract_go_calls(body: &str, current_symbol_name: &str) -> Vec<String> {
    let mut calls = Vec::new();
    let re = call_regex();

    for cap in re.captures_iter(body) {
        let full_call = &cap[1];
        let short_name = full_call.rsplit('.').next().unwrap_or(full_call);
        if matches!(short_name, "if" | "for" | "switch" | "make" | "new" | "len" | "cap" | "append" | "panic" | "recover" | "println" | "print") {
            continue;
        }
        if short_name != current_symbol_name && !calls.iter().any(|c| c == short_name) {
            calls.push(short_name.to_string());
        }
    }

    calls
}

fn extract_go_types(body: &str) -> Vec<String> {
    let mut types = Vec::new();
    let re = type_regex();

    for cap in re.captures_iter(body) {
        let t = &cap[1];
        if matches!(t, "String" | "Int" | "Error" | "Bool" | "Byte") {
            continue;
        }
        if !types.iter().any(|x| x == t) {
            types.push(t.to_string());
        }
    }

    types
}
