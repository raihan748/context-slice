pub mod rust;
pub mod go;
pub mod python;
pub mod javascript;

use std::path::Path;
use crate::extractor::{Language, Symbol};

pub fn extract_symbols<P: AsRef<Path>>(path: P, content: &str) -> Vec<Symbol> {
    let path_ref = path.as_ref();
    let file_path_str = path_ref.to_string_lossy().to_string();
    let lang = match Language::from_path(path_ref) {
        Some(l) => l,
        None => return Vec::new(),
    };

    match lang {
        Language::Rust => rust::extract_rust_symbols(&file_path_str, content),
        Language::Go => go::extract_go_symbols(&file_path_str, content),
        Language::Python => python::extract_python_symbols(&file_path_str, content),
        Language::JavaScript => javascript::extract_js_symbols(&file_path_str, content, Language::JavaScript),
        Language::TypeScript => javascript::extract_js_symbols(&file_path_str, content, Language::TypeScript),
    }
}
