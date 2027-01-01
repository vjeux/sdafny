//! written: do two programs write the same files? For the commands that make something: `translate`, `build`, `format`, `doc`, `extract` and others.
//!
//! written --jobs JOBS.tsv --base DIR --work DIR --out DIR [--par N] [--timeout SECS] [--again] -- FIRST -- SECOND
//!   JOBS.tsv: id <TAB> directory in the base <TAB> argument <TAB> argument ...
//!   Each command runs in a copy of its directory (`--alone`: with only the files that the arguments name), first with one
//!   program and then with the other, in the same place. So the names of files in the texts are the same, too.
//!   Compared are the exit code, what is printed, and every file that is new, changed or gone. Of a zip file (`.jar`, `.doo`)
//!   that is the names, sizes and checksums of what is in it: the times in it are never the same.
//!   `--again`: when they differ, the first program runs once more. What it does not do the same twice is counted apart.
//!   `--keep`: the directories of commands that differ stay in the work directory, as JOB/first and JOB/second.
//!
//! OUT/results.tsv: id, what differs (`same`, `exit`, `text`, `files`, `refused` for exit code 70, `twice`), exit codes, seconds of both.
//! OUT/JOB.txt: how they differ.

use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io::Write;
#[cfg(unix)]
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

type Files = BTreeMap<String, Vec<u8>>;

struct Answer {
    exit: i32,
    out: Vec<u8>,
    err: Vec<u8>,
    files: Files,
    secs: f64,
}

/// What is in a zip file, by its list at the end: a line for each file with its name, checksum and size. Nothing for other files.
fn packed(d: &[u8]) -> Option<Vec<u8>> {
    let n = |at: usize, k: usize| (0..k).fold(0usize, |r, i| r | (d[at + i] as usize) << (8 * i));
    if !d.starts_with(b"PK") || d.len() < 22 {
        return None;
    }
    let end = (0..=d.len() - 22).rev().take(65536).find(|&i| d[i..].starts_with(b"PK\x05\x06"))?;
    let (count, mut at) = (n(end + 10, 2), n(end + 16, 4));
    let mut s = vec![];
    for _ in 0..count {
        if at + 46 > d.len() || !d[at..].starts_with(b"PK\x01\x02") {
            return None;
        }
        let name = d.get(at + 46..at + 46 + n(at + 28, 2))?;
        s.extend_from_slice(name);
        s.extend(format!(" {:08x} {}\n", n(at + 16, 4), n(at + 24, 4)).bytes());
        at += 46 + n(at + 28, 2) + n(at + 30, 2) + n(at + 32, 2);
    }
    Some(s)
}

/// All files below a directory, without following links to directories.
fn files(d: &Path, top: &Path, r: &mut Files) {
    let Ok(l) = fs::read_dir(d) else { return };
    for e in l.flatten() {
        let p = e.path();
        let Ok(t) = e.file_type() else { continue };
        if t.is_dir() {
            files(&p, top, r);
        } else if t.is_file() {
            let d = fs::read(&p).unwrap_or_default();
            // Python's own copy of a module has a time in it.
            if p.extension().is_some_and(|e| e == "pyc") {
                continue;
            }
            r.insert(p.strip_prefix(top).unwrap().to_string_lossy().into(), packed(&d).unwrap_or(d));
        }
    }
}
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).into_iter().flatten().flatten() {
        let (p, q) = (e.path(), to.join(e.file_name()));
        match e.file_type() {
            Ok(t) if t.is_dir() => copy(&p, &q),
            Ok(t) if t.is_file() => {
                let _ = fs::copy(&p, &q);
            }
            _ => {}
        }
    }
}

fn run(program: &[String], args: &[String], dir: &Path, before: &Files, timeout: f64, scratch: &Path) -> Answer {
    let (o, e) = (scratch.join("out"), scratch.join("err"));
    let t = Instant::now();
    let mut c = Command::new(&program[0]);
    c.args(&program[1..]).args(args).current_dir(dir).stdin(Stdio::null()).stdout(File::create(&o).unwrap()).stderr(File::create(&e).unwrap());
    #[cfg(unix)]
    c.process_group(0);
    let mut c = c.spawn().unwrap_or_else(|x| panic!("{}: {x}", program[0]));
    let exit = loop {
        if let Some(s) = c.try_wait().unwrap() {
            break s.code().unwrap_or(-2);
        }
        if t.elapsed().as_secs_f64() > timeout {
            // With all that it has started.
            let _ = if cfg!(windows) { Command::new("taskkill").args(["/F", "/T", "/PID", &c.id().to_string()]).status() } else { Command::new("kill").args(["-9", "--", &format!("-{}", c.id())]).status() };
            let _ = c.wait();
            break -1000;
        }
        std::thread::sleep(Duration::from_millis(3));
    };
    let secs = t.elapsed().as_secs_f64();
    let mut now = Files::new();
    files(dir, dir, &mut now);
    // What was there before and is still the same says nothing.
    let mut changed = Files::new();
    for (k, v) in &now {
        if before.get(k) != Some(v) {
            changed.insert(k.clone(), v.clone());
        }
    }
    for k in before.keys() {
        if !now.contains_key(k) {
            changed.insert(k.clone(), b"(gone)".to_vec());
        }
    }
    Answer { exit, out: fs::read(&o).unwrap_or_default(), err: fs::read(&e).unwrap_or_default(), files: changed, secs }
}

/// The first line that differs.
fn first(a: &[u8], b: &[u8]) -> String {
    let (x, y) = (String::from_utf8_lossy(a), String::from_utf8_lossy(b));
    let cut = |s: &str| s.chars().take(300).collect::<String>();
    let (mut i, mut j) = (x.split('\n'), y.split('\n'));
    let mut n = 1;
    loop {
        match (i.next(), j.next()) {
            (None, None) => return "nothing".into(),
            (p, q) if p != q => return format!("line {n}:\n< {}\n> {}\n", p.map_or("(end)".into(), cut), q.map_or("(end)".into(), cut)),
            _ => n += 1,
        }
    }
}
fn differences(a: &Answer, b: &Answer) -> (Vec<&'static str>, String) {
    let (mut kinds, mut s) = (vec![], String::new());
    if a.exit != b.exit {
        kinds.push("exit");
        s += &format!("exit codes {} and {}\n", a.exit, b.exit);
    }
    for (n, x, y) in [("output", &a.out, &b.out), ("errors", &a.err, &b.err)] {
        if x != y {
            if !kinds.contains(&"text") {
                kinds.push("text");
            }
            s += &format!("{n}, {}", first(x, y));
        }
    }
    let mut names: Vec<&String> = a.files.keys().chain(b.files.keys()).collect();
    names.sort();
    names.dedup();
    for n in names {
        let how = match (a.files.get(n), b.files.get(n)) {
            (Some(x), Some(y)) if x == y => continue,
            (Some(x), Some(y)) => first(x, y),
            (Some(_), None) => "only the first one writes it\n".into(),
            _ => "only the second one writes it\n".into(),
        };
        if !kinds.contains(&"files") {
            kinds.push("files");
        }
        s += &format!("file {n}, {how}");
    }
    (kinds, s)
}

fn main() {
    let a: Vec<String> = std::env::args().skip(1).collect();
    let opt = |n: &str| a.iter().position(|x| x == n).map(|i| a[i + 1].clone());
    let flag = |n: &str| a.iter().take_while(|x| *x != "--").any(|x| x == n);
    let mut parts = a.split(|x| x == "--").skip(1).map(|x| x.to_vec());
    let (one, two) = (parts.next().expect("-- FIRST"), parts.next().expect("-- SECOND"));
    let path = |n: &str| PathBuf::from(opt(n).unwrap_or_else(|| panic!("{n}?")));
    let (base, work, out) = (path("--base"), path("--work"), path("--out"));
    let par: usize = opt("--par").map_or(8, |x| x.parse().unwrap());
    let timeout: f64 = opt("--timeout").map_or(300.0, |x| x.parse().unwrap());
    let (again, keep, alone) = (flag("--again"), flag("--keep"), flag("--alone"));
    fs::create_dir_all(&out).unwrap();
    let text = fs::read_to_string(opt("--jobs").expect("--jobs")).unwrap();
    let jobs: Vec<Vec<String>> = text.lines().filter(|l| !l.is_empty()).map(|l| l.split('\t').map(String::from).collect()).collect();
    let next = AtomicUsize::new(0);
    let rows = Mutex::new(BTreeMap::new());
    std::thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| loop {
                let k = next.fetch_add(1, Ordering::Relaxed);
                let Some(j) = jobs.get(k) else { break };
                let safe: String = j[0].chars().map(|c| if c.is_ascii_alphanumeric() || "._-".contains(c) { c } else { '_' }).collect();
                let top = work.join(format!("{k}"));
                let _ = fs::remove_dir_all(&top);
                let from = base.join(&j[1]);
                let (place, scratch) = (top.join("at"), top.join("scratch"));
                fs::create_dir_all(&scratch).unwrap();
                let fresh = || {
                    let _ = fs::remove_dir_all(&place);
                    if alone {
                        fs::create_dir_all(&place).unwrap();
                        for x in &j[2..] {
                            if from.join(x).is_file() {
                                if let Some(p) = place.join(x).parent() {
                                    let _ = fs::create_dir_all(p);
                                }
                                let _ = fs::copy(from.join(x), place.join(x));
                            }
                        }
                    } else {
                        copy(&from, &place);
                    }
                    let mut b = Files::new();
                    files(&place, &place, &mut b);
                    b
                };
                let args = &j[2..];
                let b = fresh();
                let x = run(&one, args, &place, &b, timeout, &scratch);
                if keep {
                    let _ = fs::rename(&place, top.join("first"));
                }
                fresh();
                let y = run(&two, args, &place, &b, timeout, &scratch);
                if keep {
                    let _ = fs::rename(&place, top.join("second"));
                }
                let (mut kinds, mut how) = differences(&x, &y);
                if y.exit == 70 {
                    kinds = vec!["refused"];
                    how = String::from_utf8_lossy(&[y.out.as_slice(), y.err.as_slice()].concat()).into();
                } else if again && !kinds.is_empty() {
                    fresh();
                    let z = run(&one, args, &place, &b, timeout, &scratch);
                    let (k2, h2) = differences(&x, &z);
                    if !k2.is_empty() {
                        kinds = vec!["twice"];
                        how += &format!("\nThe first one is not the same twice:\n{h2}");
                    }
                }
                let verdict = if kinds.is_empty() { "same".into() } else { kinds.join(",") };
                if !kinds.is_empty() {
                    fs::write(out.join(format!("{safe}.txt")), format!("{}\n{how}", j.join(" "))).unwrap();
                }
                if !keep || kinds.is_empty() {
                    let _ = fs::remove_dir_all(&top);
                }
                rows.lock().unwrap().insert(k, format!("{}\t{verdict}\t{}\t{}\t{:.3}\t{:.3}\t{}", j[0], x.exit, y.exit, x.secs, y.secs, x.files.len()));
            });
        }
    });
    let rows = rows.into_inner().unwrap();
    let mut f = File::create(out.join("results.tsv")).unwrap();
    let mut count: BTreeMap<String, usize> = BTreeMap::new();
    let (mut s1, mut s2) = (0.0, 0.0);
    for r in rows.values() {
        writeln!(f, "{r}").unwrap();
        let c: Vec<&str> = r.split('\t').collect();
        *count.entry(c[1].into()).or_default() += 1;
        s1 += c[4].parse::<f64>().unwrap();
        s2 += c[5].parse::<f64>().unwrap();
    }
    println!("{} commands: {}; {s1:.0} s and {s2:.0} s", rows.len(), count.iter().map(|(k, v)| format!("{v} {k}")).collect::<Vec<_>>().join(", "));
    for r in rows.values().filter(|r| !["same", "twice"].contains(&r.split('\t').nth(1).unwrap())).take(40) {
        println!("  {}", r.split('\t').take(4).collect::<Vec<_>>().join(" "));
    }
    std::process::exit(count.keys().any(|k| k != "same" && k != "twice") as i32);
}
