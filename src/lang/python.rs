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

pub fn extract_python_symbols(file_path: &str, content: &str) -> Vec<Symbol> {
    let mut symbols = Vec::new();
    let lines: Vec<&str> = content.lines().collect();
    let mut current_line = 0;

    let mut doc_accumulator: Vec<String> = Vec::new();

    while current_line < lines.len() {
        let raw_line = lines[current_line];
        let line = raw_line.trim();

        if line.starts_with('#') {
            doc_accumulator.push(raw_line.to_string());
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

        // 1. Imports: `import ...` or `from ... import ...`
        if line.starts_with("import ") || line.starts_with("from ") {
            let body = line.to_string();
            symbols.push(Symbol {
                id: Symbol::make_id(file_path, None, &format!("import:{}", current_line)),
                name: line.to_string(),
                kind: SymbolKind::Import,
                file_path: file_path.to_string(),
                language: Language::Python,
                line_start: current_line + 1,
                line_end: current_line + 1,
                signature: line.to_string(),
                body,
                parent: None,
                calls: Vec::new(),
                type_refs: Vec::new(),
                doc_comment,
            });
            current_line += 1;
            continue;
        }

        let indent = get_indentation(raw_line);

        // 2. Class definition: `class ClassName(...):`
        if line.starts_with("class ") {
            let start = current_line;
            let after_class = line[6..].trim();
            let class_name = after_class.split(|c: char| c == '(' || c == ':').next().unwrap_or("").trim().to_string();

            if let Some(end) = find_python_block_end(&lines, start, indent) {
                let body = lines[start..=end].join("\n");
                let sig = line.split(':').next().unwrap_or(line).trim().to_string() + ":";
                let type_refs = extract_python_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &class_name),
                    name: class_name.clone(),
                    kind: SymbolKind::Class,
                    file_path: file_path.to_string(),
                    language: Language::Python,
                    line_start: start + 1,
                    line_end: end + 1,
                    signature: sig,
                    body: body.clone(),
                    parent: None,
                    calls: Vec::new(),
                    type_refs,
                    doc_comment: doc_comment.clone(),
                });

                // Extract methods inside this class
                let methods = extract_python_class_methods(file_path, &lines, start + 1, end, &class_name, indent);
                symbols.extend(methods);

                current_line = end + 1;
                continue;
            }
        }

        // 3. Top-level function: `def func(...)` or `async def func(...)`
        let is_fn = line.starts_with("def ") || line.starts_with("async def ");
        if is_fn && indent == 0 {
            let start = current_line;
            let after_def = if line.starts_with("async def ") { &line[10..] } else { &line[4..] };
            let func_name = after_def.split('(').next().unwrap_or("").trim().to_string();

            if let Some(end) = find_python_block_end(&lines, start, indent) {
                let body = lines[start..=end].join("\n");
                let sig = extract_python_signature(&lines, start);
                let calls = extract_python_calls(&body, &func_name);
                let type_refs = extract_python_types(&body);

                symbols.push(Symbol {
                    id: Symbol::make_id(file_path, None, &func_name),
                    name: func_name,
                    kind: SymbolKind::Function,
                    file_path: file_path.to_string(),
                    language: Language::Python,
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

fn get_indentation(line: &str) -> usize {
    let mut count = 0;
    for c in line.chars() {
        if c == ' ' {
            count += 1;
        } else if c == '\t' {
            count += 4;
        } else {
            break;
        }
    }
    count
}

fn find_python_block_end(lines: &[&str], start: usize, base_indent: usize) -> Option<usize> {
    let mut last_valid = start;

    for idx in (start + 1)..lines.len() {
        let l = lines[idx];
        let trimmed = l.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }

        let indent = get_indentation(l);
        if indent > base_indent {
            last_valid = idx;
        } else {
            return Some(last_valid);
        }
    }

    Some(last_valid)
}

fn extract_python_signature(lines: &[&str], start: usize) -> String {
    let mut sig_lines = Vec::new();
    let mut idx = start;
    while idx < lines.len() {
        let l = lines[idx];
        sig_lines.push(l.trim());
        if l.trim_end().ends_with(':') {
            break;
        }
        idx += 1;
    }
    sig_lines.join(" ")
}

fn extract_python_class_methods(
    file_path: &str,
    lines: &[&str],
    start: usize,
    end: usize,
    class_name: &str,
    _class_indent: usize,
) -> Vec<Symbol> {
    let mut methods = Vec::new();
    let mut idx = start;

    while idx <= end {
        let raw = lines[idx];
        let trimmed = raw.trim();

        let is_method = trimmed.starts_with("def ") || trimmed.starts_with("async def ");
        if is_method {
            let m_indent = get_indentation(raw);
            let after_def = if trimmed.starts_with("async def ") { &trimmed[10..] } else { &trimmed[4..] };
            let m_name = after_def.split('(').next().unwrap_or("").trim().to_string();

            if let Some(m_end) = find_python_block_end(lines, idx, m_indent) {
                let final_m_end = m_end.min(end);
                let body = lines[idx..=final_m_end].join("\n");
                let sig = extract_python_signature(lines, idx);
                let calls = extract_python_calls(&body, &m_name);
                let type_refs = extract_python_types(&body);

                methods.push(Symbol {
                    id: Symbol::make_id(file_path, Some(class_name), &m_name),
                    name: m_name,
                    kind: SymbolKind::Method,
                    file_path: file_path.to_string(),
                    language: Language::Python,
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
        idx += 1;
    }

    methods
}

fn extract_python_calls(body: &str, current_symbol_name: &str) -> Vec<String> {
    let mut calls = Vec::new();
    let re = call_regex();

    for cap in re.captures_iter(body) {
        let full = &cap[1];
        let short = full.rsplit('.').next().unwrap_or(full);
        if matches!(short, "if" | "for" | "while" | "print" | "range" | "len" | "str" | "int" | "dict" | "list" | "set" | "super" | "isinstance") {
            continue;
        }
        if short != current_symbol_name && !calls.iter().any(|c| c == short) {
            calls.push(short.to_string());
        }
    }

    calls
}

fn extract_python_types(body: &str) -> Vec<String> {
    let mut types = Vec::new();
    let re = type_regex();

    for cap in re.captures_iter(body) {
        let t = &cap[1];
        if matches!(t, "True" | "False" | "None" | "Any" | "Optional" | "Union" | "List" | "Dict" | "Set") {
            continue;
        }
        if !types.iter().any(|x| x == t) {
            types.push(t.to_string());
        }
    }

    types
}
