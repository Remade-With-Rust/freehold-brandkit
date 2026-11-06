//! brandkit: the Freehold brand as a generated layer, so upstream merges stay cheap.
//!
//!   brandkit apply <repo>                     apply the manifest to the worktree; don't commit
//!   brandkit regenerate <repo>                apply, refresh the lockfile, check pins, commit
//!   brandkit check <repo>                     source guard; exits 1 on a finding
//!   brandkit scan-binary <file>... --tool <repo>   binary guard; exits 1 on a finding
//!   brandkit update <repo> [--no-build] [--tag <name>]   the plan's Part 5 loop
//!   brandkit names <repo>                     a tool's names, one key=value per line
//!   brandkit placeholders                     inputs still awaiting Tim

use std::path::Path;
use std::process::ExitCode;

mod apply;
mod binary;
mod check;
mod lex;
mod manifest;
mod update;

#[global_allocator]
static ALLOC: rusty_alloc_api::RustyAlloc = rusty_alloc_api::RustyAlloc;

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match run(&args) {
        Ok(code) => code,
        Err(e) => {
            eprintln!("brandkit: {e}");
            ExitCode::from(2)
        }
    }
}

fn run(args: &[String]) -> Result<ExitCode, String> {
    let kit = manifest::Kit::load()?;
    let (command, rest) = args.split_first().ok_or("usage: brandkit <apply|regenerate|check|scan-binary|update|placeholders> ...")?;
    match command.as_str() {
        "apply" => {
            let tool = kit.tool(repo_arg(rest)?)?;
            update::print_report(&apply::apply(&kit, &tool)?);
            Ok(ExitCode::SUCCESS)
        }
        "regenerate" => {
            let tool = kit.tool(repo_arg(rest)?)?;
            update::regenerate(&kit, &tool, &kit.worktree(&tool.name))?;
            Ok(ExitCode::SUCCESS)
        }
        "check" => {
            let tool = kit.tool(repo_arg(rest)?)?;
            let outcome = check::check(&kit, &tool)?;
            for f in &outcome.findings {
                println!("{}:{}: [{}] {}", f.path, f.line, f.word, f.excerpt);
            }
            for unused in &outcome.unused_keeps {
                println!("note: keep rule matched nothing: {unused}");
            }
            println!("{}: {} findings", tool.name, outcome.findings.len());
            Ok(if outcome.findings.is_empty() { ExitCode::SUCCESS } else { ExitCode::FAILURE })
        }
        "rules" => {
            let tool = kit.tool(repo_arg(rest)?)?;
            let tree = rest.iter().position(|a| a == "--tree").and_then(|i| rest.get(i + 1)).ok_or("rules needs --tree DIR, a plain copy of the base")?;
            let lines = apply::audit_rules(&kit, &tool, std::path::Path::new(tree))?;
            let mut flagged = 0;
            for l in &lines {
                let text: String = l.text.chars().take(90).collect();
                let bad = l.hits == 0 || !l.unreached_named.is_empty() || !l.named_untouched.is_empty() || !l.left_in_code.is_empty();
                flagged += usize::from(bad);
                if l.hits == 0 {
                    println!("NOTHING  {} {text}", l.kind);
                }
                for p in &l.unreached_named {
                    println!("UNREACHED {p}: {text}");
                }
                for p in &l.named_untouched {
                    println!("UNTOUCHED {p}: {text}");
                }
                for p in &l.left_in_code {
                    println!("LEFT-IN-CODE {p}: {text}");
                }
                if !l.unreached_broad.is_empty() {
                    println!("broad, {} files outside strings: {text}", l.unreached_broad.len());
                }
            }
            println!("{}: {} rules, {} flagged", tool.name, lines.len(), flagged);
            Ok(ExitCode::SUCCESS)
        }
        "scan-binary" => scan_binary(&kit, rest),
        "update" => {
            let tool = kit.tool(repo_arg(rest)?)?;
            let tag = rest.iter().position(|a| a == "--tag").and_then(|i| rest.get(i + 1)).cloned();
            let build = !rest.iter().any(|a| a == "--no-build");
            update::update(&kit, &tool, &update::Options { build, tag })?;
            Ok(ExitCode::SUCCESS)
        }
        "names" => {
            // For build-freehold.ps1, which has no TOML reader.
            let tool = kit.tool(repo_arg(rest)?)?;
            for key in ["display", "gui_bin", "cli_bin", "app_id", "data_folder"] {
                println!("{key}={}", tool.value(key));
            }
            Ok(ExitCode::SUCCESS)
        }
        "placeholders" => {
            for p in &kit.brand.placeholders {
                println!("{p}");
            }
            Ok(ExitCode::SUCCESS)
        }
        other => Err(format!("unknown command {other}")),
    }
}

fn repo_arg(rest: &[String]) -> Result<&str, String> {
    rest.first().map(String::as_str).ok_or_else(|| "name a repo".to_string())
}

fn scan_binary(kit: &manifest::Kit, rest: &[String]) -> Result<ExitCode, String> {
    let at = rest.iter().position(|a| a == "--tool").ok_or("name the tool with --tool <repo>")?;
    let tool = kit.tool(rest.get(at + 1).ok_or("--tool needs a repo")?)?;
    let files: Vec<&String> = rest.iter().enumerate().filter(|(i, _)| *i != at && *i != at + 1).map(|(_, a)| a).collect();
    if files.is_empty() {
        return Err("name at least one file".into());
    }
    let mut failed = false;
    for file in files {
        let scan = binary::scan_file(kit, &tool, Path::new(file))?;
        println!("{file}: {} bytes, {} findings, {} internal `{}` names (allowed)", scan.size, scan.hits.len(), scan.old_id_count, tool.names.old_id);
        for ((word, context), times) in binary::summarize(&scan.hits) {
            println!("  [{word}] x{times}: {context}");
        }
        failed |= !scan.hits.is_empty();
    }
    Ok(if failed { ExitCode::FAILURE } else { ExitCode::SUCCESS })
}
