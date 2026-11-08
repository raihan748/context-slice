use std::fs;
use std::process;
use clap::Parser;
use colored::Colorize;

use context_slice::cli::Cli;
use context_slice::formatter::{format_slice_result, generate_graph_mermaid, OutputFormat};
use context_slice::graph::SymbolGraph;
use context_slice::slicer::{slice_graph, SliceOptions};

fn main() {
    let cli = Cli::parse();

    let paths: Vec<&std::path::Path> = cli.paths.iter().map(|p| p.as_path()).collect();
    let graph = match SymbolGraph::build_from_paths(&paths) {
        Ok(g) => g,
        Err(e) => {
            eprintln!("{} Failed to index paths: {}", "Error:".red().bold(), e);
            process::exit(1);
        }
    };

    if graph.symbols.is_empty() {
        eprintln!(
            "{} No supported source files found in specified paths.",
            "Warning:".yellow().bold()
        );
    }

    // Verify at least one target symbol exists
    let mut found_any = false;
    for target in &cli.symbols {
        let matches = graph.find_symbols_by_name(target);
        if !matches.is_empty() {
            found_any = true;
            break;
        }
    }

    if !found_any {
        eprintln!(
            "{} Symbol(s) [{}] not found in indexed codebase.",
            "Error:".red().bold(),
            cli.symbols.join(", ")
        );
        eprintln!("Indexed {} symbols across {} files.", graph.symbols.len(), graph.files.len());
        process::exit(1);
    }

    let stub_bodies = if cli.no_stub_bodies {
        false
    } else {
        cli.stub_bodies
    };

    let options = SliceOptions {
        targets: cli.symbols.clone(),
        max_depth: cli.depth,
        stub_bodies,
        include_imports: !cli.no_imports,
    };

    let result = slice_graph(&graph, &options);

    let output_text = if cli.visualize {
        generate_graph_mermaid(&graph, &cli.symbols)
    } else {
        format_slice_result(&result, cli.format)
    };

    if cli.stats {
        print_stats(&result.stats, cli.format);
    }

    if let Some(out_path) = cli.output {
        if let Err(e) = fs::write(&out_path, &output_text) {
            eprintln!("{} Failed to write to {}: {}", "Error:".red().bold(), out_path.display(), e);
            process::exit(1);
        }
        eprintln!("{} Output written to {}", "Success:".green().bold(), out_path.display());
    } else {
        println!("{}", output_text);
    }
}

fn print_stats(stats: &context_slice::slicer::SliceStats, format: OutputFormat) {
    if format == OutputFormat::Json {
        return;
    }
    eprintln!("\n{}", "─── Context Slice Statistics ───".cyan().bold());
    eprintln!("• Total Repo Symbols  : {}", stats.total_repo_symbols);
    eprintln!("• Sliced Symbols      : {}", stats.sliced_symbols_count);
    eprintln!("• Focus Symbols       : {}", stats.focus_symbols_count);
    eprintln!("• Stubbed Bodies      : {}", stats.stubbed_symbols_count);
    eprintln!("• Files Touched       : {}", stats.files_count);
    eprintln!("• Est. Raw Tokens     : {}", stats.estimated_raw_tokens);
    eprintln!("• Est. Sliced Tokens  : {}", stats.estimated_sliced_tokens);
    eprintln!("• Tokens Saved        : {}", stats.tokens_saved.to_string().green().bold());
    eprintln!("• Reduction           : {}", format!("{:.1}%", stats.reduction_percentage).green().bold());
    eprintln!("{}\n", "─────────────────────────────────".cyan().bold());
}
