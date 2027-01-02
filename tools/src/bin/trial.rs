//! Tries a program on another system: runs command lines there, and compares what they print, and their exit codes, with what was written down before.
//!
//!     trial pack JOBS BASE RESULTS IDS TO WORD...    puts the command lines together. JOBS is a list for `dafbench`, BASE where its directories lie, and RESULTS what `dafbench run` has written for
//!                                                    Dafny. Only the jobs in the file IDS come along, and the WORDs stand in front of their arguments. `PROGRAM` stands for the program, see below.
//!     trial run TRIAL PROGRAM OUT [PAR] [SECONDS]    runs them, and writes to OUT what was different
//!     trial all DIR OUT                              runs all trials that DIR has. The file `program` in each one says which program it is for, beginning in DIR.
//!                                                    A trial can also have a list `commands` instead, one in each line with tabs between the words. They run in its directory, and all have to end with exit code 0.
//!                                                    `OUT` in a word stands for the directory of this trial in OUT, and `HERE` for that in DIR.
//!
//! TO or TRIAL is a directory: `files` with the directories of the jobs, `jobs.tsv`, and `expected` with one text for each. Where the files lie is `@` in the texts.
//! It needs nothing but this file, so a machine that only has Rust can build it: `rustc -O trial.rs`.
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use std::{env, fs, thread};

fn die(why: &str) -> ! {
    eprintln!("trial: {why}");
    exit(2)
}
fn read(p: &Path) -> String {
    String::from_utf8_lossy(&fs::read(p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())))).into_owned()
}
/// On Windows a line ends with two letters, and `\\` stands between directories. What was written down comes from another system, so the texts are compared without that.
fn plain(s: String) -> String {
    if cfg!(windows) { s.replace("\r\n", "\n").replace('\\', "/") } else { s }
}
/// The whole path. Windows puts `\\?\` in front of it, which programs would show in their texts.
fn whole(p: impl AsRef<Path>) -> PathBuf {
    let p = p.as_ref();
    let r = fs::canonicalize(p).unwrap_or_else(|e| die(&format!("{}: {e}", p.display())));
    r.to_str().and_then(|s| s.strip_prefix(r"\\?\")).map_or(r.clone(), PathBuf::from)
}
fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap_or_else(|e| die(&format!("{}: {e}", from.display()))) {
        let p = e.unwrap().path();
        let t = to.join(p.file_name().unwrap());
        if p.is_dir() {
            copy(&p, &t);
        } else if p.exists() {
            fs::copy(&p, &t).unwrap();
        }
    }
}

fn pack(a: &[String]) {
    let (base, results, to) = (whole(&a[1]), Path::new(&a[2]), Path::new(&a[4]));
    let ids: HashSet<String> = read(Path::new(&a[3])).lines().map(|l| l.to_string()).collect();
    let codes: HashMap<String, String> = read(&results.join("rows.tsv")).lines().skip(1).filter_map(|l| Some((l.split('\t').next()?.to_string(), l.split('\t').nth(1)?.to_string()))).collect();
    fs::create_dir_all(to.join("expected")).unwrap();
    let mut jobs = String::new();
    let mut dirs = HashSet::new();
    for l in read(Path::new(&a[0])).lines() {
        let p: Vec<&str> = l.split('\t').collect();
        let (true, Some(code)) = (ids.contains(p[0]), codes.get(p[0])) else { continue };
        if dirs.insert(p[1].to_string()) {
            copy(&base.join(p[1]), &if p[1] == "." { to.join("files") } else { to.join("files").join(p[1]) });
        }
        let text = read(&results.join("log").join(p[0].replace('/', "~"))).replace(base.to_str().unwrap(), "@");
        fs::write(to.join("expected").join(p[0].replace('/', "~")), text).unwrap();
        let mut words = vec![p[0].to_string(), code.clone(), p[1].to_string()];
        words.extend(a[5..].iter().cloned());
        words.extend(p[2..].iter().map(|s| s.to_string()));
        jobs.push_str(&(words.join("\t") + "\n"));
    }
    fs::write(to.join("jobs.tsv"), &jobs).unwrap();
    println!("{} jobs in {} directories", jobs.lines().count(), dirs.len());
}

/// The exit code, or the number of the signal with a minus, or -999 when the time was over; and how many seconds it took.
fn one(program: &Path, words: &[&str], dir: &Path, out: &Path, limit: f64) -> (i32, f64) {
    let file = fs::File::create(out).unwrap();
    let begin = Instant::now();
    let word = |w: &str| if w == "PROGRAM" { program.display().to_string() } else { w.to_string() };
    let mut c = Command::new(word(words[0]));
    c.args(words[1..].iter().map(|w| word(w))).current_dir(dir).env("HOOK_SEED", "0").stdin(Stdio::null()).stderr(file.try_clone().unwrap()).stdout(file);
    let mut child = match c.spawn() {
        Ok(c) => c,
        Err(e) => die(&format!("{c:?}: {e}")),
    };
    loop {
        if let Some(s) = child.try_wait().unwrap() {
            #[cfg(unix)]
            let signal = std::os::unix::process::ExitStatusExt::signal(&s);
            #[cfg(not(unix))]
            let signal: Option<i32> = None;
            return (s.code().unwrap_or(-signal.unwrap_or(1000)), begin.elapsed().as_secs_f64());
        }
        if begin.elapsed().as_secs_f64() > limit {
            let _ = child.kill();
            let _ = child.wait();
            return (-999, limit);
        }
        thread::sleep(Duration::from_millis(1));
    }
}

fn all(a: &[String]) {
    let (dir, out) = (Path::new(&a[0]), Path::new(&a[1]));
    let mut l: Vec<PathBuf> = fs::read_dir(dir).unwrap_or_else(|e| die(&format!("{}: {e}", dir.display()))).map(|e| e.unwrap().path()).filter(|p| p.join("jobs.tsv").exists() || p.join("commands").exists()).collect();
    l.sort();
    let mut good = true;
    for p in l {
        if p.join("commands").exists() {
            println!("== {}", p.display());
            good &= commands(&p, &out.join(p.file_name().unwrap()));
            continue;
        }
        let program = dir.join(read(&p.join("program")).trim());
        println!("== {} with {}", p.display(), program.display());
        good &= run(&[p.clone(), program, out.join(p.file_name().unwrap())].map(|p| p.display().to_string()));
    }
    if !good {
        exit(1)
    }
}
/// Whether all of them ended well. Each one runs, also behind one that did not.
fn commands(dir: &Path, out: &Path) -> bool {
    fs::create_dir_all(out).unwrap();
    let (out, here) = (whole(out), whole(dir));
    let mut good = true;
    for l in read(&dir.join("commands")).lines().filter(|l| !l.is_empty()) {
        let words: Vec<String> = l.split('\t').map(|w| w.replace("OUT", out.to_str().unwrap()).replace("HERE", here.to_str().unwrap())).collect();
        println!("-- {}", words.join(" "));
        let begin = Instant::now();
        match Command::new(&words[0]).args(&words[1..]).current_dir(dir).stdin(Stdio::null()).status() {
            Ok(s) if s.success() => println!("-- {:.1} s", begin.elapsed().as_secs_f64()),
            Ok(s) => {
                println!("-- {s} after {:.1} s", begin.elapsed().as_secs_f64());
                good = false;
            }
            Err(e) => {
                println!("-- {e}");
                good = false;
            }
        }
    }
    good
}
/// Whether all was the same.
fn run(a: &[String]) -> bool {
    let (trial, program, out) = (whole(&a[0]), whole(&a[1]), PathBuf::from(&a[2]));
    let par = a.get(3).map_or(thread::available_parallelism().map_or(2, |n| n.get()), |n| n.parse().unwrap());
    let limit: f64 = a.get(4).map_or(120.0, |n| n.parse().unwrap());
    fs::create_dir_all(&out).unwrap();
    let out = whole(out);
    let text = read(&trial.join("jobs.tsv"));
    let jobs: Vec<Vec<&str>> = text.lines().map(|l| l.split('\t').collect()).collect();
    let files = trial.join("files");
    let (next, bad) = (AtomicUsize::new(0), AtomicUsize::new(0));
    let times = Mutex::new(vec![]);
    let begin = Instant::now();
    thread::scope(|s| {
        for _ in 0..par {
            s.spawn(|| {
                while let Some(j) = jobs.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let name = j[0].replace('/', "~");
                    let to = out.join(&name);
                    let (code, seconds) = one(&program, &j[3..], &files.join(j[2]), &to, limit);
                    times.lock().unwrap().push((seconds, j[0]));
                    let mut said = read(&to).replace(files.to_str().unwrap(), "@");
                    if cfg!(windows) {
                        // In JSON, and as an address (`file:///D:/...`), where another system has no letter for the disk.
                        let place = files.to_str().unwrap();
                        said = said.replace(&place.replace('\\', "\\\\"), "@").replace(&format!("/{}", place.replace('\\', "/")), "@");
                    }
                    let said = plain(said);
                    let want = plain(read(&trial.join("expected").join(&name)));
                    if code.to_string() == j[1] && said == want {
                        fs::remove_file(&to).unwrap();
                        continue;
                    }
                    let n = bad.fetch_add(1, Ordering::Relaxed);
                    fs::write(to.with_file_name(name.clone() + ".expected"), &want).unwrap();
                    if n < 60 {
                        let mut m = format!("DIFFERENT {}: exit code {code} for {}, {seconds:.1} s\n", j[0], j[1]);
                        let (x, y): (Vec<&str>, Vec<&str>) = (said.lines().collect(), want.lines().collect());
                        if let Some(i) = (0..x.len().max(y.len())).find(|&i| x.get(i) != y.get(i)) {
                            let cut = |l: Option<&&str>| l.map_or("(nothing)".to_string(), |l| l.chars().take(300).collect());
                            m += &format!("  line {}: {}\n  expected: {}\n", i + 1, cut(x.get(i)), cut(y.get(i)));
                        }
                        print!("{m}");
                    }
                }
            });
        }
    });
    let mut times = times.into_inner().unwrap();
    times.sort_by(|a, b| a.0.total_cmp(&b.0));
    let bad = bad.into_inner();
    println!("{} jobs, {} at a time, {:.1} s: {} the same, {bad} different", jobs.len(), par, begin.elapsed().as_secs_f64(), jobs.len() - bad);
    if let Some(m) = times.get(times.len() / 2) {
        println!("the one in the middle took {:.3} s, the longest ones {:?}", m.0, times.iter().rev().take(3).map(|t| format!("{} {:.1} s", t.1, t.0)).collect::<Vec<_>>());
    }
    bad == 0
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    match a.first().map(|s| s.as_str()) {
        Some("pack") if a.len() >= 7 => pack(&a[1..]),
        Some("run") if a.len() >= 4 => exit(if run(&a[1..]) { 0 } else { 1 }),
        Some("all") if a.len() == 3 => all(&a[1..]),
        _ => die("trial pack JOBS BASE RESULTS IDS TO WORD... | run TRIAL PROGRAM OUT [PAR] [SECONDS] | all DIR OUT"),
    }
}
