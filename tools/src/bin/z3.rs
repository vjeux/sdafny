//! Makes the libraries of Z3 that sDafny has inside.
//!
//!     z3 translator CLANG                       builds the translator for C++, with the headers and libraries of Clang 23 in the directory CLANG
//!     z3 write Z3-SOURCES WORK                  writes the Blood code of both, from the directory `src` of Z3 4.12.1 after `scripts/mk_make.py`
//!     z3 build WORK small|wide                  compiles one of them as a library
//!     z3 join WORK OUT                          puts both, and what connects them with sDafny, beside a translated sDafny
//!
//! It is called in the directory of this repository. `BLOOD_CC` says where Clang is, as for Blood itself.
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

fn build(work: &Path, kind: &str) {
    if kind != "small" && kind != "wide" {
        die("there is `small` and `wide`");
    }
    let dir = work.join(kind);
    let profile = fs::canonicalize(format!("z3/{kind}/z3.profdata")).unwrap();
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

fn join(work: &Path, out: &Path) {
    let to = out.join("z3");
    let _ = fs::remove_dir_all(&to);
    copy(Path::new("z3/bridge"), &to);
    fs::create_dir_all(to.join("lib")).unwrap();
    for kind in ["small", "wide"] {
        let l = format!("libz3{kind}.a");
        fs::copy(work.join(kind).join(&l), to.join("lib").join(&l)).unwrap_or_else(|_| die(&format!("{l} is missing: `z3 build` makes it")));
    }
}

fn main() {
    let a: Vec<String> = env::args().skip(1).collect();
    let a: Vec<&str> = a.iter().map(|s| s.as_str()).collect();
    if !Path::new("z3/small/translate.txt").exists() {
        die("this has to run in the directory of the repository");
    }
    match a[..] {
        ["translator", clang] => translator(Path::new(clang)),
        ["write", sources, work] => write(Path::new(sources), Path::new(work)),
        ["build", work, kind] => build(Path::new(work), kind),
        ["join", work, out] => join(Path::new(work), Path::new(out)),
        _ => die("z3 translator CLANG | write Z3-SOURCES WORK | build WORK small|wide | join WORK OUT"),
    }
}
