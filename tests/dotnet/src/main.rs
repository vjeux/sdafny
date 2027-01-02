//! Checks the translator with .NET's own tests: small programs in C# and IL that say themselves whether .NET keeps to its rules.
//!
//!     dotnet-tests net TESTS OUT DOTNET CSC ILASM LIBS [PART...]     compiles them, and records what they do under .NET
//!     dotnet-tests twice OUT DOTNET                                  runs them with .NET once more, to see which print something else each time; `net` does that, too
//!     dotnet-tests blood OUT TRANSLATOR RUNTIME LIBS [PART...]       builds them with Blood, and compares
//!     dotnet-tests programs DIR OUT DOTNET CSC TRANSLATOR RUNTIME LIBS   does all that with programs of one file, one by one
//!     dotnet-tests random FILES OUT DOTNET CSC LIBS                  compiles random programs, and records what they do under .NET. Then `blood`

use std::collections::{BTreeMap, HashMap, HashSet};
use std::fs;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Mutex;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// Calls `f` for each number below `n` on so many threads, and keeps the results in order.
fn parallel<T: Send>(n: usize, threads: usize, f: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let next = AtomicUsize::new(0);
    let out: Mutex<Vec<(usize, T)>> = Mutex::new(vec![]);
    std::thread::scope(|s| {
        for _ in 0..threads.min(n) {
            s.spawn(|| {
                loop {
                    let i = next.fetch_add(1, Ordering::Relaxed);
                    if i >= n {
                        break;
                    }
                    let r = f(i);
                    out.lock().unwrap().push((i, r));
                }
            });
        }
    });
    let mut v = out.into_inner().unwrap();
    v.sort_by_key(|x| x.0);
    v.into_iter().map(|x| x.1).collect()
}

/// What a program did: its exit code (128 + the signal if one ended it, -1 if it took too long), what it printed, and the errors.
struct Did {
    code: i32,
    out: Vec<u8>,
    err: Vec<u8>,
}
fn run(c: &mut Command, limit: Duration) -> Did {
    use std::os::unix::process::{CommandExt, ExitStatusExt};
    let mut p = match c.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).process_group(0).spawn() {
        Ok(p) => p,
        Err(e) => return Did { code: -2, out: vec![], err: e.to_string().into_bytes() },
    };
    let (mut o, mut e) = (p.stdout.take().unwrap(), p.stderr.take().unwrap());
    const MOST: u64 = 4 << 20;
    let read = |s: &mut dyn Read| {
        let mut v = vec![];
        let _ = s.take(MOST).read_to_end(&mut v);
        let _ = std::io::copy(s, &mut std::io::sink());
        v
    };
    std::thread::scope(|s| {
        let out = s.spawn(move || read(&mut o));
        let err = s.spawn(move || read(&mut e));
        let start = Instant::now();
        let mut code = None;
        while start.elapsed() < limit {
            if let Ok(Some(s)) = p.try_wait() {
                code = Some(s.code().unwrap_or_else(|| 128 + s.signal().unwrap_or(0)));
                break;
            }
            std::thread::sleep(Duration::from_millis(5));
        }
        // Also what it has started itself.
        let _ = Command::new("kill").args(["-9", &format!("-{}", p.id())]).stderr(Stdio::null()).status();
        let _ = p.kill();
        let _ = p.wait();
        Did { code: code.unwrap_or(-1), out: out.join().unwrap(), err: err.join().unwrap() }
    })
}

/// The values of an attribute of all tags with this name.
fn tags(xml: &str, tag: &str, attribute: &str) -> Vec<String> {
    let mut v = vec![];
    for part in xml.split(&format!("<{tag} ")).skip(1) {
        let t = &part[..part.find('>').unwrap_or(part.len())];
        if let Some((_, r)) = t.split_once(&format!("{attribute}=\"")) {
            v.push(r.split('"').next().unwrap().to_string());
        }
    }
    v
}
/// What stands between a tag and its end.
fn inside(xml: &str, tag: &str) -> Option<String> {
    let a = xml.find(&format!("<{tag}>"))? + tag.len() + 2;
    Some(xml[a..a + xml[a..].find("</")?].trim().to_string())
}

struct Project {

    /// A name that no other test has.
    name: String,
    sources: Vec<PathBuf>,
    refs: Vec<PathBuf>,
    il: bool,
    xml: String,
}
/// Reads a project, or says why it is no test for us.
fn project(root: &Path, path: &Path) -> Result<Project, String> {
    let raw = fs::read_to_string(path).map_err(|e| e.to_string())?;
    let mut xml = raw;
    // Without what is commented out.
    while let Some(a) = xml.find("<!--") {
        let b = xml[a..].find("-->").map_or(xml.len(), |b| a + b + 3);
        xml.replace_range(a..b, "");
    }
    let stem = path.file_stem().unwrap().to_str().unwrap().to_string();
    let dir = path.parent().unwrap();
    let fill = |s: &str| {
        let s = s.replace('\\', "/").replace("$(MSBuildProjectName)", &stem).replace("$(MSBuildThisFileName)", &stem).replace("$(TestSourceDir)", &format!("{}/", root.display())).replace("$(TestLibraryProjectPath)", &format!("{}/Common/CoreCLRTestLibrary/CoreCLRTestLibrary.csproj", root.display())).replace("$(TestLibraryProjectReference)", "");
        if s.starts_with('/') { PathBuf::from(s) } else { dir.join(s) }
    };
    for t in ["MergedWrapperProjectReference", "CMakeProjectReference", "PackageReference", "EmbeddedResource", "ProjectAssetsFile"] {
        if xml.contains(&format!("<{t}")) && !path.ends_with("CoreCLRTestLibrary.csproj") {
            return Err(format!("has a {t}"));
        }
    }
    for c in tags(&xml, "CLRTestTargetUnsupported", "Condition") {
        if ["'$(TargetsWindows)' != 'true'", "'$(TargetArchitecture)' != 'arm64'", "'$(TargetBits)' != '32'"].contains(&c.as_str()) || c.contains("!= 'windows'") {
            return Err("is not for this machine".into());
        }
    }
    let il = path.extension().is_some_and(|e| e == "ilproj");
    let mut sources = vec![];
    for s in tags(&xml, "Compile", "Include") {
        let p = fill(&s);
        if s.ends_with("*.cs") {
            fn all(d: &Path, deep: bool, v: &mut Vec<PathBuf>) {
                let mut l: Vec<_> = fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
                l.sort();
                for p in l {
                    if p.is_dir() && deep {
                        all(&p, true, v);
                    } else if p.extension().is_some_and(|e| e == "cs") {
                        v.push(p);
                    }
                }
            }
            all(dir, s.starts_with("**"), &mut sources);
        } else if p.exists() {
            sources.push(p);
        } else {
            return Err(format!("has no {s}"));
        }
    }
    if sources.is_empty() {
        return Err("has no source".into());
    }
    let refs = tags(&xml, "ProjectReference", "Include").iter().filter(|s| !s.is_empty()).map(|s| fill(s)).collect();
    let name: String = path.strip_prefix(root).unwrap().with_extension("").to_str().unwrap().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
    Ok(Project { name, sources, refs, il, xml })
}

struct Tools {
    root: PathBuf,
    out: PathBuf,
    dotnet: String,
    csc: String,
    ilasm: String,
    /// .NET's assemblies.
    libs: Vec<PathBuf>,
}
impl Tools {
    fn compile(&self, p: &Project, exe: bool, refs: &[PathBuf], to: &Path) -> Result<(), String> {
        let _ = fs::remove_file(to);
        let mut c;
        if p.il {
            c = Command::new(&self.ilasm);
            c.arg("-quiet").arg(if exe { "-exe" } else { "-dll" }).arg(format!("-output={}", to.display())).args(&p.sources);
        } else {
            c = Command::new(&self.dotnet);
            c.arg(&self.csc).args(["-nologo", "-noconfig", "-nostdlib", "-nowarn:0", "-warn:0", "-langversion:latest", "-debug:portable", "-deterministic"]);
            c.arg(if exe { "-target:exe" } else { "-target:library" }).arg(format!("-out:{}", to.display()));
            c.arg(if inside(&p.xml, "Optimize").is_some_and(|o| o.eq_ignore_ascii_case("true")) { "-optimize+" } else { "-optimize-" });
            c.arg("-unsafe+");
            if let Some(d) = inside(&p.xml, "DefineConstants") {
                c.arg(format!("-define:{}", d.replace("$(DefineConstants)", "").replace([' ', '\n'], "").trim_matches(';')));
            }
            c.args(self.libs.iter().chain(refs).map(|l| format!("-r:{}", l.display()))).args(&p.sources);
        }
        let d = run(&mut c, Duration::from_secs(120));
        if d.code != 0 || !to.exists() {
            let t = String::from_utf8_lossy(&[d.out, d.err].concat()).lines().find(|l| l.contains("error")).unwrap_or("fails").to_string();
            return Err(format!("does not compile: {t}"));
        }
        Ok(())
    }
}

fn projects(root: &Path, parts: &[&str]) -> Vec<PathBuf> {
    fn walk(d: &Path, v: &mut Vec<PathBuf>) {
        let mut l: Vec<_> = fs::read_dir(d).unwrap().map(|e| e.unwrap().path()).collect();
        l.sort();
        for p in l {
            if p.is_dir() {
                walk(&p, v);
            } else if p.extension().is_some_and(|e| e == "csproj" || e == "ilproj") {
                v.push(p);
            }
        }
    }
    let mut v = vec![];
    if parts.is_empty() {
        walk(root, &mut v);
    }
    parts.iter().for_each(|p| walk(&root.join(p), &mut v));
    v
}

/// The tools, the program that runs a test with .NET, and what stands for xunit.
fn prepare(tests: &str, out: &str, dotnet: &str, csc: &str, ilasm: &str, libs: &str) -> (Tools, PathBuf, PathBuf) {
    let abs = |p: &str| fs::canonicalize(p).unwrap_or_else(|_| panic!("no {p}"));
    fs::create_dir_all(out).unwrap();
    let mut l: Vec<PathBuf> = fs::read_dir(libs).unwrap().map(|e| e.unwrap().path()).filter(|p| {
        let n = p.file_name().unwrap().to_str().unwrap();
        n.ends_with(".dll") && (n.starts_with("System.") || n == "mscorlib.dll" || n == "netstandard.dll" || n == "Microsoft.CSharp.dll") && !n.contains("Native") && !n.starts_with("System.CommandLine")
    }).collect();
    l.sort();
    let t = Tools { root: abs(tests), out: abs(out), dotnet: dotnet.to_string(), csc: csc.to_string(), ilasm: ilasm.to_string(), libs: l };
    let here = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let lib = t.out.join("lib");
    for d in [&t.out.join("bin"), &lib, &t.out.join("net")] {
        fs::create_dir_all(d).unwrap();
    }
    let own = |file: &str, xml: &str| Project { name: file.into(), sources: vec![here.join(file)], refs: vec![], il: false, xml: xml.into() };
    let stubs = lib.join("xunit.core.dll");
    t.compile(&own("stubs.cs", ""), false, &[], &stubs).unwrap();
    let runner = lib.join("runner.dll");
    t.compile(&own("runner.cs", ""), true, &[], &runner).unwrap();
    let config = "{\"runtimeOptions\":{\"tfm\":\"net8.0\",\"framework\":{\"name\":\"Microsoft.NETCore.App\",\"version\":\"8.0.0\"},\"configProperties\":{\"System.Runtime.TieredCompilation\":true}}}";
    fs::write(lib.join("runner.runtimeconfig.json"), config).unwrap();
    (t, runner, stubs)
}

/// Random programs: files of [Fuzzlyn](https://github.com/jakobbotsch/Fuzzlyn), made with `--output-source --checksum`, each with many programs. All are compiled twice, as a release and for the debugger, because the C# compiler writes other instructions then.
/// Under .NET they run with its compiler at its best and with one that optimizes nothing. Fuzzlyn is there to find mistakes of .NET's compiler, so where these two don't agree, nobody knows what is right.
fn random(at: &[&str]) {
    let [files, out, dotnet, csc, libs] = at else { panic!("see the first lines of main.rs") };
    let (t, runner, _) = prepare(files, out, dotnet, csc, "", libs);
    let around = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("random.cs");
    let mut all: Vec<(String, String, bool)> = vec![];
    let mut l: Vec<PathBuf> = fs::read_dir(&t.root).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "cs")).collect();
    l.sort();
    for f in l {
        let text = fs::read_to_string(&f).unwrap();
        for p in text.split("// Generated by Fuzzlyn ").skip(1) {
            let seed: String = p.split("// Seed: ").nth(1).unwrap().lines().next().unwrap().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '_' }).collect();
            let p = format!("// Generated by Fuzzlyn {p}");
            all.push((format!("r{seed}_release"), p.clone(), true));
            all.push((format!("r{seed}_debug"), p, false));
        }
    }
    println!("{} programs", all.len() / 2);
    let start = Instant::now();
    let results = parallel(all.len(), std::thread::available_parallelism().map_or(8, |n| n.get()), |i| -> Result<(), String> {
        let (name, text, fast) = &all[i];
        let dir = t.out.join("bin").join(name);
        fs::create_dir_all(&dir).unwrap();
        let (source, to) = (dir.join("program.cs"), dir.join(format!("{name}.dll")));
        fs::write(&source, text).unwrap();
        let p = Project { name: name.clone(), sources: vec![source, around.clone()], refs: vec![], il: false, xml: if *fast { "<Optimize>true</Optimize>".into() } else { String::new() } };
        t.compile(&p, true, &[], &to)?;
        let go = |k: &str, v: &str| run(Command::new(&t.dotnet).arg("exec").arg(&runner).arg(&to).current_dir(&dir).env(k, v).env("DOTNET_DbgEnableMiniDump", "0"), Duration::from_secs(120));
        let (a, b) = (go("DOTNET_TieredCompilation", "0"), go("DOTNET_JITMinOpts", "1"));
        if a.code != 100 || b.code != 100 || a.out != b.out {
            return Err(format!("is not the same with .NET's compiler at its best and without: {} and {}, {}", a.code, b.code, difference(&a.out, &b.out)));
        }
        fs::write(t.out.join("net").join(format!("{name}.out")), &a.out).unwrap();
        fs::write(t.out.join("net").join(format!("{name}.code")), "100").unwrap();
        Ok(())
    });
    let mut list = String::new();
    for ((name, ..), r) in all.iter().zip(results) {
        match r {
            Ok(()) => list += &format!("{name}\n"),
            Err(e) => println!("  {name} {e}"),
        }
    }
    println!("{} are good under .NET, after {:?}", list.lines().count(), start.elapsed());
    fs::write(t.out.join("list.txt"), list).unwrap();
}

fn net(at: &[&str]) {
    let [tests, out, dotnet, csc, ilasm, libs, parts @ ..] = at else { panic!("see the first lines of main.rs") };
    let (mut t, runner, stubs) = prepare(tests, out, dotnet, csc, ilasm, libs);
    let (bin, lib, net) = (t.out.join("bin"), t.out.join("lib"), t.out.join("net"));
    // The library that tests share.
    let common = project(&t.root, &t.root.join("Common/CoreCLRTestLibrary/CoreCLRTestLibrary.csproj")).unwrap();
    let library = lib.join("TestLibrary.dll");
    if let Err(e) = t.compile(&common, false, &[stubs.clone()], &library) {
        println!("the shared library {e}");
    }
    t.libs.push(stubs);
    t.libs.push(library);
    let all = projects(&t.root, parts);
    println!("{} projects", all.len());
    let start = Instant::now();
    let done = AtomicUsize::new(0);
    let threads = std::thread::available_parallelism().map_or(8, |n| n.get());
    let results = parallel(all.len(), threads, |i| -> (String, Result<i32, String>) {
        let say = |n: String, r: Result<i32, String>| {
            let k = done.fetch_add(1, Ordering::Relaxed) + 1;
            if k % 500 == 0 {
                println!("  {k} after {:?}", start.elapsed());
            }
            (n, r)
        };
        let p = match project(&t.root, &all[i]) {
            Ok(p) => p,
            Err(e) => return say(all[i].display().to_string(), Err(e)),
        };
        let text: String = p.sources.iter().map(|s| String::from_utf8_lossy(&fs::read(s).unwrap()).into_owned()).collect::<Vec<_>>().join("\n");
        if inside(&p.xml, "OutputType").is_some_and(|o| o.eq_ignore_ascii_case("library")) && !text.contains("[Fact") && !text.contains("FactAttribute") || inside(&p.xml, "CLRTestKind").is_some_and(|k| k.contains("BuildOnly") || k.contains("Shared")) {
            return say(p.name.clone(), Err("is a library".into()));
        }
        if ["[ConditionalFact", "[Theory", "[ConditionalTheory", "TheoryAttribute"].iter().any(|k| text.contains(k)) {
            return say(p.name.clone(), Err("has a theory or a condition".into()));
        }
        // What it refers to is compiled first, into its own directory.
        let dir = bin.join(&p.name);
        fs::create_dir_all(&dir).unwrap();
        let mut refs = vec![];
        for r in &p.refs {
            if r.ends_with("CoreCLRTestLibrary.csproj") {
                continue;
            }
            let q = match project(&t.root, r) {
                Ok(q) => q,
                Err(e) => return say(p.name.clone(), Err(format!("refers to {} that {e}", r.display()))),
            };
            let to = dir.join(format!("{}.dll", inside(&q.xml, "AssemblyName").unwrap_or(r.file_stem().unwrap().to_str().unwrap().into())));
            if let Err(e) = t.compile(&q, false, &refs, &to) {
                return say(p.name.clone(), Err(format!("refers to {} that {e}", r.display())));
            }
            refs.push(to);
        }
        let fact = text.contains("[Fact") || text.contains("[Xunit.Fact") || text.contains("FactAttribute");
        let to = dir.join(format!("{}.dll", p.name));
        if let Err(e) = t.compile(&p, !fact && !(p.il && !text.contains(".entrypoint")), &refs, &to) {
            return say(p.name.clone(), Err(e));
        }
        let mut c = Command::new(&t.dotnet);
        c.arg("exec").arg(&runner).arg(&to).current_dir(&dir).env("DOTNET_TieredPGO", "0").env("DOTNET_DbgEnableMiniDump", "0");
        let d = run(&mut c, Duration::from_secs(60));
        fs::write(net.join(format!("{}.out", p.name)), &d.out).unwrap();
        fs::write(net.join(format!("{}.err", p.name)), &d.err).unwrap();
        fs::write(net.join(format!("{}.code", p.name)), d.code.to_string()).unwrap();
        say(p.name.clone(), Ok(d.code))
    });
    let mut list = String::new();
    let mut why: BTreeMap<String, Vec<String>> = BTreeMap::new();
    for (n, r) in results {
        match r {
            Ok(100) => list += &format!("{n}\n"),
            Ok(c) => why.entry(format!("exit code {c} under .NET")).or_default().push(n),
            Err(e) => why.entry(if e.starts_with("does not compile") { "does not compile".into() } else if e.starts_with("refers to") { "refers to something else".into() } else { e.clone() }).or_default().push(format!("{n}: {e}")),
        }
    }
    println!("{} tests are good under .NET, after {:?}", list.lines().count(), start.elapsed());
    let mut s = String::new();
    for (w, l) in &why {
        println!("  {} not: {w}", l.len());
        s += &format!("{w}\n");
        l.iter().for_each(|x| s += &format!("  {x}\n"));
    }
    fs::write(t.out.join("list.txt"), list).unwrap();
    twice(&[out, dotnet]);
    fs::write(t.out.join("left-out.txt"), s).unwrap();
}

/// Runs all good tests once more with .NET, and keeps a second text where it is another one: times, addresses, the order of threads.
fn twice(at: &[&str]) {
    let [out, dotnet] = at else { panic!("see the first lines of main.rs") };
    let out = fs::canonicalize(out).unwrap();
    let net = out.join("net");
    let list = fs::read_to_string(out.join("list.txt")).unwrap();
    let all: Vec<&str> = list.lines().collect();
    let threads = std::thread::available_parallelism().map_or(8, |n| n.get());
    let varied = parallel(all.len(), threads, |i| {
        let t = all[i];
        let dir = out.join("bin").join(t);
        let mut c = Command::new(dotnet);
        c.arg("exec").arg(out.join("lib/runner.dll")).arg(dir.join(format!("{t}.dll"))).current_dir(&dir).env("DOTNET_TieredPGO", "0").env("DOTNET_DbgEnableMiniDump", "0");
        let d = run(&mut c, Duration::from_secs(60));
        let to = net.join(format!("{t}.again"));
        let other = d.out != fs::read(net.join(format!("{t}.out"))).unwrap();
        if other { fs::write(to, d.out).unwrap() } else { let _ = fs::remove_file(to); }
        other as usize
    });
    println!("{} of them print something else the second time", varied.iter().sum::<usize>());
}

/// A text without stack traces, which sDafny does not have yet.
fn without_traces(t: &[u8]) -> String {
    String::from_utf8_lossy(t).split_inclusive('\n').filter(|l| !l.trim_start().starts_with("at ") && !l.starts_with("--- End of stack trace")).collect()
}

/// The first line that is another one.
fn difference(want: &[u8], has: &[u8]) -> String {
    let (a, b) = (String::from_utf8_lossy(want), String::from_utf8_lossy(has));
    let (mut a, mut b) = (a.split('\n'), b.split('\n'));
    let mut n = 0;
    loop {
        n += 1;
        let (x, y) = (a.next(), b.next());
        if x != y {
            let short = |s: Option<&str>| s.map_or("nothing".into(), |s| format!("{:?}", s.chars().take(70).collect::<String>()));
            return format!("line {n} should be {} and is {}", short(x), short(y));
        }
        if x.is_none() {
            return String::new();
        }
    }
}

/// Programs that are built at the same time.
const JOBS: usize = 8;

/// One program with many tests. An error is about all of them.
fn one(out: &Path, translator: &str, runtime: &str, libs: &str, name: &str, mut tests: Vec<String>, most: u64, put: &(dyn Fn(String, String) + Sync)) -> Result<(), (&'static str, String)> {
    let dir = out.join("blood").join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let src = dir.join("src");
    // Until everything compiles: what does not is taken out.
    for round in 0.. {
        fs::write(dir.join("list.txt"), tests.iter().map(|t| format!("{}\n", out.join("bin").join(t).join(format!("{t}.dll")).display())).collect::<String>()).unwrap();
        let d = run(Command::new(translator).arg("tests").arg(runtime).arg(&src).arg(dir.join("list.txt")).arg(out.join("lib")).arg(libs), Duration::from_secs(40));
        fs::write(dir.join("translator.txt"), [&d.out[..], &d.err].concat()).unwrap();
        if d.code != 0 {
            let why = if d.code == -1 { "it takes too long".to_string() } else { String::from_utf8_lossy(&d.err).lines().last().unwrap_or("").to_string() };
            return Err(("the translator stops", why));
        }
        // Some tests have functions of several thousand lines, to try the compiler of .NET. The one of Blood needs minutes for each.
        let long: Vec<String> = tests.iter().filter(|t| fs::read_dir(src.join(t)).is_ok_and(|d| d.flatten().any(|f| f.metadata().is_ok_and(|m| m.len() > most)))).cloned().collect();
        if !long.is_empty() {
            long.iter().for_each(|t| put("not tried, because it has very long functions".into(), t.clone()));
            tests.retain(|t| !long.contains(t));
            if tests.is_empty() {
                return Ok(());
            }
            continue;
        }
        let d = run(Command::new("blood").args(["build", "--symbols", "--all-errors", "-o", "prog"]).current_dir(&src), Duration::from_secs(900));
        let text = String::from_utf8_lossy(&[&d.out[..], &d.err].concat()).into_owned();
        fs::write(dir.join(format!("blood-{round}.txt")), &text).unwrap();
        if d.code == 0 {
            break;
        }
        // The files that are refused begin with the name of the test.
        let mut bad: HashMap<String, String> = HashMap::new();
        let known: HashSet<&String> = tests.iter().collect();
        let mut said = "";
        for l in text.lines() {
            if l.starts_with('[') || l.starts_with("error") {
                said = l;
                // The function that begins a test: something that it calls is not there.
                if let Some(i) = l.split("sdafny.program").nth(1).and_then(|r| r.split(')').next()).and_then(|n| n.parse::<usize>().ok()) {
                    bad.entry(tests[i].clone()).or_insert(said.to_string());
                }
            }
            if let Some((_, r)) = l.trim_start().split_once("--> ") {
                if let Some(t) = r.split('/').next().filter(|t| known.contains(&t.to_string())) {
                    bad.entry(t.to_string()).or_insert(said.to_string());
                }
            }
        }
        if bad.is_empty() || round > 5 {
            return Err(("Blood refuses the library", text.lines().next().unwrap_or("").to_string()));
        }
        for (t, e) in &bad {
            put("Blood refuses it".into(), format!("{t}: {e}"));
        }
        tests.retain(|t| !bad.contains_key(t));
        if tests.is_empty() {
            return Ok(());
        }
    }
    let prog = src.join("prog");
    let results = parallel(tests.len(), 24, |i| {
        let t = &tests[i];
        let d = run(Command::new(&prog).arg(i.to_string()).current_dir(out.join("bin").join(t)), Duration::from_secs(60));
        let code: i32 = fs::read_to_string(out.join("net").join(format!("{t}.code"))).unwrap().parse().unwrap();
        let text = fs::read(out.join("net").join(format!("{t}.out"))).unwrap();
        fs::write(dir.join(format!("{t}.out")), &d.out).unwrap();
        fs::write(dir.join(format!("{t}.err")), &d.err).unwrap();
        let err = String::from_utf8_lossy(&d.err).into_owned();
        let first = err.lines().next().unwrap_or("").to_string();
        if d.code == code && d.out == text {
            return ("the same as with .NET".to_string(), t.clone());
        }
        if d.code == code && out.join("net").join(format!("{t}.again")).exists() {
            return ("the same exit code, and .NET prints something else each time".to_string(), t.clone());
        }
        if d.code == code && without_traces(&d.out) == without_traces(&text) {
            return ("the same but for stack traces".to_string(), t.clone());
        }
        match d.code {
            70 => ("not there yet".into(), format!("{t}: {first}")),
            -1 => ("takes too long".into(), t.clone()),
            101 => ("a trap".into(), format!("{t}: {first}")),
            134 | 139 | 135 | 136 => ("ends in the middle".into(), format!("{t}: {} {first}", d.code)),
            c if c != code => ("another exit code".into(), format!("{t}: {c} and not {code}, {first} {}", difference(&text, &d.out))),
            _ => ("another text".into(), format!("{t}: {}", difference(&text, &d.out))),
        }
    });
    results.into_iter().for_each(|(k, v)| put(k, v));
    // The code is large, and only what failed is of interest.
    let _ = fs::remove_file(&prog);
    Ok(())
}

fn blood(at: &[&str]) {
    let [out, translator, runtime, libs, parts @ ..] = at else { panic!("see the first lines of main.rs") };
    let out = fs::canonicalize(out).unwrap();
    let list = fs::read_to_string(out.join("list.txt")).unwrap();
    // How many tests are in one program, and how many bytes of code a test may have in one file.
    let (mut size, mut most) = (200, 250_000);
    let mut want: Vec<&str> = vec![];
    for p in parts {
        match p.split_once('=') {
            Some(("--group", n)) => size = n.parse().unwrap(),
            Some(("--most", n)) => most = n.parse().unwrap(),
            _ => want.push(p),
        }
    }
    let all: Vec<&str> = list.lines().filter(|n| want.is_empty() || want.iter().any(|w| n.starts_with(w))).collect();
    let groups: Vec<&[&str]> = all.chunks(size).collect();
    println!("{} tests in {} programs", all.len(), groups.len());
    let start = Instant::now();
    let report: Mutex<BTreeMap<String, Vec<String>>> = Mutex::new(BTreeMap::new());
    let put = |k: String, v: String| report.lock().unwrap().entry(k).or_default().push(v);
    // Groups that are too much for the translator or for Blood come back in halves.
    let todo: Mutex<Vec<(String, Vec<String>)>> = Mutex::new(groups.iter().enumerate().rev().map(|(g, l)| (g.to_string(), l.iter().map(|s| s.to_string()).collect())).collect());
    let busy = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for _ in 0..JOBS {
            s.spawn(|| {
                loop {
                    busy.fetch_add(1, Ordering::SeqCst);
                    let Some((name, tests)) = todo.lock().unwrap().pop() else {
                        busy.fetch_sub(1, Ordering::SeqCst);
                        if busy.load(Ordering::SeqCst) == 0 {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    };
                    if let Err((what, why)) = one(&out, translator, runtime, libs, &name, tests.clone(), most, &put) {
                        if tests.len() == 1 {
                            put(what.to_string(), format!("{}: {why}", tests[0]));
                        } else {
                            println!("  {name} with {} tests: {what}: {}", tests.len(), why.chars().take(200).collect::<String>());
                            let (a, b) = tests.split_at(tests.len() / 2);
                            let mut t = todo.lock().unwrap();
                            t.push((format!("{name}a"), a.to_vec()));
                            t.push((format!("{name}b"), b.to_vec()));
                        }
                    } else {
                        println!("  {name} is done after {:?}", start.elapsed());
                    }
                    busy.fetch_sub(1, Ordering::SeqCst);
                }
            });
        }
    });
    let mut r = report.into_inner().unwrap();
    let mut s = String::new();
    for (k, l) in &mut r {
        l.sort();
        println!("{:6} {k}", l.len());
        s += &format!("{k}: {}\n", l.len());
        if !k.starts_with("the same") {
            l.iter().for_each(|x| s += &format!("  {x}\n"));
        }
    }
    let name = if want.is_empty() { "result.txt".into() } else { format!("result-{}.txt", want.join("-")) };
    fs::write(out.join(name), s).unwrap();
    println!("after {:?}", start.elapsed());
}

/// Builds single programs with both, and compares what they print, on both outputs, and how they end.
fn programs(at: &[&str]) {
    let [files, out, dotnet, csc, translator, runtime, libs] = at else { panic!("see the first lines of main.rs") };
    fs::create_dir_all(out).unwrap();
    let out = fs::canonicalize(out).unwrap();
    let mut l: Vec<PathBuf> = fs::read_dir(libs).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "dll") && p.file_name().is_some_and(|n| n.to_str().unwrap().starts_with("System.") && !n.to_str().unwrap().contains("Native") && !n.to_str().unwrap().starts_with("System.CommandLine"))).collect();
    l.sort();
    let t = Tools { root: files.into(), out: out.clone(), dotnet: dotnet.to_string(), csc: csc.to_string(), ilasm: String::new(), libs: l };
    let mut all: Vec<PathBuf> = if Path::new(files).is_dir() { fs::read_dir(files).unwrap().map(|e| e.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "cs")).collect() } else { vec![files.into()] };
    all.sort();
    let mut bad = 0;
    for f in all {
        let name = f.file_stem().unwrap().to_str().unwrap().to_string();
        // What the program finds by names while it runs stands in a directory beside it, as for Dafny.
        let beside = f.with_extension("");
        let runtime = if beside.is_dir() { format!("{runtime},{}", beside.display()) } else { runtime.to_string() };
        let dir = out.join(&name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let to = dir.join(format!("{name}.dll"));
        let r = t.compile(&Project { name: name.clone(), sources: vec![f], refs: vec![], il: false, xml: String::new() }, true, &[], &to).and_then(|_| {
            fs::write(dir.join(format!("{name}.runtimeconfig.json")), "{\"runtimeOptions\":{\"tfm\":\"net8.0\",\"framework\":{\"name\":\"Microsoft.NETCore.App\",\"version\":\"8.0.0\"}}}").unwrap();
            let want = run(Command::new(dotnet).arg("exec").arg(&to).current_dir(&out), Duration::from_secs(60));
            let d = run(Command::new(translator).arg("write").arg(&runtime).arg(dir.join("src")).arg(&to).arg(libs), Duration::from_secs(300));
            if d.code != 0 {
                return Err(format!("the translator stops: {}", String::from_utf8_lossy(&d.err)));
            }
            let d = run(Command::new("blood").args(["build", "--symbols", "-o", "prog"]).current_dir(dir.join("src")), Duration::from_secs(900));
            if d.code != 0 {
                return Err(format!("Blood refuses it: {}", String::from_utf8_lossy(&[d.out, d.err].concat())));
            }
            let has = run(Command::new(dir.join("src/prog")).current_dir(&out), Duration::from_secs(60));
            if (want.code, &want.out, &want.err) != (has.code, &has.out, &has.err) {
                return Err(format!("exit code {} and {}, {}, {}", want.code, has.code, difference(&want.out, &has.out), difference(&want.err, &has.err)));
            }
            Ok(())
        });
        match r {
            Ok(()) => println!("{name}: the same"),
            Err(e) => {
                bad += 1;
                println!("{name}: {e}");
            }
        }
    }
    std::process::exit((bad > 0) as i32);
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let at: Vec<&str> = args.iter().map(|s| s.as_str()).collect();
    match at.split_first() {
        Some((&"net", r)) => net(r),
        Some((&"twice", r)) => twice(r),
        Some((&"programs", r)) => programs(r),
        Some((&"blood", r)) => blood(r),
        Some((&"random", r)) => random(r),
        _ => eprintln!("dotnet-tests net TESTS OUT DOTNET CSC ILASM LIBS [PART...]\ndotnet-tests twice OUT DOTNET\ndotnet-tests blood OUT TRANSLATOR RUNTIME LIBS [PART...]\ndotnet-tests programs DIR OUT DOTNET CSC TRANSLATOR RUNTIME LIBS\ndotnet-tests random FILES OUT DOTNET CSC LIBS"),
    }
}
