use std::collections::{HashMap, HashSet, VecDeque};
use serde::{Deserialize, Serialize};

use crate::extractor::Symbol;
use crate::graph::SymbolGraph;
use crate::stubber::stub_symbol_body;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SliceOptions {
    pub targets: Vec<String>,
    pub max_depth: Option<usize>,
    pub stub_bodies: bool,
    pub include_imports: bool,
}

impl Default for SliceOptions {
    fn default() -> Self {
        Self {
            targets: Vec::new(),
            max_depth: None,
            stub_bodies: true,
            include_imports: true,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SlicedSymbol {
    pub symbol: Symbol,
    pub depth: usize,
    pub is_focus: bool,
    pub is_stubbed: bool,
    pub formatted_code: String,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct SliceStats {
    pub total_repo_symbols: usize,
    pub sliced_symbols_count: usize,
    pub focus_symbols_count: usize,
    pub stubbed_symbols_count: usize,
    pub files_count: usize,
    pub raw_characters: usize,
    pub sliced_characters: usize,
    pub estimated_raw_tokens: usize,
    pub estimated_sliced_tokens: usize,
    pub tokens_saved: usize,
    pub reduction_percentage: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SliceResult {
    pub focus_symbol_names: Vec<String>,
    pub symbols: Vec<SlicedSymbol>,
    pub file_order: Vec<String>,
    pub symbols_by_file: HashMap<String, Vec<SlicedSymbol>>,
    pub stats: SliceStats,
}

pub fn slice_graph(graph: &SymbolGraph, options: &SliceOptions) -> SliceResult {
    let mut focus_ids = HashSet::new();
    let mut focus_symbol_names = Vec::new();

    for target in &options.targets {
        let matched = graph.find_symbols_by_name(target);
        if !matched.is_empty() {
            focus_symbol_names.push(target.clone());
            for id in matched {
                focus_ids.insert(id);
            }
        }
    }

    // BFS queue: (symbol_id, depth)
    let mut queue = VecDeque::new();
    let mut visited = HashSet::new();
    let mut depths: HashMap<String, usize> = HashMap::new();

    for id in &focus_ids {
        queue.push_back((id.clone(), 0));
        visited.insert(id.clone());
        depths.insert(id.clone(), 0);
    }

    while let Some((curr_id, curr_depth)) = queue.pop_front() {
        if let Some(limit) = options.max_depth {
            if curr_depth >= limit {
                continue;
            }
        }

        for edge in graph.dependencies_of(&curr_id) {
            let next_id = &edge.to;
            if !visited.contains(next_id) && graph.symbols.contains_key(next_id) {
                visited.insert(next_id.clone());
                depths.insert(next_id.clone(), curr_depth + 1);
                queue.push_back((next_id.clone(), curr_depth + 1));
            }
        }
    }

    // Also include imports in the touched files if configured
    let mut files_touched = HashSet::new();
    for id in &visited {
        if let Some(sym) = graph.symbols.get(id) {
            files_touched.insert(sym.file_path.clone());
        }
    }

    let mut import_symbols = Vec::new();
    if options.include_imports {
        for file in &files_touched {
            if let Some(file_sym_ids) = graph.file_to_symbols.get(file) {
                for id in file_sym_ids {
                    if let Some(sym) = graph.symbols.get(id) {
                        if sym.kind == crate::extractor::SymbolKind::Import && !visited.contains(id) {
                            import_symbols.push((id.clone(), sym.clone()));
                        }
                    }
                }
            }
        }
    }

    let mut sliced_symbols = Vec::new();
    let mut stubbed_count = 0;
    let mut focus_count = 0;

    // Process all visited symbols
    for id in &visited {
        if let Some(sym) = graph.symbols.get(id) {
            let is_focus = focus_ids.contains(id);
            if is_focus {
                focus_count += 1;
            }
            let depth = depths.get(id).copied().unwrap_or(0);
            let (code, stubbed) = stub_symbol_body(sym, is_focus, options.stub_bodies);
            if stubbed {
                stubbed_count += 1;
            }

            sliced_symbols.push(SlicedSymbol {
                symbol: sym.clone(),
                depth,
                is_focus,
                is_stubbed: stubbed,
                formatted_code: code,
            });
        }
    }

    // Add imports
    for (_, imp) in import_symbols {
        sliced_symbols.push(SlicedSymbol {
            symbol: imp.clone(),
            depth: 0,
            is_focus: false,
            is_stubbed: false,
            formatted_code: imp.body.clone(),
        });
    }

    // Group symbols by file and sort by line_start
    let mut symbols_by_file: HashMap<String, Vec<SlicedSymbol>> = HashMap::new();
    for item in sliced_symbols.clone() {
        symbols_by_file
            .entry(item.symbol.file_path.clone())
            .or_default()
            .push(item);
    }

    let mut file_order: Vec<String> = symbols_by_file.keys().cloned().collect();
    file_order.sort();

    for file in &file_order {
        if let Some(list) = symbols_by_file.get_mut(file) {
            list.sort_by_key(|s| s.symbol.line_start);
        }
    }

    // Calculate raw vs sliced character and token counts across indexed repository
    let mut raw_chars = 0;
    for sym in graph.symbols.values() {
        raw_chars += sym.body.len();
    }

    let mut sliced_chars = 0;
    for s in &sliced_symbols {
        sliced_chars += s.formatted_code.len();
    }

    // Standard estimate: ~4 characters per token
    let est_raw_tokens = (raw_chars + 3) / 4;
    let est_sliced_tokens = (sliced_chars + 3) / 4;
    let tokens_saved = if est_raw_tokens > est_sliced_tokens {
        est_raw_tokens - est_sliced_tokens
    } else {
        0
    };
    let reduction_percentage = if est_raw_tokens > 0 {
        ((tokens_saved as f64) / (est_raw_tokens as f64)) * 100.0
    } else {
        0.0
    };

    let stats = SliceStats {
        total_repo_symbols: graph.symbols.len(),
        sliced_symbols_count: sliced_symbols.len(),
        focus_symbols_count: focus_count,
        stubbed_symbols_count: stubbed_count,
        files_count: symbols_by_file.len(),
        raw_characters: raw_chars,
        sliced_characters: sliced_chars,
        estimated_raw_tokens: est_raw_tokens,
        estimated_sliced_tokens: est_sliced_tokens,
        tokens_saved,
        reduction_percentage,
    };

    SliceResult {
        focus_symbol_names,
        symbols: sliced_symbols,
        file_order,
        symbols_by_file,
        stats,
    }
}
