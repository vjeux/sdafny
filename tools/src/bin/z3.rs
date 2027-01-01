//! Makes the libraries of Z3 that sDafny has inside.
//!
//!     z3 translator CLANG                       builds the translator for C++, with the headers and libraries of Clang 23 in the directory CLANG
//!     z3 write Z3-SOURCES WORK                  writes the Blood code of both, from the directory `src` of Z3 4.12.1 after `scripts/mk_make.py`
//!     z3 build WORK small|wide [TARGET]         compiles one of them as a library, for this system or for another one, such as `macos-arm64`
//!     z3 join WORK OUT [TARGET]                 puts both, and what connects them with sDafny, beside a translated sDafny
//!
//! It is called in the directory of this repository. `BLOOD_CC` says where Clang is, as for Blood itself.
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::process::{exit, Command, Stdio};
use std::{env, fs, thread};

fn die(why: &str) -> ! {
    eprintln!("z3: {why}");
    exit(1)
}
fn run(c: &mut Command) {
    match c.status() {
        Ok(s) if s.success() => {}
        Ok(_) => die(&format!("this did not work: {c:?}")),
        Err(e) => die(&format!("{c:?}: {e}")),
    }
}
fn files(dir: &Path, to: &mut Vec<PathBuf>) {
    for e in fs::read_dir(dir).unwrap_or_else(|e| die(&format!("{}: {e}", dir.display()))) {
        let p = e.unwrap().path();
        if p.is_dir() {
            files(&p, to)
        } else {
            to.push(p)
        }
    }
}
fn copy(from: &Path, to: &Path) {
    let mut all = vec![];
    files(from, &mut all);
    for f in all {
        let t = to.join(f.strip_prefix(from).unwrap());
        fs::create_dir_all(t.parent().unwrap()).unwrap();
        fs::copy(&f, t).unwrap();
    }
}
fn clang() -> String {
    env::var("BLOOD_CC").unwrap_or_else(|_| "clang".into())
}
/// A program that lies beside Clang.
fn beside(name: &str) -> String {
    match Path::new(&clang()).parent() {
        Some(d) if d.join(name).exists() => d.join(name).display().to_string(),
        _ => name.into(),
    }
}

/// The translator is written in C++, because it reads Clang's own trees.
fn translator(home: &Path) {
    let out = Path::new("z3/translator/target");
    fs::create_dir_all(out).unwrap();
    let home = fs::canonicalize(home).unwrap_or_else(|_| die("no such directory for Clang"));
    let lib = home.join("lib");
    let resources = format!("-DRESOURCES=\"{}\"", lib.join("clang/23").display());
    let mut sources = vec![];
    files(Path::new("z3/translator"), &mut sources);
    sources.retain(|f| f.extension().is_some_and(|e| e == "cpp") && !f.starts_with(out));
    let include = format!("-I{}", home.join("include").display());
    let jobs: Vec<_> = sources
        .iter()
        .map(|f| {
            let o = out.join(f.file_stem().unwrap()).with_extension("o");
            let mut c = Command::new(beside("clang++"));
            c.args(["-std=c++17", "-O1", "-fno-rtti", &include, "-D__STDC_CONSTANT_MACROS", "-D__STDC_FORMAT_MACROS", "-D__STDC_LIMIT_MACROS", &resources, "-c"]).arg(f).arg("-o").arg(&o);
            (thread::spawn(move || run(&mut c)), o)
        })
        .collect();
    let mut link = Command::new(beside("clang++"));
    for (t, o) in jobs {
        t.join().unwrap_or_else(|_| exit(1));
        link.arg(o);
    }
    link.arg(format!("-L{}", lib.display())).arg(format!("-Wl,-rpath,{}", lib.display())).arg("-lclang-cpp");
    // A Clang that has LLVM in a shared library needs only that one.
    if lib.join("libLLVM.so").exists() {
        link.arg("-lLLVM");
    } else {
        for l in ["TargetParser", "Support", "Demangle", "Core", "BinaryFormat", "Remarks", "BitstreamReader", "Option", "FrontendOpenMP"] {
            link.arg(lib.join(format!("libLLVM{l}.a")));
        }
        link.arg("-lz");
    }
    run(link.arg("-o").arg(out.join("translator")));
}

fn write(sources: &Path, work: &Path) {
    let here = fs::canonicalize("z3").unwrap();
    for kind in ["small", "wide"] {
        let to = work.join(kind);
        let _ = fs::remove_dir_all(&to);
        fs::create_dir_all(&to).unwrap();
        // The configuration names its files from where it lies, so the place for the output comes with it.
        let mut text = fs::read_to_string(here.join(kind).join("translate.txt")).unwrap();
        text.push_str(&format!("out {}\n", fs::canonicalize(&to).unwrap().display()));
        let config = here.join(kind).join("translate.tmp");
        fs::write(&config, text).unwrap();
        let jobs = thread::available_parallelism().map_or(4, |n| n.get());
        let done = Command::new(here.join("translator/target/translator")).arg("all").arg(&config).arg(sources).arg(work.join(format!("{kind}.units"))).arg(jobs.to_string()).status();
        fs::remove_file(&config).unwrap();
        if !done.is_ok_and(|s| s.success()) {
            die("the translator has stopped");
        }
        fs::copy(here.join("package.blood"), to.join("package.blood")).unwrap();
    }
}

/// Where the library for a system lies.
fn place(work: &Path, kind: &str, target: Option<&str>) -> PathBuf {
    // Beside the package: Blood looks at all files inside of it.
    target.map_or(work.join(kind), |t| work.join(format!("{kind}.{t}")))
}

fn build(work: &Path, kind: &str, target: Option<&str>) {
    if kind != "small" && kind != "wide" {
        die("there is `small` and `wide`");
    }
    let dir = work.join(kind);
    let profile = fs::canonicalize(format!("z3/{kind}/z3.profdata")).unwrap();
    if let Some(t) = target {
        if !["macos-arm64", "macos-x64", "windows-x64"].contains(&t) {
            die("other systems than this one: only `macos-arm64`, `macos-x64` and `windows-x64`");
        }
        return build_other(work, kind, t, &profile);
    }
    let mut c = Command::new("blood");
    c.current_dir(&dir).args(["build", "--emit", "staticlib", "--rt-prefix", &format!("z3{kind}"), "--lto", "thin", "--pgo"]).arg(format!("use={}", profile.display())).args(["-o", "whole.a"]);
    run(&mut c);
    // LLVM leaves notes there about which functions call each other often. The linker has no use for them in this form, and refuses them.
    run(Command::new("ar").current_dir(&dir).args(["x", "whole.a"]));
    let list = Command::new("ar").current_dir(&dir).args(["t", "whole.a"]).stderr(Stdio::inherit()).output().unwrap_or_else(|e| die(&format!("ar: {e}")));
    let object = String::from_utf8_lossy(&list.stdout).trim().to_string();
    let lib = format!("libz3{kind}.a");
    let _ = fs::remove_file(dir.join(&lib));
    run(Command::new("objcopy").current_dir(&dir).args(["--remove-section", ".llvm.call-graph-profile", "--remove-section", ".rela.llvm.call-graph-profile", &object]));
    run(Command::new("ar").current_dir(&dir).args(["crs", &lib, &object]));
    for f in ["whole.a", &object] {
        fs::remove_file(dir.join(f)).unwrap();
    }
}

/// For a Mac or for Windows. To make a library with everything in it, Blood needs Apple's own linker for the first one, and it does not do that for the second one at all. So this takes a shared one, and keeps the pieces that the linker has put together for it, after it has looked at the whole program. Both libraries and sDafny have functions with the same names, so here they get one of their own.
fn build_other(work: &Path, kind: &str, target: &str, profile: &Path) {
    let to = place(work, kind, Some(target));
    let _ = fs::remove_dir_all(&to);
    fs::create_dir_all(to.join("pieces")).unwrap();
    let to = fs::canonicalize(to).unwrap();
    let (pieces, whole) = (to.join("pieces"), to.join(if target == "windows-x64" { "whole.dll" } else { "whole.dylib" }));
    // Blood calls this program instead of Clang: see `linker`.
    let cc = to.join("clang");
    std::os::unix::fs::symlink(env::current_exe().unwrap(), &cc).unwrap();
    let mut c = Command::new("blood");
    c.current_dir(work.join(kind)).env("BLOOD_CC", &cc).env("Z3_CLANG", clang()).env("Z3_PIECES", &pieces);
    run(c.args(["build", "--target", target, "--emit", "cdylib", "--lto", "thin", "--pgo"]).arg(format!("use={}", profile.display())).arg("-o").arg(&whole));
    let mut all = vec![];
    files(&pieces, &mut all);
    all.sort();
    let objects: Vec<Vec<u8>> = all.iter().map(|f| fs::read(f).unwrap()).collect();
    let own: HashSet<String> = objects.iter().flat_map(|o| names(o)).filter(|n| n.1).map(|n| n.0).collect();
    for (f, o) in all.iter().zip(&objects) {
        fs::write(f, renamed(o, &own, kind)).unwrap();
    }
    let lib = to.join(library(kind, Some(target)));
    run(Command::new(beside("llvm-ar")).arg("crs").arg(&lib).args(&all));
    fs::remove_dir_all(&pieces).unwrap();
    for f in [cc, whole.clone()] {
        fs::remove_file(f).unwrap();
    }
    // What a program for Windows would need to call the shared one.
    let _ = fs::remove_file(whole.with_extension("lib"));
}
/// What the library is called where the linker for this system looks for it.
fn library(kind: &str, target: Option<&str>) -> String {
    if target == Some("windows-x64") { format!("z3{kind}.lib") } else { format!("libz3{kind}.a") }
}
/// What Blood gets as Clang for that. When it links, the linker keeps the pieces, and leaves open what the bridge has.
fn linker() -> ! {
    let mut a: Vec<String> = env::args().skip(1).collect();
    let links = !a.iter().any(|x| x == "-c" || x == "-v" || x == "--version" || x.starts_with("-print") || x.starts_with("--print"));
    let windows = a.iter().any(|x| x == "--target=x86_64-pc-windows-msvc");
    let clang = |a: &[String]| Command::new(env::var("Z3_CLANG").unwrap()).args(a).status().map_or(1, |s| s.code().unwrap_or(1));
    if !links {
        exit(clang(&a))
    }
    let pieces = PathBuf::from(env::var("Z3_PIECES").unwrap());
    if !windows {
        a.extend([format!("-Wl,-object_path_lto,{}", pieces.display()), "-Wl,-undefined,dynamic_lookup".into()]);
        exit(clang(&a))
    }
    // LLVM's linker for Windows puts each piece beside the file that it was made of, so these come along. It has nothing to put there if it finds the piece among earlier ones.
    let mut r: Vec<String> = vec![];
    for x in a {
        if let Some(list) = x.strip_prefix('@') {
            let all = fs::read_to_string(list).unwrap().lines().map(|f| if f.ends_with(".o") { let t = pieces.join(Path::new(f).file_name().unwrap()); fs::copy(f, &t).unwrap(); t.display().to_string() } else { f.to_string() }).collect::<Vec<_>>().join("\n");
            fs::write(pieces.join("list"), all + "\n").unwrap();
            r.push(format!("@{}", pieces.join("list").display()));
        } else if x.starts_with("/lldltocache") {
            r.pop();
        } else {
            r.push(x);
        }
    }
    let out = r.iter().position(|x| x == "-o").map(|i| PathBuf::from(&r[i + 1])).unwrap_or_else(|| die("the linker has no name for the library"));
    r.extend(["-Wl,/force:unresolved", "-Wl,/noentry", "-Wl,/lldsavetemps"].map(|s| s.into()));
    let code = clang(&r);
    for e in fs::read_dir(&pieces).unwrap() {
        let f = e.unwrap().path();
        if f.extension().is_none_or(|e| e != "obj") {
            fs::remove_file(f).unwrap();
        }
    }
    // What the files have in common.
    for e in fs::read_dir(out.parent().unwrap()).unwrap() {
        let f = e.unwrap().path();
        if f.extension().is_some_and(|e| e == "obj") {
            fs::copy(&f, pieces.join(f.file_name().unwrap())).unwrap();
        }
    }
    exit(code)
}

// An object file for Windows (COFF): 20 bytes, then 40 for each section, and somewhere 18 for each name. A name with more than 8 letters stands behind all of those, where sections have long names, too.
struct Coff {
    sections: usize,
    table: usize,
    n: usize,
    strings: usize,
}
fn is_coff(o: &[u8]) -> bool {
    o.starts_with(&[0x64, 0x86])
}
fn half(o: &[u8], at: usize) -> usize {
    u16::from_le_bytes(o[at..at + 2].try_into().unwrap()) as usize
}
fn coff(o: &[u8]) -> Coff {
    let (table, n) = (word(o, 8), word(o, 12));
    Coff { sections: half(o, 2), table, n, strings: table + 18 * n }
}
/// The places of its names.
fn coff_symbols(o: &[u8]) -> Vec<usize> {
    let c = coff(o);
    let (mut r, mut i) = (vec![], 0);
    while i < c.n {
        let e = c.table + 18 * i;
        r.push(e);
        // More about the same one.
        i += 1 + o[e + 17] as usize;
    }
    r
}
fn coff_name(o: &[u8], e: usize) -> String {
    let n = if word(o, e) == 0 { &o[coff(o).strings + word(o, e + 4)..] } else { &o[e..e + 8] };
    String::from_utf8(n[..n.iter().position(|b| *b == 0).unwrap_or(n.len())].to_vec()).unwrap()
}
/// Shared with others: 2, or 105 if it may be missing.
fn coff_shared(o: &[u8], e: usize) -> bool {
    [2, 105].contains(&o[e + 16])
}
/// What the file wants from the linker: where that stands in the list of sections, and the words.
fn coff_wants(o: &[u8]) -> Vec<(usize, Vec<String>)> {
    (0..coff(o).sections).map(|i| 20 + 40 * i).filter(|s| o[*s..].starts_with(b".drectve")).map(|s| (s, String::from_utf8_lossy(&o[word(o, s + 20)..word(o, s + 20) + word(o, s + 16)]).split(' ').filter(|w| !w.is_empty()).map(|w| w.to_string()).collect())).collect()
}
/// Names that stand for another one if nobody has them.
fn instead(w: &str) -> Option<(&str, &str)> {
    w.strip_prefix("/alternatename:")?.split_once('=')
}
fn coff_names(o: &[u8]) -> Vec<(String, bool)> {
    let mut r: Vec<(String, bool)> = coff_symbols(o).into_iter().filter(|e| coff_shared(o, *e)).map(|e| (coff_name(o, e), half(o, e + 12) != 0 || word(o, e + 8) != 0)).collect();
    r.extend(coff_wants(o).iter().flat_map(|w| &w.1).filter_map(|w| instead(w)).map(|(a, _)| (a.to_string(), true)));
    r
}
fn coff_renamed(o: &[u8], own: &HashSet<String>, kind: &str) -> Vec<u8> {
    let c = coff(o);
    if c.strings + word(o, c.strings) != o.len() {
        die("something stands behind the names of an object file");
    }
    let new = |s: &str| if own.contains(s) { own_name(s, kind) } else { s.to_string() };
    let mut r = o.to_vec();
    for e in coff_symbols(o) {
        let s = coff_name(o, e);
        if coff_shared(o, e) && own.contains(&s) {
            let at = (r.len() - c.strings) as u32;
            r[e..e + 4].fill(0);
            r[e + 4..e + 8].copy_from_slice(&at.to_le_bytes());
            r.extend(new(&s).as_bytes());
            r.push(0);
        }
    }
    let size = (r.len() - c.strings) as u32;
    r[c.strings..c.strings + 4].copy_from_slice(&size.to_le_bytes());
    // The program does not give away what the library has.
    for (s, words) in coff_wants(o) {
        let t = words.iter().filter(|w| !w.starts_with("/EXPORT:")).map(|w| instead(w).map_or(w.clone(), |(a, b)| format!("/alternatename:{}={}", new(a), new(b)))).collect::<Vec<_>>().join(" ");
        let at = r.len() as u32;
        r[s + 16..s + 20].copy_from_slice(&(t.len() as u32).to_le_bytes());
        r[s + 20..s + 24].copy_from_slice(&at.to_le_bytes());
        r.extend(t.as_bytes());
    }
    r
}

/// What a name of the library is called in the program: there are two libraries, and each one has a runtime of its own, as the program has.
fn own_name(s: &str, kind: &str) -> String {
    // Names for a Mac begin with `_`.
    let (head, n) = s.strip_prefix('_').filter(|n| n.starts_with("blood_") || n.starts_with("sd")).map_or(("", s), |n| ("_", n));
    match n.strip_prefix("blood_") {
        // What Blood has for whoever calls a library.
        Some(x) if ["thread_enter", "thread_leave", "last_trap_code", "last_trap_msg", "cdylib_last_trap"].contains(&x) => format!("{head}z3{kind}_{x}"),
        _ if n.starts_with("sdz_") || n.starts_with("sdw_") => s.into(),
        _ => format!("{s}$z3{kind}"),
    }
}

// An object file for a Mac (Mach-O). Its names stand at the end, and a table says for each one where: 16 bytes, with the place in the first 4. So a name can change without anything else.
fn word(o: &[u8], at: usize) -> usize {
    u32::from_le_bytes(o[at..at + 4].try_into().unwrap()) as usize
}
/// Where the command with these places is in an object file. A file where nothing is left has none.
fn symbols(o: &[u8]) -> Option<usize> {
    if o.len() < 32 || word(o, 0) != 0xfeedfacf || word(o, 12) != 1 {
        die("this is no object file for a Mac");
    }
    let mut at = 32;
    for _ in 0..word(o, 16) {
        if word(o, at) == 2 {
            return Some(at);
        }
        at += word(o, at + 4);
    }
    None
}
fn name(o: &[u8], strings: usize, entry: usize) -> String {
    let n = &o[strings + word(o, entry)..];
    String::from_utf8(n[..n.iter().position(|b| *b == 0).unwrap()].to_vec()).unwrap()
}
/// The names that an object file shares with others, and whether it has what they stand for.
fn names(o: &[u8]) -> Vec<(String, bool)> {
    if is_coff(o) {
        return coff_names(o);
    }
    let Some(c) = symbols(o) else { return vec![] };
    let (table, n, strings) = (word(o, c + 8), word(o, c + 12), word(o, c + 16));
    // The next byte says what it is: 1 for a shared one, and 0xe without the others for one that stands somewhere in this file.
    (0..n).map(|i| table + 16 * i).filter(|e| o[e + 4] & 0xe1 == 1).map(|e| (name(o, strings, e), o[e + 4] & 0xe != 0)).collect()
}
fn renamed(o: &[u8], own: &HashSet<String>, kind: &str) -> Vec<u8> {
    if is_coff(o) {
        return coff_renamed(o, own, kind);
    }
    let Some(c) = symbols(o) else { return o.to_vec() };
    let (table, n, strings, size) = (word(o, c + 8), word(o, c + 12), word(o, c + 16), word(o, c + 20));
    if strings + size != o.len() {
        die("something stands behind the names of an object file");
    }
    let mut new = o[..strings].to_vec();
    let mut text = vec![0u8];
    for e in (0..n).map(|i| table + 16 * i) {
        let mut s = name(o, strings, e);
        if o[e + 4] & 0xe1 == 1 && own.contains(&s) {
            s = own_name(&s, kind);
        }
        new[e..e + 4].copy_from_slice(&(text.len() as u32).to_le_bytes());
        text.extend(s.as_bytes());
        text.push(0);
    }
    while text.len() % 8 != 0 {
        text.push(0);
    }
    new[c + 20..c + 24].copy_from_slice(&(text.len() as u32).to_le_bytes());
    new.extend(text);
    new
}

fn join(work: &Path, out: &Path, target: Option<&str>) {
    let to = out.join("z3");
    let _ = fs::remove_dir_all(&to);
    copy(Path::new("z3/bridge"), &to);
    fs::create_dir_all(to.join("lib")).unwrap();
    for kind in ["small", "wide"] {
        let l = library(kind, target);
        fs::copy(place(work, kind, target).join(&l), to.join("lib").join(&l)).unwrap_or_else(|_| die(&format!("{l} is missing: `z3 build` makes it")));
    }
}

fn main() {
    if env::args().next().is_some_and(|n| n.ends_with("/clang")) {
        linker()
    }
    let a: Vec<String> = env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    if !Path::new("z3/small/translate.txt").exists() {
        die("this has to run in the directory of the repository");
    }
    match a[..] {
        ["translator", clang] => translator(Path::new(clang)),
        ["write", sources, work] => write(Path::new(sources), Path::new(work)),
        ["build", work, kind] => build(Path::new(work), kind, None),
        ["build", work, kind, target] => build(Path::new(work), kind, Some(target)),
        ["join", work, out] => join(Path::new(work), Path::new(out), None),
        ["join", work, out, target] => join(Path::new(work), Path::new(out), Some(target)),
        _ => die("z3 translator CLANG | write Z3-SOURCES WORK | build WORK small|wide [TARGET] | join WORK OUT [TARGET]"),
    }
}
