//! What is a proof worth that has been found before?
//!
//!     cores --questions DIR --out FILE.tsv [--every K] [--par P] [--kill SECS] SOLVER
//!
//! Each recorded question is asked three times: as it was written; with a name for each axiom, so that Z3 says which ones
//! it has used; and with only those. If the last one is `unsat`, so is the whole question, because more axioms can't make
//! a contradiction go away. Whether Z3 finds it is another matter, so the answers are counted.
use std::collections::HashSet;
use std::fs;
use std::io::Read;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::{env, thread};

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Timeval {
    sec: i64,
    usec: i64,
}
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rusage {
    utime: Timeval,
    stime: Timeval,
    rest: [i64; 14],
}
extern "C" {
    fn wait4(pid: i32, status: *mut i32, options: i32, ru: *mut Rusage) -> i32;
}

/// The commands of a question, without the white space and the comments between them.
fn commands(t: &str) -> Vec<&str> {
    let (mut out, mut depth, mut start) = (vec![], 0i32, 0usize);
    let (mut string, mut bar, mut comment) = (false, false, false);
    for (i, c) in t.bytes().enumerate() {
        if comment {
            comment = c != b'\n';
            continue;
        }
        match c {
            b'"' if !bar => string = !string,
            b'|' if !string => bar = !bar,
            b';' if !string && !bar => comment = true,
            b'(' if !string && !bar => {
                if depth == 0 {
                    start = i;
                }
                depth += 1;
            }
            b')' if !string && !bar => {
                depth -= 1;
                if depth == 0 {
                    out.push(&t[start..=i]);
                }
            }
            _ => {}
        }
    }
    out
}

/// The words of a text that can be names.
fn words(t: &str) -> impl Iterator<Item = &str> {
    t.split(|c: char| c.is_whitespace() || c == '(' || c == ')').filter(|w| !w.is_empty())
}

/// What a solver says to a question, and its processor time.
fn ask(solver: &str, text: &str, place: &PathBuf, kill: f64) -> (String, f64) {
    fs::write(place, text).unwrap();
    let mut child = Command::new("timeout").args(["-s", "KILL", &kill.to_string(), solver, place.to_str().unwrap()]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut out = String::new();
    child.stdout.take().unwrap().read_to_string(&mut out).unwrap();
    let (mut status, mut ru) = (0, Rusage::default());
    unsafe { wait4(child.id() as i32, &mut status, 0, &mut ru) };
    (out, (ru.utime.sec + ru.stime.sec) as f64 + (ru.utime.usec + ru.stime.usec) as f64 / 1e6)
}

fn answer(out: &str) -> &str {
    out.lines().map(str::trim).find(|l| matches!(*l, "sat" | "unsat" | "unknown" | "timeout")).unwrap_or("none")
}

#[derive(Default)]
struct Row {
    id: String,
    axioms: usize,
    used: usize,
    whole: (String, f64),
    named: (String, f64),
    small: (String, f64),
}

fn one(solver: &str, f: &PathBuf, place: &PathBuf, kill: f64) -> Row {
    let text = fs::read_to_string(f).unwrap();
    let all = commands(&text);
    let head = all.iter().position(|c| *c == "(push 1)").unwrap();
    let mut row = Row { id: f.file_stem().unwrap().to_string_lossy().into_owned(), axioms: all[..head].iter().filter(|c| c.starts_with("(assert")).count(), ..Row::default() };
    let (out, cpu) = ask(solver, &text, place, kill);
    row.whole = (answer(&out).into(), cpu);
    if row.whole.0 != "unsat" {
        return row;
    }
    let mut named = String::from("(set-option :produce-unsat-cores true)\n");
    for (i, c) in all.iter().enumerate() {
        match c.strip_prefix("(assert") {
            Some(body) if i < head => named.push_str(&format!("(assert (! {} :named axiom!{i}))\n", &body[..body.len() - 1])),
            _ => {
                named.push_str(c);
                named.push('\n');
            }
        }
    }
    named.push_str("(get-unsat-core)\n");
    let (out, cpu) = ask(solver, &named, place, kill);
    row.named = (answer(&out).into(), cpu);
    if row.named.0 != "unsat" {
        return row;
    }
    let used: HashSet<usize> = words(&out).filter_map(|w| w.strip_prefix("axiom!")?.parse().ok()).collect();
    row.used = used.len();
    // the axioms that were used, all behind them, and the declarations of the names in there
    let keep = |i: usize| i >= head || used.contains(&i);
    let needed: HashSet<&str> = all.iter().enumerate().filter(|(i, c)| keep(*i) && !c.starts_with("(declare-fun")).flat_map(|(_, c)| words(c)).collect();
    let mut small = String::new();
    for (i, c) in all.iter().enumerate() {
        let wanted = if c.starts_with("(assert") {
            keep(i)
        } else if let Some(d) = c.strip_prefix("(declare-fun") {
            words(d).next().is_some_and(|n| needed.contains(n))
        } else {
            true
        };
        if wanted {
            small.push_str(c);
            small.push('\n');
        }
    }
    let (out, cpu) = ask(solver, &small, place, kill);
    row.small = (if out.contains("(error") { "error".into() } else { answer(&out).into() }, cpu);
    row
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (mut dir, mut file, mut every, mut par, mut kill, mut solver) = (String::new(), String::new(), 1, 8, 130.0, String::new());
    let mut i = 0;
    while i < args.len() {
        let value = || args[i + 1].clone();
        match args[i].as_str() {
            "--questions" => dir = value(),
            "--out" => file = value(),
            "--every" => every = value().parse().unwrap(),
            "--par" => par = value().parse().unwrap(),
            "--kill" => kill = value().parse().unwrap(),
            s => {
                solver = s.to_string();
                i += 1;
                continue;
            }
        }
        i += 2;
    }
    let mut files: Vec<PathBuf> = fs::read_dir(&dir).unwrap().filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "smt2")).collect();
    files.sort();
    let files: Vec<PathBuf> = files.into_iter().step_by(every).collect();
    let (next, rows) = (AtomicUsize::new(0), Mutex::new(vec![]));
    thread::scope(|s| {
        for k in 0..par {
            let (next, rows, files, solver) = (&next, &rows, &files, &solver);
            let place = env::temp_dir().join(format!("cores-{}-{k}.smt2", std::process::id()));
            s.spawn(move || {
                while let Some(f) = files.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let r = one(solver, f, &place, kill);
                    rows.lock().unwrap().push(r);
                }
                let _ = fs::remove_file(&place);
            });
        }
    });
    let mut rows = rows.into_inner().unwrap();
    rows.sort_by(|a, b| a.id.cmp(&b.id));
    let mut t = String::from("question\taxioms\tused\twhole\ts\tnamed\ts\tonly the used ones\ts\n");
    for r in &rows {
        t.push_str(&format!("{}\t{}\t{}\t{}\t{:.4}\t{}\t{:.4}\t{}\t{:.4}\n", r.id, r.axioms, r.used, r.whole.0, r.whole.1, r.named.0, r.named.1, r.small.0, r.small.1));
    }
    fs::write(&file, t).unwrap();
    let proved: Vec<&Row> = rows.iter().filter(|r| r.whole.0 == "unsat").collect();
    let again: Vec<&&Row> = proved.iter().filter(|r| r.small.0 == "unsat").collect();
    let sum = |v: &[&&Row], g: fn(&Row) -> f64| v.iter().map(|r| g(r)).sum::<f64>();
    let mut ratios: Vec<f64> = again.iter().map(|r| r.whole.1 / r.small.1.max(1e-4)).collect();
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let mut used: Vec<usize> = again.iter().map(|r| r.used).collect();
    used.sort_unstable();
    let mut axioms: Vec<usize> = again.iter().map(|r| r.axioms).collect();
    axioms.sort_unstable();
    println!("{dir}: {} questions, {} proved as written ({:.1} s); with names {} ({:.1} s); with only the axioms used {}", rows.len(), proved.len(), proved.iter().map(|r| r.whole.1).sum::<f64>(), proved.iter().filter(|r| r.named.0 == "unsat").count(), proved.iter().map(|r| r.named.1).sum::<f64>(), again.len());
    if again.is_empty() {
        return;
    }
    let (a, b) = (sum(&again, |r| r.whole.1), sum(&again, |r| r.small.1));
    println!("  over those {}: {a:.1} s as written, {b:.1} s with only the axioms used = {:.1}x; for one question: median {:.1}x, 10th {:.1}x, slower {}; axioms: median {} of {}", again.len(), a / b, ratios[ratios.len() / 2], ratios[ratios.len() / 10], ratios.iter().filter(|r| **r < 1.0).count(), used[used.len() / 2], axioms[axioms.len() / 2]);
}
