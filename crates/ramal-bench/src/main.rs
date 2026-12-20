//! `ramal-bench`: loads a generated repository (100k commits by default)
//! into the history model and reports times and model memory. Exits with 1
//! when the model goes over its memory budget (64 MB per 175k commits,
//! proportionally); times are only reported (PRD, "Decisiones de tests").
//!
//! Usage: ramal-bench [--commits N] [--seed S] [--repo PATH]
//!                    [--no-commit-graph] [--budget-bytes B] [--keep]
//!                    [--order date|author-date|topo] [--first-parent]

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use ramal_core::{History, HistoryConfig, LoadEvent, LogOrder, RepoSession, memory_budget};
use ramal_git::{Git, Repo};
use ramal_test_support::{TestRepo, generate_history};

struct Args {
    commits: usize,
    seed: u64,
    repo: Option<PathBuf>,
    commit_graph: bool,
    budget: Option<usize>,
    keep: bool,
    order: LogOrder,
    first_parent: bool,
}

fn parse_args() -> Result<Args, String> {
    let mut a = Args {
        commits: 100_000,
        seed: 1,
        repo: None,
        commit_graph: true,
        budget: None,
        keep: false,
        order: LogOrder::Date,
        first_parent: false,
    };
    let mut it = std::env::args().skip(1);
    while let Some(flag) = it.next() {
        let mut value = || it.next().ok_or_else(|| format!("{flag} needs a value"));
        match flag.as_str() {
            "--commits" => a.commits = value()?.parse().map_err(|e| format!("--commits: {e}"))?,
            "--seed" => a.seed = value()?.parse().map_err(|e| format!("--seed: {e}"))?,
            "--repo" => a.repo = Some(value()?.into()),
            "--budget-bytes" => {
                a.budget = Some(
                    value()?
                        .parse()
                        .map_err(|e| format!("--budget-bytes: {e}"))?,
                )
            }
            "--no-commit-graph" => a.commit_graph = false,
            "--keep" => a.keep = true,
            "--first-parent" => a.first_parent = true,
            "--order" => {
                a.order = match value()?.as_str() {
                    "date" => LogOrder::Date,
                    "author-date" => LogOrder::AuthorDate,
                    "topo" => LogOrder::Topo,
                    other => return Err(format!("--order: unknown order {other}")),
                }
            }
            other => return Err(format!("unknown argument {other}")),
        }
    }
    Ok(a)
}

fn ms(d: Duration) -> String {
    format!("{:.1}", d.as_secs_f64() * 1000.0)
}

fn mb(bytes: usize) -> String {
    format!("{:.2} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn main() -> ExitCode {
    let args = match parse_args() {
        Ok(a) => a,
        Err(e) => {
            eprintln!("ramal-bench: {e}");
            return ExitCode::from(2);
        }
    };

    let mut generated = None;
    let generate_time;
    let path = match &args.repo {
        Some(p) => {
            generate_time = None;
            p.clone()
        }
        None => {
            let t = Instant::now();
            let repo = TestRepo::new();
            generate_history(&repo, args.commits, args.seed);
            if args.commit_graph {
                repo.git(&["commit-graph", "write", "--reachable"]);
            }
            generate_time = Some(t.elapsed());
            let p = repo.path().to_path_buf();
            generated = Some(repo);
            p
        }
    };
    let git = Git::locate(None).expect("git");
    let repo = Repo::open(&git, &path).expect("repository");

    let (tx, rx) = mpsc::channel();
    let mut session = RepoSession::new(repo);
    let start = Instant::now();
    let config = HistoryConfig {
        order: args.order,
        first_parent: args.first_parent,
        ..HistoryConfig::default()
    };
    session.load_history(config, move |e| {
        let _ = tx.send((Instant::now(), e));
    });
    let mut first_page = None;
    let full: History = loop {
        match rx.recv().expect("load events") {
            (_, LoadEvent::Failed(e)) => {
                eprintln!("ramal-bench: {e}");
                return ExitCode::from(2);
            }
            (at, LoadEvent::Snapshot(h)) => {
                if first_page.is_none() {
                    first_page = Some((at - start, h.len()));
                    session.load_all();
                }
                if h.is_complete() {
                    break h;
                }
            }
        }
    };
    let full_time = start.elapsed();
    let (first_time, first_rows) = first_page.unwrap();

    let heap = full.heap_bytes();
    let budget = args.budget.unwrap_or_else(|| memory_budget(full.len()));
    let lanes = (0..full.len())
        .map(|r| full.graph_width(r))
        .max()
        .unwrap_or(0);
    let edges: usize = (0..full.len()).map(|r| full.edges(r).len()).sum();

    println!("## ramal-bench");
    println!();
    println!("| medida | valor |");
    println!("|---|---|");
    println!(
        "| sistema | {} {} |",
        std::env::consts::OS,
        std::env::consts::ARCH
    );
    println!("| git | {} |", git.version());
    match generate_time {
        Some(t) => println!(
            "| repo | generado (semilla {}, commit-graph: {}) en {} ms |",
            args.seed,
            if args.commit_graph { "sí" } else { "no" },
            ms(t)
        ),
        None => println!("| repo | {} |", path.display()),
    }
    println!(
        "| orden | {}{} |",
        args.order.flag(),
        if args.first_parent {
            " --first-parent"
        } else {
            ""
        }
    );
    println!("| commits | {} |", full.len());
    println!(
        "| primera página ({first_rows} filas) | {} ms |",
        ms(first_time)
    );
    println!("| historial completo | {} ms |", ms(full_time));
    println!("| carriles (máx. por fila) | {lanes} |");
    println!("| aristas del grafo | {edges} |");
    println!(
        "| memoria del modelo | {} ({} bytes, {:.1} bytes/commit) |",
        mb(heap),
        heap,
        heap as f64 / full.len().max(1) as f64
    );
    println!("| presupuesto | {} ({budget} bytes) |", mb(budget));
    if let Some(repo) = generated.take().filter(|_| args.keep) {
        println!("| repo conservado en | {} |", repo.keep().display());
    }
    drop(generated);
    if heap > budget {
        println!();
        println!("**El modelo supera el presupuesto de memoria.**");
        ExitCode::from(1)
    } else {
        println!();
        println!(
            "El modelo está dentro del presupuesto ({:.0} %).",
            heap as f64 * 100.0 / budget as f64
        );
        ExitCode::SUCCESS
    }
}
