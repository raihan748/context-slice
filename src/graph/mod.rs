use std::collections::HashMap;
use std::fs;
use std::path::Path;
use serde::{Deserialize, Serialize};
use walkdir::WalkDir;

use crate::extractor::{Language, Symbol, SymbolKind};
use crate::lang::extract_symbols;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum DependencyKind {
    Calls,
    UsesType,
    Imports,
    Defines,
}

impl DependencyKind {
    pub fn as_str(&self) -> &'static str {
        match self {
            DependencyKind::Calls => "calls",
            DependencyKind::UsesType => "uses_type",
            DependencyKind::Imports => "imports",
            DependencyKind::Defines => "defines",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DependencyEdge {
    pub from: String,
    pub to: String,
    pub kind: DependencyKind,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SymbolGraph {
    pub symbols: HashMap<String, Symbol>,
    pub short_name_to_ids: HashMap<String, Vec<String>>,
    pub file_to_symbols: HashMap<String, Vec<String>>,
    pub out_edges: HashMap<String, Vec<DependencyEdge>>,
    pub in_edges: HashMap<String, Vec<DependencyEdge>>,
    pub files: Vec<String>,
}

impl SymbolGraph {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn add_symbol(&mut self, symbol: Symbol) {
        let id = symbol.id.clone();
        let name = symbol.name.clone();
        let file = symbol.file_path.clone();

        self.short_name_to_ids
            .entry(name)
            .or_default()
            .push(id.clone());

        self.file_to_symbols
            .entry(file.clone())
            .or_default()
            .push(id.clone());

        if !self.files.iter().any(|f| f == &file) {
            self.files.push(file);
        }

        self.symbols.insert(id, symbol);
    }

    pub fn add_edge(&mut self, from: &str, to: &str, kind: DependencyKind) {
        let edge = DependencyEdge {
            from: from.to_string(),
            to: to.to_string(),
            kind,
        };

        let out_list = self.out_edges.entry(from.to_string()).or_default();
        if !out_list.contains(&edge) {
            out_list.push(edge.clone());
        }

        let in_list = self.in_edges.entry(to.to_string()).or_default();
        if !in_list.contains(&edge) {
            in_list.push(edge);
        }
    }

    pub fn resolve_dependencies(&mut self) {
        let symbol_ids: Vec<String> = self.symbols.keys().cloned().collect();

        for id in symbol_ids {
            let (file_path, calls, type_refs, parent) = {
                let sym = match self.symbols.get(&id) {
                    Some(s) => s,
                    None => continue,
                };
                (
                    sym.file_path.clone(),
                    sym.calls.clone(),
                    sym.type_refs.clone(),
                    sym.parent.clone(),
                )
            };

            // If method has parent struct/class, link parent -> defines -> method
            if let Some(ref p_name) = parent {
                if let Some(target_id) = self.find_symbol_in_file(&file_path, p_name) {
                    self.add_edge(&target_id, &id, DependencyKind::Defines);
                    self.add_edge(&id, &target_id, DependencyKind::UsesType);
                }
            }

            // Resolve calls
            for callee in &calls {
                if let Some(target_id) = self.resolve_symbol_target(&file_path, callee) {
                    if target_id != id {
                        self.add_edge(&id, &target_id, DependencyKind::Calls);
                    }
                }
            }

            // Resolve type references
            for t_ref in &type_refs {
                if let Some(target_id) = self.resolve_symbol_target(&file_path, t_ref) {
                    if target_id != id {
                        self.add_edge(&id, &target_id, DependencyKind::UsesType);
                    }
                }
            }
        }
    }

    fn find_symbol_in_file(&self, file_path: &str, name: &str) -> Option<String> {
        let sym_ids = self.file_to_symbols.get(file_path)?;
        for id in sym_ids {
            if let Some(sym) = self.symbols.get(id) {
                if sym.name == name {
                    return Some(id.clone());
                }
            }
        }
        None
    }

    pub fn resolve_symbol_target(&self, from_file: &str, name: &str) -> Option<String> {
        // 1. Check in same file
        if let Some(id) = self.find_symbol_in_file(from_file, name) {
            return Some(id);
        }

        // 2. Check globally by short name
        if let Some(ids) = self.short_name_to_ids.get(name) {
            if ids.len() == 1 {
                return Some(ids[0].clone());
            }

            // If multiple, try to find in same directory
            let from_dir = Path::new(from_file).parent().unwrap_or(Path::new(""));
            for id in ids {
                if let Some(sym) = self.symbols.get(id) {
                    let sym_dir = Path::new(&sym.file_path).parent().unwrap_or(Path::new(""));
                    if sym_dir == from_dir {
                        return Some(id.clone());
                    }
                }
            }

            // Fallback to first non-import symbol
            for id in ids {
                if let Some(sym) = self.symbols.get(id) {
                    if sym.kind != SymbolKind::Import {
                        return Some(id.clone());
                    }
                }
            }

            return ids.first().cloned();
        }

        None
    }

    pub fn find_symbols_by_name(&self, query: &str) -> Vec<String> {
        let mut results = Vec::new();
        // Exact short name match
        if let Some(ids) = self.short_name_to_ids.get(query) {
            results.extend(ids.iter().cloned());
        }

        // Exact ID match
        if self.symbols.contains_key(query) && !results.contains(&query.to_string()) {
            results.push(query.to_string());
        }

        // Case-insensitive or suffix match if empty
        if results.is_empty() {
            let lower = query.to_ascii_lowercase();
            for (id, sym) in &self.symbols {
                if sym.name.to_ascii_lowercase() == lower || id.ends_with(&format!("::{}", query)) {
                    if !results.contains(id) {
                        results.push(id.clone());
                    }
                }
            }
        }

        results
    }

    pub fn build_from_paths<P: AsRef<Path>>(paths: &[P]) -> Result<Self, std::io::Error> {
        let mut graph = SymbolGraph::new();

        for p in paths {
            let path_ref = p.as_ref();
            if !path_ref.exists() {
                continue;
            }

            if path_ref.is_file() {
                graph.index_file(path_ref)?;
            } else if path_ref.is_dir() {
                for entry in WalkDir::new(path_ref)
                    .follow_links(false)
                    .into_iter()
                    .filter_entry(|e| !is_ignored(e.path()))
                {
                    let entry = match entry {
                        Ok(e) => e,
                        Err(_) => continue,
                    };
                    if entry.file_type().is_file() {
                        let _ = graph.index_file(entry.path());
                    }
                }
            }
        }

        graph.resolve_dependencies();
        Ok(graph)
    }

    pub fn index_file<P: AsRef<Path>>(&mut self, path: P) -> Result<(), std::io::Error> {
        let p = path.as_ref();
        if Language::from_path(p).is_none() {
            return Ok(());
        }

        let content = fs::read_to_string(p)?;
        let symbols = extract_symbols(p, &content);
        for sym in symbols {
            self.add_symbol(sym);
        }

        Ok(())
    }

    pub fn dependencies_of(&self, symbol_id: &str) -> Vec<&DependencyEdge> {
        self.out_edges
            .get(symbol_id)
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }

    pub fn dependents_of(&self, symbol_id: &str) -> Vec<&DependencyEdge> {
        self.in_edges
            .get(symbol_id)
            .map(|v| v.iter().collect())
            .unwrap_or_default()
    }
}

fn is_ignored(path: &Path) -> bool {
    let components: Vec<&str> = path.components().filter_map(|c| c.as_os_str().to_str()).collect();
    for c in components {
        if matches!(
            c,
            ".git"
                | "target"
                | "node_modules"
                | "venv"
                | ".venv"
                | "__pycache__"
                | "dist"
                | "build"
                | ".idea"
                | ".vscode"
        ) {
            return true;
        }
    }
    false
}
