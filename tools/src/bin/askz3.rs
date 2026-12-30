//! askz3: gives a set of recorded questions to one or more solvers and writes down what each one cost and answered.
//!
//! askz3 run --questions DIR --out FILE.tsv [--par N] [--cpus A-B] [--limit N] [--every K] [--kill SECS] [--load] SOLVER...
//!   All solvers get a question one after the other on the same processor, in turns, so that noise hits them alike.
//!   --load   also runs the first solver on the question without its (check-sat): the cost of only reading it
//!   --every K  every K-th question only;  SOLVER may carry options, separated by blanks
//! askz3 sum FILE.tsv   totals per solver, how many answers and searches are the same as the first solver's
//!
//! The search counts as the same if the answer, rlimit-count, conflicts and quant-instantiations are the same.

use std::collections::BTreeMap;
use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Instant;

#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Timeval { sec: i64, usec: i64 }
#[repr(C)]
#[derive(Clone, Copy, Default)]
struct Rusage { utime: Timeval, stime: Timeval, maxrss: i64, rest: [i64; 13] }
extern "C" { fn wait4(pid: i32, status: *mut i32, options: i32, ru: *mut Rusage) -> i32; }

#[derive(Clone, Default)]
struct Got { answer: String, cpu: f64, wall: f64, rss: f64, rlimit: String, conflicts: String, inst: String, check: f64 }

fn ask(solver: &str, file: &str, cpu: Option<usize>, kill: f64) -> Got {
    let mut words: Vec<String> = vec![];
    if let Some(c) = cpu { words.extend(["taskset".into(), "-c".into(), c.to_string()]); }
    words.extend(["timeout".into(), "-s".into(), "KILL".into(), format!("{kill}")]);
    words.extend(solver.split(' ').filter(|x| !x.is_empty()).map(|x| x.to_string()));
    words.push("-st".into());
    words.push(file.to_string());
    let t = Instant::now();
    let mut c = match Command::new(&words[0]).args(&words[1..]).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn() {
        Ok(c) => c,
        Err(e) => return Got { answer: format!("no start: {e}"), ..Default::default() },
    };
    let mut text = String::new();
    let mut raw = vec![];
    let _ = c.stdout.take().unwrap().read_to_end(&mut raw);
    text.push_str(&String::from_utf8_lossy(&raw));
    let (mut st, mut ru) = (0, Rusage::default());
    unsafe { wait4(c.id() as i32, &mut st, 0, &mut ru) };
    let mut g = Got { wall: t.elapsed().as_secs_f64(), ..Default::default() };
    g.cpu = (ru.utime.sec + ru.stime.sec) as f64 + (ru.utime.usec + ru.stime.usec) as f64 / 1e6;
    g.rss = ru.maxrss as f64 / 1024.0;
    for l in text.lines() {
        let l = l.trim();
        if g.answer.is_empty() && matches!(l, "sat" | "unsat" | "unknown" | "timeout") { g.answer = l.to_string(); }
        let l = l.trim_start_matches('(');
        let v = |k: &str| l.strip_prefix(k).filter(|r| r.starts_with(' ')).map(|r| r.trim().trim_end_matches(')').to_string());
        if let Some(x) = v(":rlimit-count") { g.rlimit = x; }
        if let Some(x) = v(":conflicts") { g.conflicts = x; }
        if let Some(x) = v(":quant-instantiations") { g.inst = x; }
        if let Some(x) = v(":time") { g.check = x.parse().unwrap_or(0.0); }
    }
    if g.answer.is_empty() { g.answer = if st != 0 { format!("exit {}", if st & 0x7f == 0 { (st >> 8) & 0xff } else { -(st & 0x7f) }) } else { "none".into() }; }
    g
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    match a.first().map(|x| x.as_str()) {
        Some("run") => run(&a[1..]),
        Some("sum") => for f in &a[1..] { sum(f) },
        _ => eprintln!("run | sum"),
    }
}

/// The same question with its axioms in another order (`--shuffle K`): first everything in front of `(push 1)` that is no
/// axiom, then the axioms. Order 0 keeps the axioms as they are, so it shows what moving the declarations alone does.
fn reorder(t: &str, order: u64, question: u64) -> String {
    let (head, rest) = t.split_at(t.find("(push 1)\n").unwrap_or(0));
    let (mut other, mut axioms) = (String::new(), vec![]);
    let (mut depth, mut start, mut string, mut bar, mut comment) = (0i32, 0usize, false, false, false);
    for (i, c) in head.char_indices() {
        if comment {
            comment = c != '\n';
            continue;
        }
        match c {
            '"' if !bar => string = !string,
            '|' if !string => bar = !bar,
            ';' if !string && !bar => comment = true,
            '(' if !string && !bar => {
                if depth == 0 { start = i; }
                depth += 1;
            }
            ')' if !string && !bar => {
                depth -= 1;
                if depth == 0 {
                    let command = &head[start..=i];
                    if command.starts_with("(assert") { axioms.push(command); } else { other.push_str(command); other.push('\n'); }
                }
            }
            _ => {}
        }
    }
    if order > 0 {
        let mut x = 0x9E37_79B9_7F4A_7C15u64.wrapping_mul(order * 1_000_003 + question + 1) | 1;
        for i in (1..axioms.len()).rev() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            axioms.swap(i, (x % (i as u64 + 1)) as usize);
        }
    }
    other.push_str(&axioms.join("\n"));
    other.push('\n');
    other + rest
}

/// What the other orders did to the questions that the first solver proves as they were written.
fn orders(all: &BTreeMap<String, BTreeMap<String, Got>>, first: &str) {
    let names: Vec<String> = (0..100).map(|v| format!("order {v}")).filter(|k| all.values().any(|m| m.contains_key(k))).collect();
    if names.len() < 2 { return; }
    println!("  the same questions with their axioms in another order, {first}");
    for k in &names {
        let (mut cpu, mut lost, mut won, mut same) = (0.0, 0, 0, 0);
        for m in all.values() {
            let (Some(x), Some(y)) = (m.get(first), m.get(k)) else { continue };
            cpu += y.cpu;
            lost += usize::from(x.answer == "unsat" && y.answer != "unsat");
            won += usize::from(x.answer != "unsat" && y.answer == "unsat");
            same += usize::from(x.answer == y.answer && x.rlimit == y.rlimit);
        }
        println!("     {k}: CPU {cpu:.1} s, no longer proved {lost}, newly proved {won}, the same work {same}");
    }
    let (mut proved, mut fragile, mut ratios) = (0, vec![], vec![]);
    for (id, m) in all {
        if m.get(first).is_none_or(|x| x.answer != "unsat") { continue; }
        proved += 1;
        let v: Vec<&Got> = names[1..].iter().filter_map(|k| m.get(k)).collect();
        if v.iter().any(|g| g.answer != "unsat") { fragile.push(id.clone()); continue; }
        let work: Vec<f64> = v.iter().map(|g| g.rlimit.parse().unwrap_or(1.0)).collect();
        ratios.push(work.iter().copied().fold(0.0, f64::max) / work.iter().copied().fold(f64::MAX, f64::min).max(1.0));
    }
    ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
    let at = |p: f64| ratios.get(((ratios.len() as f64 * p) as usize).min(ratios.len().saturating_sub(1))).copied().unwrap_or(0.0);
    println!("     proved as written {proved}, of these not proved in at least one other order: {}; most against least work over the rest: median {:.2}x, 90th {:.2}x, 99th {:.2}x, max {:.1}x", fragile.len(), at(0.5), at(0.9), at(0.99), at(1.0));
    println!("     {:?}", fragile.iter().take(8).collect::<Vec<_>>());
}

fn run(a: &[String]) {
    let (mut dir, mut out, mut par, mut cpus, mut limit, mut every, mut kill, mut load) = (String::new(), String::new(), 1usize, None, usize::MAX, 1usize, 120.0, false);
    let mut shuffle = 0usize;
    let mut solvers: Vec<String> = vec![];
    let mut i = 0;
    while i < a.len() {
        let n = a.get(i + 1).cloned().unwrap_or_default();
        match a[i].as_str() {
            "--questions" => { dir = n; i += 1 }
            "--out" => { out = n; i += 1 }
            "--par" => { par = n.parse().unwrap(); i += 1 }
            "--limit" => { limit = n.parse().unwrap(); i += 1 }
            "--every" => { every = n.parse().unwrap(); i += 1 }
            "--kill" => { kill = n.parse().unwrap(); i += 1 }
            "--cpus" => { let (x, y) = n.split_once('-').unwrap(); cpus = Some((x.parse::<usize>().unwrap(), y.parse::<usize>().unwrap())); i += 1 }
            "--shuffle" => { shuffle = n.parse().unwrap(); i += 1 }
            "--load" => load = true,
            s => solvers.push(s.to_string()),
        }
        i += 1;
    }
    let mut files: Vec<PathBuf> = fs::read_dir(&dir).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|x| x == "smt2")).collect();
    files.sort();
    let files: Vec<PathBuf> = files.into_iter().step_by(every).take(limit).collect();
    let next = AtomicUsize::new(0);
    let rows: Mutex<Vec<(usize, String)>> = Mutex::new(vec![]);
    let t = Instant::now();
    std::thread::scope(|s| {
        for k in 0..par {
            let (next, rows, files, solvers) = (&next, &rows, &files, &solvers);
            s.spawn(move || {
                let cpu = cpus.map(|(x, y)| { assert!(x + k <= y); x + k });
                let tmp = std::env::temp_dir().join(format!("askz3-{}-{k}.smt2", std::process::id()));
                loop {
                    let n = next.fetch_add(1, Ordering::SeqCst);
                    if n >= files.len() { break; }
                    let f = files[n].to_str().unwrap();
                    let size = fs::metadata(f).map(|m| m.len()).unwrap_or(0);
                    let mut line = String::new();
                    let id = files[n].file_stem().unwrap().to_str().unwrap();
                    let mut put = |name: &str, g: &Got| line.push_str(&format!("{id}\t{size}\t{name}\t{}\t{:.4}\t{:.4}\t{:.1}\t{}\t{}\t{}\t{:.2}\n", g.answer, g.cpu, g.wall, g.rss, g.rlimit, g.conflicts, g.inst, g.check));
                    if load {
                        let text = fs::read_to_string(f).unwrap_or_default().replace("(check-sat)\n", "").replace("(get-info :rlimit)\n", "");
                        fs::write(&tmp, text).unwrap();
                        let g = ask(&solvers[0], tmp.to_str().unwrap(), cpu, kill);
                        put("LOAD", &g);
                    }
                    // another order each time, so that nobody always comes first
                    for j in 0..solvers.len() {
                        let j = (j + n) % solvers.len();
                        let g = ask(&solvers[j], f, cpu, kill);
                        put(&solvers[j], &g);
                    }
                    for v in 0..if shuffle > 0 { shuffle + 1 } else { 0 } {
                        fs::write(&tmp, reorder(&fs::read_to_string(f).unwrap_or_default(), v as u64, n as u64)).unwrap();
                        let g = ask(&solvers[0], tmp.to_str().unwrap(), cpu, kill);
                        put(&format!("order {v}"), &g);
                    }
                    let mut r = rows.lock().unwrap();
                    r.push((n, line));
                    if r.len() % 500 == 0 { eprintln!("{} of {} after {:.0} s", r.len(), files.len(), t.elapsed().as_secs_f64()); }
                }
                let _ = fs::remove_file(&tmp);
            });
        }
    });
    let mut v = rows.into_inner().unwrap();
    v.sort();
    let mut f = fs::File::create(&out).unwrap();
    writeln!(f, "#order\t{}", solvers.join("\t")).unwrap();
    for (_, l) in v { f.write_all(l.as_bytes()).unwrap(); }
    println!("{} questions in {:.0} s", files.len(), t.elapsed().as_secs_f64());
    sum(&out);
}

fn sum(file: &str) {
    let text = fs::read_to_string(file).unwrap();
    let mut order: Vec<String> = vec![];
    let mut all: BTreeMap<String, BTreeMap<String, Got>> = BTreeMap::new();
    let mut size: BTreeMap<String, f64> = BTreeMap::new();
    for l in text.lines() {
        let c: Vec<&str> = l.split('\t').collect();
        if c[0] == "#order" { order = c[1..].iter().map(|x| x.to_string()).collect(); continue; }
        if c.len() < 11 { continue; }
        let n = |i: usize| c[i].parse::<f64>().unwrap_or(0.0);
        size.insert(c[0].into(), n(1));
        all.entry(c[0].into()).or_default().insert(c[2].into(), Got { answer: c[3].into(), cpu: n(4), wall: n(5), rss: n(6), rlimit: c[7].into(), conflicts: c[8].into(), inst: c[9].into(), check: n(10) });
    }
    let total: f64 = size.values().sum();
    println!("{file}: {} questions, {:.0} MB of text, {:.0} KB each", all.len(), total / 1e6, total / 1e3 / all.len().max(1) as f64);
    let first = order[0].clone();
    let load: f64 = all.values().filter_map(|m| m.get("LOAD")).map(|g| g.cpu).sum();
    if load > 0.0 { println!("  only reading them, {first}: {load:.1} s"); }
    for s in &order {
        let (mut cpu, mut n, mut same, mut search, mut killed) = (0.0, 0, 0, 0, 0);
        let mut ratios: Vec<f64> = vec![];
        let mut answers: BTreeMap<String, usize> = BTreeMap::new();
        let (mut base, mut ours) = (0.0, 0.0);
        let mut other = vec![];
        for (id, m) in &all {
            let (Some(x), Some(y)) = (m.get(&first), m.get(s)) else { continue };
            n += 1;
            cpu += y.cpu;
            *answers.entry(y.answer.clone()).or_default() += 1;
            if y.answer == "exit -9" { killed += 1; }
            if x.answer == y.answer { same += 1; } else { other.push(format!("{id}: {} | {}", x.answer, y.answer)); }
            if x.answer == y.answer && x.rlimit == y.rlimit && x.conflicts == y.conflicts && x.inst == y.inst { search += 1; base += x.cpu; ours += y.cpu; ratios.push(y.cpu / x.cpu.max(1e-4)); }
        }
        ratios.sort_by(|a, b| a.partial_cmp(b).unwrap());
        println!("  {s}\n     CPU {cpu:.1} s, answers {answers:?}, killed {killed}; same answer as the first {same} of {n}, same search {search}; over those {:.1} against {:.1} s = {:.3}x, median {:.3}x", ours, base, ours / base.max(1e-9), ratios.get(ratios.len() / 2).copied().unwrap_or(0.0));
        for o in other.iter().take(5) { println!("       {o}"); }
    }
    orders(&all, &first);
}
