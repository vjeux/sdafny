//! corpus: downloads the Dafny programs that sources.tsv and files.tsv name, and checks them.
//!
//! corpus fetch DIR [--jobs N] [--only NAME]...   gets what is missing in DIR, then checks it
//! corpus check DIR [--only NAME]...              only checks
//!
//! Both read sources.tsv and files.tsv in the directory `--lists DIR`, or in the current one. Nothing that is downloaded is
//! ever run. `git` and `curl` have to be there; they follow the usual environment variables for a proxy.

mod blocks;
mod sha256;
mod unpack;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Write;
use std::path::{Component, Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Mutex;
use std::time::Duration;

struct Source {
    name: String,
    kind: String,
    url: String,
    pin: String,
}
struct Want {
    sha: String,
    path: String,
}

fn table(file: &Path, columns: &[&str]) -> Vec<Vec<String>> {
    let text = fs::read_to_string(file).unwrap_or_else(|e| fail(&format!("{}: {e}", file.display())));
    let mut lines = text.lines();
    let head: Vec<&str> = lines.next().unwrap_or("").split('\t').collect();
    let at: Vec<usize> = columns.iter().map(|c| head.iter().position(|h| h == c).unwrap_or_else(|| fail(&format!("{}: no column {c}", file.display())))).collect();
    lines.map(|l| l.split('\t').collect::<Vec<_>>()).map(|c| at.iter().map(|i| c.get(*i).unwrap_or(&"").to_string()).collect()).collect()
}

fn fail(why: &str) -> ! {
    eprintln!("{why}");
    std::process::exit(2)
}

/// A path that stays where it belongs.
fn inside(p: &str) -> bool {
    !p.is_empty() && Path::new(p).components().all(|c| matches!(c, Component::Normal(x) if x != ".git"))
}

fn main() {
    let mut args = std::env::args().skip(1);
    let what = args.next().unwrap_or_default();
    let (mut dir, mut lists, mut jobs, mut only) = (None, PathBuf::from("."), 6, HashSet::new());
    while let Some(a) = args.next() {
        let mut next = || args.next().unwrap_or_else(|| fail(&format!("{a} needs a value")));
        match a.as_str() {
            "--jobs" => jobs = next().parse().unwrap_or_else(|_| fail("--jobs needs a number")),
            "--lists" => lists = next().into(),
            "--only" => drop(only.insert(next())),
            _ if dir.is_none() && !a.starts_with('-') => dir = Some(PathBuf::from(a)),
            _ => fail(&format!("what is {a}?")),
        }
    }
    let Some(dir) = dir.filter(|_| what == "fetch" || what == "check") else { fail("corpus fetch DIR [--jobs N] [--only NAME]... | corpus check DIR [--only NAME]...  [--lists DIR]") };
    let sources: Vec<Source> = table(&lists.join("sources.tsv"), &["name", "kind", "url", "commit or checksum"])
        .into_iter()
        .map(|c| Source { name: c[0].clone(), kind: c[1].clone(), url: c[2].clone(), pin: c[3].clone() })
        .filter(|s| only.is_empty() || only.contains(&s.name))
        .collect();
    let mut files: HashMap<String, Vec<Want>> = HashMap::new();
    for c in table(&lists.join("files.tsv"), &["sha256", "source", "path"]) {
        if !inside(&c[1]) || !inside(&c[2]) {
            fail(&format!("files.tsv: {}/{} is no path below a directory", c[1], c[2]));
        }
        files.entry(c[1].clone()).or_default().push(Want { sha: c[0].clone(), path: c[2].clone() });
    }
    fs::create_dir_all(&dir).unwrap_or_else(|e| fail(&format!("{}: {e}", dir.display())));
    let dir = fs::canonicalize(&dir).unwrap();
    let none = vec![];
    let (next, done, wrong) = (AtomicUsize::new(0), AtomicUsize::new(0), Mutex::new(BTreeMap::new()));
    std::thread::scope(|s| {
        for k in 0..jobs {
            let (next, done, wrong, dir, sources, files, none, what) = (&next, &done, &wrong, &dir, &sources, &files, &none, &what);
            s.spawn(move || loop {
                let Some(source) = sources.get(next.fetch_add(1, Ordering::SeqCst)) else { break };
                let want = files.get(&source.name).unwrap_or(none);
                let to = dir.join(&source.name);
                let mut bad = missing(&to, want);
                let mut why = String::new();
                if what == "fetch" && !bad.is_empty() {
                    let tmp = dir.join(format!(".fetch-{k}"));
                    for again in 0..3 {
                        let _ = fs::remove_dir_all(&tmp);
                        fs::create_dir_all(&tmp).unwrap();
                        match get(source, want, &tmp, &to) {
                            Ok(()) => why.clear(),
                            Err(e) => why = e,
                        }
                        bad = missing(&to, want);
                        if why.is_empty() || bad.is_empty() {
                            break;
                        }
                        std::thread::sleep(Duration::from_secs(5 + 20 * again));
                    }
                    let _ = fs::remove_dir_all(&tmp);
                }
                if !bad.is_empty() {
                    wrong.lock().unwrap().insert(source.name.clone(), (why, bad));
                }
                let n = done.fetch_add(1, Ordering::SeqCst) + 1;
                if n % 100 == 0 {
                    eprintln!("{n} of {} sources", sources.len());
                }
            });
        }
    });
    let wrong = wrong.into_inner().unwrap();
    let all: usize = sources.iter().map(|s| files.get(&s.name).map_or(0, |f| f.len())).sum();
    let bad: usize = wrong.values().map(|w| w.1.len()).sum();
    for (name, (why, files)) in &wrong {
        println!("{name}: {} files missing or different{}{why}", files.len(), if why.is_empty() { "" } else { ": " });
        for f in files.iter().take(5) {
            println!("    {f}");
        }
    }
    println!("{} sources, {all} files: {} are here as files.tsv says, {bad} are not", sources.len(), all - bad);
    std::process::exit((bad > 0) as i32);
}

/// Which files are not there, or not with the checksum? A checksum `-` means that any will do.
fn missing(to: &Path, want: &[Want]) -> Vec<String> {
    want.iter().filter(|w| !fs::read(to.join(&w.path)).is_ok_and(|b| w.sha == "-" || sha256::hex(&b) == w.sha)).map(|w| w.path.clone()).collect()
}

fn put(to: &Path, path: &str, bytes: &[u8]) -> Result<(), String> {
    let p = to.join(path);
    fs::create_dir_all(p.parent().unwrap()).and_then(|_| fs::write(&p, bytes)).map_err(|e| format!("{}: {e}", p.display()))
}

fn get(s: &Source, want: &[Want], tmp: &Path, to: &Path) -> Result<(), String> {
    fs::create_dir_all(to).map_err(|e| e.to_string())?;
    match s.kind.as_str() {
        "git" => git(s, &want.iter().map(|w| w.path.as_str()).collect::<Vec<_>>(), tmp, to),
        // blocks of files in a repository: README.md#2.dfy
        "git-blocks" => {
            let pages: HashSet<&str> = want.iter().map(|w| page(&w.path).0).collect();
            let at = tmp.join("files");
            fs::create_dir_all(&at).unwrap();
            git(s, &pages.iter().copied().collect::<Vec<_>>(), tmp, &at)?;
            for p in pages {
                cut(p, &fs::read(at.join(p)).map_err(|e| format!("{p}: {e}"))?, want, to)?;
            }
            Ok(())
        }
        // files of their own below one address
        "web" => each(want.iter().filter(|w| !missing(to, std::slice::from_ref(w)).is_empty()), |w| put(to, &w.path, &curl(&format!("{}{}", s.url, quoted(&w.path)))?)),
        // blocks of pages below one address
        "web-blocks" => {
            let pages: HashSet<&str> = want.iter().map(|w| page(&w.path).0).collect();
            each(pages.into_iter(), |p| cut(p, &curl(&format!("{}{}", s.url, quoted(p)))?, want, to))
        }
        // a page of a wiki in a fixed version
        "wiki" => cut("page", &curl(&s.url)?, want, to),
        // rows of a table: 17.dfy is what row 17 has in the column `content`
        "rows" => want.iter().try_for_each(|w| {
            let n = w.path.trim_end_matches(".dfy");
            let mut r = curl(&format!("{}&offset={n}&length=1", s.url));
            for again in 1..5 {
                if r.is_err() {
                    std::thread::sleep(Duration::from_secs(10 * again));
                    r = curl(&format!("{}&offset={n}&length=1", s.url));
                }
            }
            let row = String::from_utf8_lossy(&r?).into_owned();
            put(to, &w.path, blocks::field(&row, "content").ok_or(format!("row {n} has no content"))?.as_bytes())
        }),
        // rows of a table with the columns `path` and `content`: the files of a repository that is gone
        "repository-rows" => {
            let mut at = 0;
            loop {
                let page = String::from_utf8_lossy(&curl(&format!("{}&offset={at}&length=20", s.url))?).into_owned();
                let rows: Vec<&str> = page.split("\"row\":{").skip(1).collect();
                for r in &rows {
                    if let (Some(p), Some(text)) = (blocks::field(r, "path"), blocks::field(r, "content")) {
                        if want.iter().any(|w| w.path == p) {
                            put(to, &p, text.as_bytes())?;
                        }
                    }
                }
                if rows.is_empty() || missing(to, want).is_empty() {
                    return Ok(());
                }
                at += rows.len();
            }
        }
        "archive" => {
            let d = curl(&s.url)?;
            if s.pin != "-" && sha256::hex(&d) != s.pin {
                return Err("the archive has another checksum".into());
            }
            unpacked(&d, want, to, 0)
        }
        // a directory in Software Heritage's archive. It is packed when somebody asks for it, which can take some minutes.
        "software-heritage" => {
            let ask = format!("https://archive.softwareheritage.org/api/1/vault/flat/{}/", s.pin);
            let mut answer = curl_with(&["-X", "POST"], &ask)?;
            for _ in 0..90 {
                match blocks::field(&String::from_utf8_lossy(&answer), "status").as_deref() {
                    Some("done") => return unpacked(&curl(&format!("{ask}raw/"))?, want, to, 1),
                    Some("failed") => return Err("Software Heritage can't pack this directory".into()),
                    _ => std::thread::sleep(Duration::from_secs(20)),
                }
                answer = curl(&ask)?;
            }
            Err("Software Heritage has not packed this directory after half an hour; try again later".into())
        }
        k => Err(format!("unknown kind {k}")),
    }
}

/// Does it for all of them, also behind one that fails; the last failure is what is reported.
fn each<T>(all: impl Iterator<Item = T>, f: impl FnMut(T) -> Result<(), String>) -> Result<(), String> {
    all.map(f).filter(|r| r.is_err()).last().unwrap_or(Ok(()))
}

/// `a/b.md#12.dfy` is block 12 of a/b.md
fn page(path: &str) -> (&str, usize) {
    path.strip_suffix(".dfy").and_then(|p| p.rsplit_once('#')).and_then(|(p, n)| Some((p, n.parse().ok()?))).unwrap_or((path, 0))
}

fn cut(p: &str, text: &[u8], want: &[Want], to: &Path) -> Result<(), String> {
    let all = blocks::blocks(&String::from_utf8_lossy(text));
    for w in want {
        let (q, n) = page(&w.path);
        if q == p {
            put(to, &w.path, all.get(n.wrapping_sub(1)).ok_or(format!("{p} has no block {n}"))?.as_bytes())?;
        }
    }
    Ok(())
}

fn unpacked(d: &[u8], want: &[Want], to: &Path, skip: usize) -> Result<(), String> {
    let files = if d.starts_with(b"PK") {
        unpack::unzip(d)?
    } else if d.starts_with(&[0x1f, 0x8b]) {
        unpack::untar(&unpack::gunzip(d)?)
    } else {
        unpack::untar(d)
    };
    let files: HashMap<String, Vec<u8>> = files.into_iter().map(|(n, b)| (n.trim_start_matches("./").splitn(skip + 1, '/').last().unwrap().to_string(), b)).collect();
    want.iter().try_for_each(|w| put(to, &w.path, files.get(&w.path).ok_or(format!("{} is not in the archive", w.path))?))
}

fn quoted(p: &str) -> String {
    p.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~/".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

fn run(c: &mut Command) -> Result<Vec<u8>, String> {
    let o = c.stdin(Stdio::null()).stderr(Stdio::piped()).output().map_err(|e| e.to_string())?;
    if o.status.success() {
        Ok(o.stdout)
    } else {
        Err(String::from_utf8_lossy(&o.stderr).trim().lines().last().unwrap_or("it failed").to_string())
    }
}

fn curl(url: &str) -> Result<Vec<u8>, String> {
    curl_with(&[], url)
}

fn curl_with(more: &[&str], url: &str) -> Result<Vec<u8>, String> {
    run(Command::new("curl").args(["-sSfL", "--retry", "3", "--max-time", "600", "--proto", "=http,https", "--proto-redir", "=http,https"]).args(more).args(["--", url]))
}

/// Only the files that are asked for come over the network, if the server can do that.
fn git(s: &Source, paths: &[&str], tmp: &Path, to: &Path) -> Result<(), String> {
    let store = tmp.join("git");
    let git = |args: &[&str]| {
        run(Command::new("git")
            .arg(format!("--git-dir={}", store.display()))
            .arg(format!("--work-tree={}", to.display()))
            .args(["--literal-pathspecs", "-c", "core.symlinks=false", "-c", "core.hooksPath=/dev/null", "-c", "gc.auto=0", "-c", "core.autocrlf=false"])
            .args(args)
            .current_dir(tmp)
            .env("GIT_TERMINAL_PROMPT", "0")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1"))
    };
    git(&["init", "-q"])?;
    // the bytes as they were committed, whatever .gitattributes says
    fs::create_dir_all(store.join("info")).and_then(|_| fs::write(store.join("info/attributes"), "* -text -eol -ident -filter -working-tree-encoding\n")).map_err(|e| e.to_string())?;
    git(&["remote", "add", "origin", &s.url])?;
    git(&["config", "remote.origin.promisor", "true"])?;
    git(&["config", "remote.origin.partialclonefilter", "blob:none"])?;
    if git(&["fetch", "-q", "--no-tags", "--depth", "1", "--filter=blob:none", "origin", &s.pin]).is_err() {
        // a server that doesn't give out single commits
        git(&["fetch", "-q", "--no-tags", "origin", "+refs/heads/*:refs/remotes/origin/*"])?;
    }
    // all the files at once: `checkout` alone would ask for one after the other
    let tree = git(&["ls-tree", "-r", "-z", "--full-tree", &s.pin])?;
    let ask: HashSet<&[u8]> = paths.iter().map(|p| p.as_bytes()).collect();
    let mut ids: Vec<&[u8]> = tree.split(|c| *c == 0).filter_map(|l| l.iter().position(|c| *c == b'\t').filter(|t| ask.contains(&l[t + 1..])).map(|t| l[..t].rsplit(|c| *c == b' ').next().unwrap())).collect();
    ids.sort_unstable();
    ids.dedup();
    fs::write(tmp.join("ids"), ids.join(&b'\n')).map_err(|e| e.to_string())?;
    let mut fetch = Command::new("git");
    fetch.arg(format!("--git-dir={}", store.display())).args(["-c", "fetch.negotiationAlgorithm=noop", "fetch", "-q", "origin", "--no-tags", "--no-write-fetch-head", "--recurse-submodules=no", "--filter=blob:none", "--stdin"]);
    let got = fetch.env("GIT_TERMINAL_PROMPT", "0").stdin(fs::File::open(tmp.join("ids")).map_err(|e| e.to_string())?).stderr(Stdio::null()).status();
    if !got.is_ok_and(|s| s.success()) {
        // a server that doesn't give out single files: everything
        let _ = git(&["fetch", "-q", "--no-tags", "--depth", "1", "--refetch", "--no-filter", "origin", &s.pin]);
    }
    let list = tmp.join("paths");
    let mut f = fs::File::create(&list).map_err(|e| e.to_string())?;
    for p in paths {
        f.write_all(p.as_bytes()).and_then(|_| f.write_all(&[0])).map_err(|e| e.to_string())?;
    }
    drop(f);
    git(&["checkout", "-q", "-f", &s.pin, &format!("--pathspec-from-file={}", list.display()), "--pathspec-file-nul"]).map(|_| ())
}
