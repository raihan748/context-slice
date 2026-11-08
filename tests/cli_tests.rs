use std::fs;
use tempfile::tempdir;
use context_slice::cli::Cli;
use context_slice::formatter::{format_slice_result, OutputFormat};
use context_slice::graph::SymbolGraph;
use context_slice::slicer::{slice_graph, SliceOptions};

#[test]
fn test_cli_argument_parsing() {
    use clap::Parser;

    let args = vec!["context-slice", "--symbol", "my_func", "--depth", "2", "--format", "json", "--stats"];
    let parsed = Cli::try_parse_from(args).expect("CLI arguments should parse successfully");

    assert_eq!(parsed.symbols, vec!["my_func".to_string()]);
    assert_eq!(parsed.depth, Some(2));
    assert_eq!(parsed.format, OutputFormat::Json);
    assert!(parsed.stats);
    assert!(parsed.stub_bodies);
    assert!(!parsed.no_stub_bodies);
}

#[test]
fn test_cli_end_to_end_execution_flow() {
    let dir = tempdir().unwrap();
    let sample_file = dir.path().join("pipeline.go");

    let go_code = r#"
package main

type Config struct {
    MaxWorkers int
}

func RunPipeline(cfg Config) {
    initWorkers(cfg.MaxWorkers)
}

func initWorkers(n int) {
    println("workers initialized")
}
"#;

    fs::write(&sample_file, go_code).unwrap();

    let graph = SymbolGraph::build_from_paths(&[dir.path()]).expect("Build graph");
    assert!(graph.symbols.len() >= 3);

    let options = SliceOptions {
        targets: vec!["RunPipeline".to_string()],
        max_depth: Some(1),
        stub_bodies: true,
        include_imports: true,
    };

    let result = slice_graph(&graph, &options);
    assert_eq!(result.focus_symbol_names, vec!["RunPipeline"]);

    // Markdown
    let md = format_slice_result(&result, OutputFormat::Markdown);
    assert!(md.contains("# Code Context Slice"));
    assert!(md.contains("RunPipeline"));
    assert!(md.contains("initWorkers"));

    // Json
    let json = format_slice_result(&result, OutputFormat::Json);
    assert!(json.contains("\"focus_symbol_names\""));

    // Raw
    let raw = format_slice_result(&result, OutputFormat::Raw);
    assert!(raw.contains("RunPipeline"));
}
