use crate::extractor::{Language, Symbol, SymbolKind};
use regex::Regex;
use std::sync::OnceLock;

static RE_CALL: OnceLock<Regex> = OnceLock::new();
static RE_TYPE: OnceLock<Regex> = OnceLock::new();

fn call_regex() -> &'static Regex {
    RE_CALL.get_or_init(|| Regex::new(r"([a-zA-Z_$][a-zA-Z0-9_$]*(?:\.[a-zA-Z_$][a-zA-Z0-9_$]*)*)\s*\(").unwrap())
}

fn type_regex() -> &'static Regex {
    RE_TYPE.get_or_init(|| Regex::new(r"\b([A-Z][a-zA-Z0-9_$]*)\b").unwrap())
}

pub fn extract_js_symbols(file_path: &str, content: &str, lang: Language) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut current_line = 0;

    let mut doc_accumulator: Vec<String> = Vec::new();

    while current_line < lines.len() {
        let line = lines[current_line].trim();

        if line.starts_with("//") || line.starts_with("/*") || line.starts_with('*') {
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

        // 1. Imports: `import ... from '...'`
        if line.starts_with("import ") {
            let start = current_line;
            let mut end = current_line;
            let mut import_stmt = line.to_string();
            while !import_stmt.ends_with(';') && !import_stmt.ends_with('\'') && !import_stmt.ends_with('"') && end + 1 < lines.len() {
                end += 1;
                import_stmt.push(' ');
                import_stmt.push_str(lines[end].trim());
            }
            let body = lines[start..=end].join("\n");
            symbols.push(Symbol {
                id: Symbol::make_id(file_path, None, &format!("import:{}", start)),
                name: line.to_string(),
                kind: SymbolKind::Import,
                file_path: file_path.to_string(),
                language: lang,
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
        }

        // 2. Class: `class Name` or `export class Name`
        let stripped = line.trim_start_matches("export ").trim_start_matches("default ").trim();
        if stripped.starts_with("class ") {
            let start = current_line;
            let after_class = stripped[6..].trim();
            let class_name = after_class.split(|c: char| c == '{' || c.is_whitespace()).next().unwrap_or("").to_string();

            if let Some(end) = crate::lang::rust::find_block_end(&lines, start) {
                let body = lines[start..=end].join("\n");
                let sig = line.split('{').next().unwrap_or(line).trim().to_string();
                let type_refs = extract_js_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &class_name),
                    name: class_name.clone(),
                    kind: SymbolKind::Class,
                    file_path: file_path.to_string(),
                    language: lang,
                    line_start: start + 1,
                    line_end: end + 1,
                    signature: sig,
                    body: body.clone(),
                    parent: None,
                    calls: Vec::new(),
                    type_refs,
                    doc_comment: doc_comment.clone(),
                });

                // Extract methods inside class
                let methods = extract_js_class_methods(file_path, &lines, start + 1, end, &class_name, lang);
                symbols.extend(methods);

                current_line = end + 1;
                continue;
            }
        }

        // 3. Interface or Type alias (TypeScript)
        if stripped.starts_with("interface ") {
            let start = current_line;
            let after_iface = stripped[10..].trim();
            let iface_name = after_iface.split(|c: char| c == '{' || c.is_whitespace() || c == '<').next().unwrap_or("").to_string();

            if let Some(end) = crate::lang::rust::find_block_end(&lines, start) {
                let body = lines[start..=end].join("\n");
                let sig = line.split('{').next().unwrap_or(line).trim().to_string();
                let type_refs = extract_js_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &iface_name),
                    name: iface_name,
                    kind: SymbolKind::Interface,
                    file_path: file_path.to_string(),
                    language: lang,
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
        } else if stripped.starts_with("type ") {
            let start = current_line;
            let after_type = stripped[5..].trim();
            let type_name = after_type.split(|c: char| c == '=' || c == '<' || c.is_whitespace()).next().unwrap_or("").to_string();

            let mut end = current_line;
            let mut type_stmt = line.to_string();
            while !type_stmt.ends_with(';') && end + 1 < lines.len() && !type_stmt.contains('{') {
                end += 1;
                type_stmt.push(' ');
                type_stmt.push_str(lines[end].trim());
            }
            if type_stmt.contains('{') {
                if let Some(brace_end) = crate::lang::rust::find_block_end(&lines, start) {
                    end = brace_end;
                }
            }
            let body = lines[start..=end].join("\n");
            let type_refs = extract_js_types(&body);

            symbols.push(Symbol {
                id: Symbol::make_id(file_path, None, &type_name),
                name: type_name,
                kind: SymbolKind::TypeAlias,
                file_path: file_path.to_string(),
                language: lang,
                line_start: start + 1,
                line_end: end + 1,
                signature: line.to_string(),
                body,
                parent: None,
                calls: Vec::new(),
                type_refs,
                doc_comment,
            });
            current_line = end + 1;
            continue;
        }

        // 4. Function: `function name(...)` or `async function name(...)`
        let is_func = stripped.starts_with("function ") || stripped.starts_with("async function ");
        if is_func {
            let start = current_line;
            let after_fn = if stripped.starts_with("async function ") { &stripped[15..] } else { &stripped[9..] };
            let fn_name = after_fn.split('(').next().unwrap_or("").trim().to_string();

            if let Some(end) = crate::lang::rust::find_block_end(&lines, start) {
                let body = lines[start..=end].join("\n");
                let sig = line.split('{').next().unwrap_or(line).trim().to_string();
                let calls = extract_js_calls(&body, &fn_name);
                let type_refs = extract_js_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &fn_name),
                    name: fn_name,
                    kind: SymbolKind::Function,
                    file_path: file_path.to_string(),
                    language: lang,
                    line_start: start + 1,
                    line_end: end + 1,
                    signature: sig,
                    body,
                    parent: None,
                    calls,
                    type_refs,
                    doc_comment,
                });
                current_line = end + 1;
                continue;
            }
        }

        // 5. Arrow functions: `const foo = (...) => { ... }` or `export const foo = (...) => { ... }`
        if (stripped.starts_with("const ") || stripped.starts_with("let ") || stripped.starts_with("var ")) && stripped.contains("=>") {
            let start = current_line;
            let kw_len = if stripped.starts_with("const ") { 6 } else { 4 };
            let after_kw = stripped[kw_len..].trim();
            let var_name = after_kw.split(|c: char| c == '=' || c == ':' || c.is_whitespace()).next().unwrap_or("").to_string();

            if let Some(end) = crate::lang::rust::find_block_end(&lines, start) {
                let body = lines[start..=end].join("\n");
                let sig = line.split("=>").next().unwrap_or(line).trim().to_string() + " =>";
                let calls = extract_js_calls(&body, &var_name);
                let type_refs = extract_js_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &var_name),
                    name: var_name,
                    kind: SymbolKind::Function,
                    file_path: file_path.to_string(),
                    language: lang,
                    line_start: start + 1,
                    line_end: end + 1,
                    signature: sig,
                    body,
                    parent: None,
                    calls,
                    type_refs,
                    doc_comment,
                });
                current_line = end + 1;
                continue;
            }
        }

        current_line += 1;
    }

    symbols
}

fn extract_js_class_methods(
    file_path: &str,
    lines: &[&str],
    start: usize,
    end: usize,
    class_name: &str,
    lang: Language,
) -> Vec<Symbol> {
    let mut methods = Vec::new();
    let mut idx = start;

    while idx < end {
        let line = lines[idx].trim();
        let stripped = line.trim_start_matches("async ").trim_start_matches("public ").trim_start_matches("private ").trim_start_matches("protected ").trim_start_matches("static ").trim();

        if stripped.contains('(') && stripped.contains('{') && !stripped.starts_with("if") && !stripped.starts_with("for") && !stripped.starts_with("switch") {
            let m_name = stripped.split('(').next().unwrap_or("").trim().to_string();
            if !m_name.is_empty() && !m_name.contains(' ') {
                if let Some(m_end) = crate::lang::rust::find_block_end(lines, idx) {
                    let final_m_end = m_end.min(end);
                    let body = lines[idx..=final_m_end].join("\n");
                    let sig = line.split('{').next().unwrap_or(line).trim().to_string();
                    let calls = extract_js_calls(&body, &m_name);
                    let type_refs = extract_js_types(&body);

                    methods.push(Symbol {
                        id: Symbol::make_id(file_path, Some(class_name), &m_name),
                        name: m_name,
                        kind: SymbolKind::Method,
                        file_path: file_path.to_string(),
                        language: lang,
                        line_start: idx + 1,
                        line_end: final_m_end + 1,
                        signature: sig,
                        body,
                        parent: Some(class_name.to_string()),
                        calls,
                        type_refs,
                        doc_comment: None,
                    });
                    idx = final_m_end + 1;
                    continue;
                }
            }
        }
        idx += 1;
    }

    methods
}

fn extract_js_calls(body: &str, current_symbol_name: &str) -> Vec<String> {
    let mut calls = Vec::new();
    let re = call_regex();

    for cap in re.captures_iter(body) {
        let full = &cap[1];
        let short = full.rsplit('.').next().unwrap_or(full);
        if matches!(short, "if" | "for" | "while" | "switch" | "require" | "console" | "log" | "catch" | "then" | "map" | "filter" | "reduce" | "forEach" | "push" | "split" | "join") {
            continue;
        }
        if short != current_symbol_name && !calls.iter().any(|c| c == short) {
            calls.push(short.to_string());
        }
    }

    calls
}

fn extract_js_types(body: &str) -> Vec<String> {
    let mut types = Vec::new();
    let re = type_regex();

    for cap in re.captures_iter(body) {
        let t = &cap[1];
        if matches!(t, "Promise" | "Array" | "Object" | "String" | "Number" | "Boolean" | "Function" | "Error" | "Record" | "Map" | "Set") {
            continue;
        }
        if !types.iter().any(|x| x == t) {
            types.push(t.to_string());
        }
    }

    types
}
