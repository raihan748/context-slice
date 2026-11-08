use crate::extractor::{Language, Symbol, SymbolKind};
use regex::Regex;
use std::sync::OnceLock;

static RE_CALL: OnceLock<Regex> = OnceLock::new();
static RE_TYPE: OnceLock<Regex> = OnceLock::new();

fn call_regex() -> &'static Regex {
    RE_CALL.get_or_init(|| Regex::new(r"([a-zA-Z_][a-zA-Z0-9_]*(?:::[a-zA-Z_][a-zA-Z0-9_]*)*)\s*\(").unwrap())
}

fn type_regex() -> &'static Regex {
    RE_TYPE.get_or_init(|| Regex::new(r"\b([A-Z][a-zA-Z0-9_]*)\b").unwrap())
}

pub fn extract_rust_symbols(file_path: &str, content: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut current_line = 0;

    let mut doc_accumulator: Vec<String> = Vec::new();

    while current_line < lines.len() {
        let line = lines[current_line].trim();

        // Collect doc comments
        if line.starts_with("///") || line.starts_with("//!") {
            doc_accumulator.push(lines[current_line].to_string());
            current_line += 1;
            continue;
        }

        if line.starts_with("//") {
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

        // 1. Check for `use ...;`
        if line.starts_with("use ") || line.starts_with("pub use ") {
            let start = current_line;
            let mut end = current_line;
            let mut import_stmt = line.to_string();
            while !import_stmt.ends_with(';') && end + 1 < lines.len() {
                end += 1;
                import_stmt.push(' ');
                import_stmt.push_str(lines[end].trim());
            }
            let name = import_stmt
                .trim_start_matches("pub ")
                .trim_start_matches("use ")
                .trim_end_matches(';')
                .trim()
                .to_string();

            let full_body = lines[start..=end].join("\n");
            symbols.push(Symbol {
                id: Symbol::make_id(file_path, None, &format!("use:{}", name)),
                name: name.clone(),
                kind: SymbolKind::Import,
                file_path: file_path.to_string(),
                language: Language::Rust,
                line_start: start + 1,
                line_end: end + 1,
                signature: full_body.clone(),
                body: full_body,
                parent: None,
                calls: Vec::new(),
                type_refs: Vec::new(),
                doc_comment,
            });
            current_line = end + 1;
            continue;
        }

        // 2. Check for `impl ... {`
        if line.starts_with("impl") {
            let (target_type, trait_name) = parse_impl_header(line);
            if let Some(brace_line) = find_block_end(&lines, current_line) {
                // Parse nested methods inside impl block
                let impl_methods = extract_impl_methods(file_path, &lines, current_line, brace_line, &target_type, trait_name.as_deref());
                symbols.extend(impl_methods);
                current_line = brace_line + 1;
                continue;
            }
        }

        // 3. Check for `fn`, `struct`, `enum`, `trait`, `type`
        if let Some((kind, name, sig)) = detect_rust_declaration(line) {
            let start = current_line;
            if kind == SymbolKind::TypeAlias && !line.contains('{') {
                let mut end = current_line;
                let mut full = line.to_string();
                while !full.ends_with(';') && end + 1 < lines.len() {
                    end += 1;
                    full.push(' ');
                    full.push_str(lines[end].trim());
                }
                let body = lines[start..=end].join("\n");
                let type_refs = extract_types(&body);
                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &name),
                    name,
                    kind,
                    file_path: file_path.to_string(),
                    language: Language::Rust,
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

            // For items with block
            if let Some(end) = find_block_end(&lines, current_line) {
                let body = lines[start..=end].join("\n");
                let calls = if kind.is_callable() {
                    extract_calls(&body, &name)
                } else {
                    Vec::new()
                };
                let type_refs = extract_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &name),
                    name,
                    kind,
                    file_path: file_path.to_string(),
                    language: Language::Rust,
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

fn parse_impl_header(line: &str) -> (String, Option<String>) {
    let clean = line.trim_start_matches("impl").trim();
    let before_brace = clean.split('{').next().unwrap_or(clean).trim();
    if let Some(idx) = before_brace.find(" for ") {
        let trait_name = before_brace[..idx].trim().to_string();
        let target_type = before_brace[idx + 5..].trim().to_string();
        (target_type, Some(trait_name))
    } else {
        (before_brace.to_string(), None)
    }
}

fn extract_impl_methods(
    file_path: &str,
    lines: &[&str],
    impl_start: usize,
    impl_end: usize,
    parent_type: &str,
    _trait_name: Option<&str>,
) -> Vec<Symbol> {
    let mut methods = Vec::new();
    let mut line_idx = impl_start + 1;

    let mut doc_acc: Vec<String> = Vec::new();

    while line_idx < impl_end {
        let line = lines[line_idx].trim();
        if line.starts_with("///") {
            doc_acc.push(lines[line_idx].to_string());
            line_idx += 1;
            continue;
        }
        if line.is_empty() || line.starts_with("//") {
            if line.is_empty() {
                doc_acc.clear();
            }
            line_idx += 1;
            continue;
        }

        let doc_comment = if !doc_acc.is_empty() {
            let dc = doc_acc.join("\n");
            doc_acc.clear();
            Some(dc)
        } else {
            None
        };

        if line.contains("fn ") {
            let start = line_idx;
            let mut sig_lines = Vec::new();
            let mut search_idx = line_idx;
            while search_idx < impl_end {
                let s_line = lines[search_idx];
                sig_lines.push(s_line);
                if s_line.contains('{') {
                    break;
                }
                search_idx += 1;
            }
            let full_sig = sig_lines.join(" ");
            let sig_before_brace = full_sig.split('{').next().unwrap_or(&full_sig).trim().to_string();

            if let Some(name) = extract_fn_name(&sig_before_brace) {
                if let Some(end) = find_block_end(lines, start) {
                    let body = lines[start..=end].join("\n");
                    let calls = extract_calls(&body, &name);
                    let type_refs = extract_types(&body);

                    methods.push(Symbol {
                        id: Symbol::make_id(file_path, Some(parent_type), &name),
                        name,
                        kind: SymbolKind::Method,
                        file_path: file_path.to_string(),
                        language: Language::Rust,
                        line_start: start + 1,
                        line_end: end + 1,
                        signature: sig_before_brace,
                        body,
                        parent: Some(parent_type.to_string()),
                        calls,
                        type_refs,
                        doc_comment,
                    });
                    line_idx = end + 1;
                    continue;
                }
            }
        }

        line_idx += 1;
    }

    methods
}

fn detect_rust_declaration(line: &str) -> Option<(SymbolKind, String, String)> {
    let stripped = line.trim_start_matches("pub(crate) ")
        .trim_start_matches("pub(super) ")
        .trim_start_matches("pub ")
        .trim_start_matches("async ")
        .trim_start_matches("const ")
        .trim_start_matches("unsafe ")
        .trim();

    if stripped.starts_with("fn ") {
        let sig = line.split('{').next().unwrap_or(line).trim().to_string();
        let name = extract_fn_name(&sig)?;
        Some((SymbolKind::Function, name, sig))
    } else if stripped.starts_with("struct ") {
        let sig = line.split('{').next().unwrap_or(line).trim().to_string();
        let name = extract_name_after_keyword(stripped, "struct")?;
        Some((SymbolKind::Struct, name, sig))
    } else if stripped.starts_with("enum ") {
        let sig = line.split('{').next().unwrap_or(line).trim().to_string();
        let name = extract_name_after_keyword(stripped, "enum")?;
        Some((SymbolKind::Enum, name, sig))
    } else if stripped.starts_with("trait ") {
        let sig = line.split('{').next().unwrap_or(line).trim().to_string();
        let name = extract_name_after_keyword(stripped, "trait")?;
        Some((SymbolKind::Trait, name, sig))
    } else if stripped.starts_with("type ") {
        let sig = line.split(';').next().unwrap_or(line).trim().to_string();
        let name = extract_name_after_keyword(stripped, "type")?;
        Some((SymbolKind::TypeAlias, name, sig))
    } else {
        None
    }
}

fn extract_fn_name(sig: &str) -> Option<String> {
    let fn_idx = sig.find("fn ")?;
    let after_fn = sig[fn_idx + 3..].trim();
    let name_part = after_fn.split(|c: char| c == '(' || c == '<' || c.is_whitespace()).next()?;
    if !name_part.is_empty() {
        Some(name_part.to_string())
    } else {
        None
    }
}

fn extract_name_after_keyword(line: &str, keyword: &str) -> Option<String> {
    let kw_idx = line.find(keyword)?;
    let after_kw = line[kw_idx + keyword.len()..].trim();
    let name_part = after_kw.split(|c: char| c == '<' || c == '{' || c == '(' || c == ';' || c == ':' || c.is_whitespace()).next()?;
    if !name_part.is_empty() {
        Some(name_part.to_string())
    } else {
        None
    }
}

pub fn find_block_end(lines: &[&str], start: usize) -> Option<usize> {
    let mut depth = 0;
    let mut found_open = false;

    for (idx, line) in lines.iter().enumerate().skip(start) {
        let mut in_str = false;
        let mut in_char = false;
        let mut chars = line.chars().peekable();

        while let Some(c) = chars.next() {
            if c == '\\' && (in_str || in_char) {
                let _ = chars.next();
                continue;
            }
            if c == '"' && !in_char {
                in_str = !in_str;
                continue;
            }
            if c == '\'' && !in_str {
                in_char = !in_char;
                continue;
            }
            if in_str || in_char {
                continue;
            }
            if c == '/' && chars.peek() == Some(&'/') {
                break; // Line comment
            }
            if c == '{' {
                depth += 1;
                found_open = true;
            } else if c == '}' {
                depth -= 1;
                if found_open && depth == 0 {
                    return Some(idx);
                }
            }
        }
    }
    None
}

pub fn extract_calls(body: &str, current_symbol_name: &str) -> Vec<String> {
    let mut calls = Vec::new();
    let re = call_regex();

    for cap in re.captures_iter(body) {
        let full_call = &cap[1];
        let short_name = full_call.rsplit("::").next().unwrap_or(full_call);
        // Exclude control flow keywords
        if matches!(short_name, "if" | "while" | "for" | "match" | "return" | "Some" | "Ok" | "Err" | "println" | "vec" | "format") {
            continue;
        }
        if short_name != current_symbol_name && !calls.iter().any(|c| c == short_name) {
            calls.push(short_name.to_string());
        }
    }

    calls
}

pub fn extract_types(body: &str) -> Vec<String> {
    let mut types = Vec::new();
    let re = type_regex();

    for cap in re.captures_iter(body) {
        let t = &cap[1];
        if matches!(t, "Result" | "Option" | "Ok" | "Err" | "Some" | "None" | "String" | "Vec" | "Box" | "Self" | "Arc" | "Rc") {
            continue;
        }
        if !types.iter().any(|x| x == t) {
            types.push(t.to_string());
        }
    }

    types
}
