//! Checks the Z3 inside of sDafny against the official program, with whole sessions: all that Boogie writes to one Z3 from its start to its end.
//!
//!     sessions break DIR OUT N SEED                 N of them with mistakes put in: wrong commands and options, brackets too many or too few, commands in the wrong place
//!     sessions check LIBRARY-TEST Z3 DIR OUT        gives each session to both, and compares what they say on each of their two outputs
//!              [--par N] [--lose N] [--jump N] [--room MB] [--ahead MB] [--limit SECONDS]
//!     sessions halt LIBRARY-TEST DIR OUT N PAR     lets questions end in the middle, and looks at all that comes behind them
//!
//! To record sessions, Dafny gets this program as its solver, under the name `record`: SESSIONS_Z3 is the official Z3 and SESSIONS_DIR the directory for the files.
//!
//!     ln -s sessions record && SESSIONS_Z3=.../z3-4.12.1 SESSIONS_DIR=DIR dafny verify --solver-path ./record FILE.dfy
//!
//! LIBRARY-TEST is z3/tests/library.c with both libraries. With `--lose 3` each third piece of text goes to the second build on purpose, with `--jump 3` out of the middle of one, and with `--room 24` the first one has only 24 MB. With `--ahead 4` the second one begins as soon as the first one has 4 MB, and if that one gets full, its answer counts.
//! `halt` looks at questions that end when their time is over, in the middle of something: each third one does after N looks at the time, and all that comes behind has to stay the same.
//! `--limit` ends a session that takes longer. Where the official program does, there is nothing to compare.
//! `break` also puts text between two commands that begins no command. The library refuses that, with exit code 70: Boogie never writes it.
//! A question that ends at its time limit can end elsewhere with each run. So a session that differs is asked again, both ways, and `check` says whether the official program is the same twice.
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

fn die(why: &str) -> ! {
    eprintln!("sessions: {why}");
    exit(1)
}

/// Stands between Boogie and Z3, and writes down what goes to Z3.
fn record() -> ! {
    let z3 = env::var("SESSIONS_Z3").unwrap_or_else(|_| die("SESSIONS_Z3 is the official Z3"));
    let args: Vec<String> = env::args().skip(1).collect();
    if !args.iter().any(|a| a == "-in") {
        let s = Command::new(z3).args(&args).status().unwrap();
        exit(s.code().unwrap_or(134))
    }
    let dir = env::var("SESSIONS_DIR").unwrap_or_else(|_| die("SESSIONS_DIR is the directory for the files"));
    let mut file = fs::File::create(Path::new(&dir).join(format!("{}.smt2", std::process::id()))).unwrap();
    let mut z = Command::new(z3).args(&args).stdin(Stdio::piped()).spawn().unwrap();
    let mut to = z.stdin.take().unwrap();
    thread::spawn(move || {
        let mut b = vec![0; 1 << 16];
        while let Ok(n) = std::io::stdin().lock().read(&mut b) {
            if n == 0 || file.write_all(&b[..n]).is_err() || to.write_all(&b[..n]).is_err() {
                break;
            }
        }
    });
    exit(z.wait().unwrap().code().unwrap_or(134))
}

/// Numbers that are the same for the same seed.
struct Random(u64);
impl Random {
    fn below(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        ((self.0 >> 11) % n as u64) as usize
    }
}
const WRONG: [&str; 74] = [
    "(set-option :no.such.option 1)", "(set-option :smt.no_such 1)", "(set-option :smt.mbqi 7)", "(assert (= 1 true))", "(assert (foo 1))", "(declare-fun f (Nope) Int)",
    "(assert (forall ((x Int)) (! (> x 0) :pattern ((and (> x 0) (> x 1))))))", "(assert (forall ((x Int)) (! (> x 0) :pattern ((not (> x 0))))))", "(assert (forall ((x Int)) (! (> x 0) :pattern (x))))",
    "(assert (forall ((x Int) (y Int)) (! (> x y) :pattern ((+ x 1)))))", "(assert (let ((a 1) (a 2)) (= a 1)))", "(assert)", "(assert true false)", "(declare-const Q Int) (declare-const Q Bool)", "(define-fun g ((x Int)) Bool x)",
    "(set-option :rlimit 1000)", "(set-option :smt.random_seed 5)", "(set-option :produce-unsat-cores true)", "(set-option :global-declarations true)", "(set-logic ALL)", "(set-logic QF_LIA)", "(push)", "(push 1)", "(push 2)", "(pop)", "(pop 1)", "(pop 2)", "(pop 100)",
    "(check-sat)", "(check-sat-assuming (true))", "(get-info :reason-unknown)", "(get-info :rlimit)", "(get-info :no-such)", "(get-model)", "(get-proof)", "(get-unsat-core)", "(get-value (1))", "(get-assertions)", "(echo \"a b\")", "(echo \"two\nlines\")",
    "(simplify (+ 1 2))", "(eval 1)", "(reset-assertions)", "(reset)", "(exit)", "(foo)", "()", "(", ")", "))", "((", "abc", "123", "\"text\"", "|name|", "; a comment", "(set-info :status sat)", "(set-info :status unsat)", "(set-info :status maybe)",
    "(declare-datatypes ((L 0)) (((nil) (cons (hd Int) (tl L)))))", "(declare-datatypes ((L 1)) ((par (T) ((nil) (cons (hd T))))))", "(declare-sort S 0)", "(declare-sort S 1)", "(define-sort W () Int)", "(assert (! true :named a1))", "(assert (! false :named a2))",
    "(set-option :print-success true)", "(set-option :print-success false)", "(set-option :smtlib2_compliant true)", "(set-option :error-behavior immediate-exit)", "(set-option :memory_max_size 100)", "(assert (= 1 \"x\"))", "(declare-fun |a b| () Int)", "#x12",
];
/// Whole sessions, but not more than a few questions of each.
fn broken(dir: &Path, out: &Path, n: usize, seed: u64) {
    fs::create_dir_all(out).unwrap();
    let all = list(dir);
    let mut r = Random(seed.max(1));
    for _ in 0..20 {
        r.below(2);
    }
    let mut made = 0;
    for _ in 0..n * 20 {
        if made == n {
            break;
        }
        let f = &all[r.below(all.len())];
        let text = String::from_utf8_lossy(&fs::read(f).unwrap()).into_owned();
        let mut lines: Vec<&str> = text.split('\n').collect();
        if let Some(end) = lines.iter().enumerate().filter(|(_, l)| **l == "(reset)").map(|(i, _)| i).nth(4) {
            lines.truncate(end);
        }
        if lines.iter().filter(|l| l.starts_with('(')).count() < 20 {
            continue;
        }
        for _ in 0..[1, 1, 2, 3, 5, 8][r.below(6)] {
            let at: Vec<usize> = lines.iter().enumerate().filter(|(_, l)| l.starts_with('(')).map(|(i, _)| i).collect();
            lines.insert(at[r.below(at.len())], WRONG[r.below(WRONG.len())]);
        }
        let name = format!("{made:05}.{}", f.file_name().unwrap().to_string_lossy());
        fs::write(out.join(name), lines.join("\n") + if r.below(2) == 0 { "" } else { "\n" }).unwrap();
        made += 1;
    }
    println!("{made} sessions with mistakes");
}

fn list(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = fs::read_dir(dir).unwrap_or_else(|e| die(&format!("{}: {e}", dir.display()))).map(|e| e.unwrap().path()).filter(|p| p.is_file()).collect();
    v.sort();
    if v.is_empty() {
        die("there are no files");
    }
    v
}
/// What the official program says on its two outputs. .NET ends a line at each of `\r\n`, `\n` and `\r`, and the test of the library writes lines like .NET.
fn official(z3: &str, f: &Path, limit: u64) -> Option<(Vec<u8>, Vec<u8>)> {
    let o = within(Command::new(z3).args(["-smt2", "-in"]).stdin(fs::File::open(f).unwrap()), limit)?;
    Some((lines(&o.0), lines(&o.1)))
}
/// What a program writes, and its exit code. None: it took longer than so many seconds, and was ended.
fn within(c: &mut Command, limit: u64) -> Option<(Vec<u8>, Vec<u8>, i32)> {
    let mut p = c.stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap_or_else(|e| die(&format!("{c:?}: {e}")));
    let (mut o, mut e) = (p.stdout.take().unwrap(), p.stderr.take().unwrap());
    let all = |r: &mut dyn Read| {
        let mut v = vec![];
        let _ = r.read_to_end(&mut v);
        v
    };
    thread::scope(|s| {
        let (o, e) = (s.spawn(move || all(&mut o)), s.spawn(move || all(&mut e)));
        let from = Instant::now();
        let mut pause = 1;
        let code = loop {
            if let Some(s) = p.try_wait().unwrap() {
                break Some(s.code().unwrap_or(-1));
            }
            if from.elapsed().as_secs() >= limit {
                let _ = p.kill();
                let _ = p.wait();
                break None;
            }
            thread::sleep(Duration::from_millis(pause));
            pause = (pause * 2).min(100);
        };
        let (o, e) = (o.join().unwrap(), e.join().unwrap());
        code.map(|c| (o, e, c))
    })
}
fn lines(s: &[u8]) -> Vec<u8> {
    let mut r = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'\r' {
            r.push(b'\n');
            i += if s.get(i + 1) == Some(&b'\n') { 2 } else { 1 };
        } else {
            r.push(s[i]);
            i += 1;
        }
    }
    if r.last().is_some_and(|c| *c != b'\n') {
        r.push(b'\n');
    }
    r
}
/// What the library says, and the exit code of its test: 0, 70 if it says that it cannot do this, or -2 if it took too long.
fn ours(test: &str, f: &Path, out: &Path, how: &[(String, String)], limit: u64) -> (Vec<u8>, Vec<u8>, i32) {
    fs::create_dir_all(out).unwrap();
    let code = within(Command::new(test).arg("1").arg(out).arg(f).envs(how.iter().cloned()), limit).map_or(-2, |r| r.2);
    let name = f.file_name().unwrap().to_string_lossy().into_owned();
    let read = |n: String| fs::read(out.join(n)).unwrap_or_default();
    (read(name.clone()), read(name + ".err"), code)
}
fn check(a: &[String]) {
    let (test, z3, dir, out) = (&a[0], &a[1], Path::new(&a[2]), Path::new(&a[3]));
    let (mut par, mut how, mut limit) = (thread::available_parallelism().map_or(4, |n| n.get()), vec![], u64::MAX);
    for p in a[4..].chunks(2) {
        let [name, value] = p else { die("a number is missing") };
        match name.as_str() {
            "--par" => par = value.parse().unwrap_or_else(|_| die("--par wants a number")),
            "--limit" => limit = value.parse().unwrap_or_else(|_| die("--limit wants a number")),
            "--lose" | "--jump" | "--room" | "--ahead" => how.push((name[2..].to_uppercase(), value.clone())),
            _ => die("there is --par, --lose, --jump, --room, --ahead and --limit"),
        }
    }
    let all = list(dir);
    let next = AtomicUsize::new(0);
    let count: Mutex<BTreeMap<&str, usize>> = Mutex::new(BTreeMap::new());
    thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(f) = all.get(i) else { break };
                let name = f.file_name().unwrap().to_string_lossy();
                let x = official(z3, f, limit);
                // With twice the time: how long something takes is not what this looks at.
                let y = if x.is_none() { (vec![], vec![], 0) } else { ours(test, f, out, &how, limit.saturating_mul(2)) };
                let Some(x) = x else {
                    *count.lock().unwrap().entry("long").or_default() += 1;
                    continue;
                };
                let what = if y.2 == 70 {
                    "refused"
                } else if y.2 != 0 {
                    println!("ENDED {name}");
                    "ended"
                } else if (&x.0, &x.1) == (&y.0, &y.1) {
                    "same"
                } else {
                    // Once more, both.
                    let (x2, y2) = (official(z3, f, limit), ours(test, f, out, &how, limit.saturating_mul(2)));
                    if x2 != Some(x.clone()) {
                        println!("not the same twice with the official program: {name}");
                        "varies"
                    } else if (&x.0, &x.1) == (&y2.0, &y2.1) {
                        println!("the same the second time: {name}");
                        "second"
                    } else {
                        println!("DIFFERENT {name}");
                        fs::write(out.join(format!("{name}.official")), &x.0).unwrap();
                        fs::write(out.join(format!("{name}.official.err")), &x.1).unwrap();
                        "different"
                    }
                };
                *count.lock().unwrap().entry(what).or_default() += 1;
            });
        }
    });
    let c = count.into_inner().unwrap();
    let n = |k: &str| c.get(k).copied().unwrap_or(0);
    println!("{} sessions: {} the same, {} the same the second time, {} not the same twice with the official program, {} refused with a message, {} longer than the limit with the official program, {} different, {} ended", all.len(), n("same"), n("second"), n("varies"), n("refused"), n("long"), n("different"), n("ended"));
    if n("different") + n("ended") > 0 {
        exit(1)
    }
}

/// A question can end in the middle when its time is over, see `sdz_stop` in z3/bridge/bridge.c. Here each third one ends after Z3 has looked at the time `n` times. Everything behind it has to be what it is when no question ends.
fn halt(test: &str, dir: &Path, out: &Path, n: &str, par: usize) {
    let all = list(dir);
    let (next, sum, bad) = (AtomicUsize::new(0), AtomicUsize::new(0), AtomicUsize::new(0));
    let ways: [&[(&str, &str)]; 3] = [&[], &[("LOSE", "1")], &[("AHEAD", "1"), ("ROOM", "24")]];
    let name = |l: &str| l == "(:name \"Z3\")";
    thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| loop {
                let i = next.fetch_add(1, Ordering::Relaxed);
                let Some(f) = all.get(i / ways.len()) else { break };
                let how: Vec<(String, String)> = ways[i % ways.len()].iter().map(|(a, b)| (a.to_string(), b.to_string())).collect();
                let run = |how: &[(String, String)], d: &str| {
                    let r = ours(test, f, &out.join(format!("{d}{}", i % ways.len())), how, u64::MAX);
                    (String::from_utf8_lossy(&r.0).lines().filter(|l| !l.starts_with("WARNING")).map(|l| l.to_string()).collect::<Vec<_>>(), r.2)
                };
                let plain = run(&how, "plain");
                let halted = run(&[how, vec![("HALT".into(), n.into())]].concat(), "halted");
                let (a, b) = (&plain.0, &halted.0);
                let (mut i, mut j, mut wrong) = (0, 0, plain.1 != 0 || halted.1 != 0);
                while !wrong && i < a.len() && j < b.len() {
                    if a[i] == b[j] || (a[i].starts_with("(:rlimit") && b[j].starts_with("(:rlimit")) {
                        (i, j) = (i + 1, j + 1);
                    } else if b[j] == "unknown" && ["sat", "unsat", "unknown"].contains(&a[i].as_str()) {
                        // This one has ended. What Boogie asks next is the name.
                        i += a[i..].iter().position(|l| name(l)).unwrap_or(a.len() - i);
                        j += b[j..].iter().position(|l| name(l)).unwrap_or(b.len() - j);
                        sum.fetch_add(1, Ordering::Relaxed);
                    } else {
                        wrong = true;
                    }
                }
                if wrong || (i < a.len()) != (j < b.len()) {
                    bad.fetch_add(1, Ordering::Relaxed);
                    println!("DIFFERENT {} in line {j}", f.display());
                }
            });
        }
    });
    println!("{} sessions in {} ways: {} questions have ended in the middle, {} sessions are different behind one", all.len(), ways.len(), sum.into_inner(), bad.load(Ordering::Relaxed));
    if bad.into_inner() > 0 {
        exit(1)
    }
}

fn main() {
    if Path::new(&env::args().next().unwrap()).file_name().is_some_and(|n| n == "record") {
        record()
    }
    let a: Vec<String> = env::args().skip(1).collect();
    match a.first().map(|s| s.as_str()) {
        Some("break") if a.len() == 5 => broken(Path::new(&a[1]), Path::new(&a[2]), a[3].parse().unwrap(), a[4].parse().unwrap()),
        Some("check") if a.len() >= 5 => check(&a[1..]),
        Some("halt") if a.len() == 6 => halt(&a[1], Path::new(&a[2]), Path::new(&a[3]), &a[4], a[5].parse().unwrap()),
        _ => die("sessions break DIR OUT N SEED | check LIBRARY-TEST Z3 DIR OUT [--par N] [--lose N] [--jump N] [--room MB] [--ahead MB] [--limit SECONDS] | halt LIBRARY-TEST DIR OUT N PAR"),
    }
}
