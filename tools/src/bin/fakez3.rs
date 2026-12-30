//! fakez3: stands in for `z3` and costs nothing.
//!
//! It takes the same input as Z3 from Boogie, writes it down if FAKEZ3_DIR is set, and says `unsat` to every
//! `(check-sat)`. So a run of Dafny with `--solver-path fakez3` shows what Dafny itself needs when the solver is free,
//! and the files in FAKEZ3_DIR are all questions that it asks, each as Z3 would have seen it.
//!
//! FAKEZ3_DIR=DIR   one file per question: PROCESS-NUMBER.smt2, everything since the last `(reset)` up to `(check-sat)`
//! FAKEZ3_HASHES=FILE  one line for each question, at the end of FILE: the SHA-256 of its text and its length
//! FAKEZ3_VERSION   what `-version` says (default 4.16.0)

use std::fs;
use std::io::{self, BufRead, Write};

#[path = "../sha256.rs"]
mod sha256;

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let version = std::env::var("FAKEZ3_VERSION").unwrap_or_else(|_| "4.16.0".into());
    if args.iter().any(|a| a.contains("version")) {
        println!("Z3 version {version} - 64 bit");
        return;
    }
    let dir = std::env::var("FAKEZ3_DIR").ok();
    if let Some(d) = &dir {
        let _ = fs::create_dir_all(d);
    }
    let hashes = std::env::var("FAKEZ3_HASHES").ok();
    let keep = dir.is_some() || hashes.is_some();
    let pid = std::process::id();
    let mut n = 0;
    // what Z3 holds since the last reset
    let mut held = String::new();
    // where each (push) began in `held`
    let mut pushes: Vec<usize> = vec![];
    let mut out = io::stdout().lock();
    let mut depth = 0i64;
    let mut command = String::new();
    let (mut in_string, mut in_bar) = (false, false);
    for line in io::stdin().lock().lines() {
        let Ok(line) = line else { break };
        for c in line.chars() {
            match c {
                '"' if !in_bar => in_string = !in_string,
                '|' if !in_string => in_bar = !in_bar,
                ';' if !in_string && !in_bar => break,
                '(' if !in_string && !in_bar => depth += 1,
                ')' if !in_string && !in_bar => depth -= 1,
                _ => {}
            }
        }
        command.push_str(&line);
        command.push('\n');
        if depth > 0 || in_string || in_bar {
            continue;
        }
        depth = 0;
        let t = command.trim_start();
        if t.starts_with("(check-sat") {
            if let Some(d) = &dir {
                n += 1;
                let _ = fs::write(format!("{d}/{pid}-{n:05}.smt2"), format!("{held}(check-sat)\n(get-info :rlimit)\n"));
            }
            if let Some(h) = &hashes {
                let text = format!("{held}(check-sat)\n");
                let line = format!("{} {}\n", sha256::hex(text.as_bytes()), text.len());
                fs::OpenOptions::new().create(true).append(true).open(h).and_then(|mut f| f.write_all(line.as_bytes())).expect("write the hash");
            }
            let _ = writeln!(out, "unsat");
            let _ = out.flush();
        } else if t.starts_with("(get-info :name") {
            let _ = writeln!(out, "(:name \"Z3\")");
            let _ = out.flush();
        } else if t.starts_with("(get-info :rlimit") {
            let _ = writeln!(out, "(:rlimit 1)");
            let _ = out.flush();
        } else if t.starts_with("(get-info :reason-unknown") {
            let _ = writeln!(out, "(:reason-unknown \"unknown\")");
            let _ = out.flush();
        } else if t.starts_with("(get-unsat-core") {
            let _ = writeln!(out, "()");
            let _ = out.flush();
        } else if t.starts_with("(get-") {
            let _ = writeln!(out, "(error \"model is not available\")");
            let _ = out.flush();
        } else if t.starts_with("(exit") {
            break;
        } else if t.starts_with("(reset)") {
            held.clear();
            pushes.clear();
        } else if t.starts_with("(push") {
            pushes.push(held.len());
            if keep {
                held.push_str(&command);
            }
        } else if t.starts_with("(pop") {
            if let Some(p) = pushes.pop() {
                held.truncate(p);
            }
        } else if keep {
            held.push_str(&command);
        }
        command.clear();
    }
}
