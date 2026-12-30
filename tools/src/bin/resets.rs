//! Does `(reset)` leave anything behind in Z3?
//!
//!     resets --questions DIR [--every K] [--per N | --as-asked] [--par P] SOLVER
//!
//! Dafny keeps its Z3 processes and sends `(reset)` between two questions. A cache, or a copy of Z3 for each question,
//! only gives the same answers if a question does the same in a new process as behind others. This asks each question
//! alone, and then all of them in processes that get N each, in a mixed order. It compares the answer, the resources
//! that Z3 counted, the conflicts and the instantiations.
use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::{env, fs, thread};

#[derive(Clone, PartialEq, Debug, Default)]
struct Got {
    answer: String,
    rlimit: i64,
    conflicts: String,
    instantiations: String,
}

fn field(t: &str, key: &str) -> String {
    let Some(p) = t.find(key) else { return String::new() };
    t[p + key.len()..].trim_start().chars().take_while(|c| !c.is_whitespace() && *c != ')').collect()
}

/// Sends the questions to one process, with `(reset)` between them, and gives what it said to each.
fn ask(solver: &str, questions: &[PathBuf]) -> Vec<Got> {
    let mut text = String::new();
    for q in questions {
        text.push_str(&fs::read_to_string(q).unwrap());
        text.push_str("(get-info :all-statistics)\n(echo \"@@end\")\n(pop 1)\n(reset)\n");
    }
    let mut child = Command::new(solver).args(["-smt2", "-in"]).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null()).spawn().unwrap();
    let mut input = child.stdin.take().unwrap();
    let writer = thread::spawn(move || {
        let _ = input.write_all(text.as_bytes());
    });
    let mut out = String::new();
    child.stdout.take().unwrap().read_to_string(&mut out).unwrap();
    writer.join().unwrap();
    child.wait().unwrap();
    out.split("@@end")
        .take(questions.len())
        .map(|t| {
            let answer = t.lines().map(str::trim).find(|l| matches!(*l, "sat" | "unsat" | "unknown" | "timeout")).unwrap_or("?").to_string();
            // the count starts again behind each reset
            let rlimit = field(t, ":rlimit-count").parse().unwrap_or(-1);
            Got { answer, rlimit, conflicts: field(t, ":conflicts"), instantiations: field(t, ":quant-instantiations") }
        })
        .collect()
}

fn all(solver: &str, lists: &[Vec<PathBuf>], par: usize) -> BTreeMap<PathBuf, Got> {
    let (next, out) = (AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| {
                while let Some(l) = lists.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let got = ask(solver, l);
                    out.lock().unwrap().extend(l.iter().cloned().zip(got));
                }
            });
        }
    });
    out.into_inner().unwrap()
}

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (mut dir, mut every, mut per, mut par, mut solver) = (String::new(), 1, 50, 8, String::new());
    let mut as_asked = false;
    let mut i = 0;
    while i < args.len() {
        let value = || args[i + 1].clone();
        match args[i].as_str() {
            "--questions" => dir = value(),
            "--every" => every = value().parse().unwrap(),
            "--per" => per = value().parse().unwrap(),
            "--as-asked" => {
                as_asked = true;
                i += 1;
                continue;
            }
            "--par" => par = value().parse().unwrap(),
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
    let alone = all(&solver, &files.iter().map(|f| vec![f.clone()]).collect::<Vec<_>>(), par);
    let mut mixed = files.clone();
    let mut x = 0x9E37_79B9_7F4A_7C15u64;
    for i in (1..mixed.len()).rev() {
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        mixed.swap(i, (x % (i as u64 + 1)) as usize);
    }
    let lists: Vec<Vec<PathBuf>> = if as_asked {
        // PROCESS-NUMBER.smt2: the processes that Dafny had, each with its questions in the order in which they came
        let mut by: BTreeMap<String, Vec<PathBuf>> = BTreeMap::new();
        for f in &files {
            by.entry(f.file_name().unwrap().to_string_lossy().split('-').next().unwrap().to_string()).or_default().push(f.clone());
        }
        by.into_values().collect()
    } else {
        mixed.chunks(per).map(<[_]>::to_vec).collect()
    };
    let behind = all(&solver, &lists, par);
    let different: Vec<_> = files.iter().filter(|f| alone[*f] != behind[*f]).collect();
    let answers = files.iter().filter(|f| alone[*f].answer != behind[*f].answer).count();
    println!("{dir}: {} questions, alone and {}: {} the same in everything, another answer {answers}", files.len(), if as_asked { format!("in the {} processes that Dafny had", lists.len()) } else { format!("in processes of {per}") }, files.len() - different.len());
    let mut different = different;
    different.sort_by_key(|f| alone[*f].answer == behind[*f].answer);
    for f in different.iter().take(12) {
        println!("  {}: alone {:?}\n    behind others {:?}", f.file_name().unwrap().to_string_lossy(), alone[*f], behind[*f]);
    }
}
