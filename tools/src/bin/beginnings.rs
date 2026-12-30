//! Puts recorded questions with the same beginning next to each other, for the changed Z3 in `levers/`.
//!
//!     beginnings --questions DIR --out PREFIX [--lists N]
//!
//! The beginning of a question is everything up to `(push 1)`. This writes the names of all questions to PREFIX-0.txt,
//! PREFIX-1.txt and so on, one list for each of N processes that will run side by side. A beginning is in one list only,
//! and the lists have about the same number of questions.
use std::collections::HashMap;
use std::path::PathBuf;
use std::{env, fs};

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    let (mut dir, mut out, mut lists) = (String::new(), String::new(), 1usize);
    for pair in args.chunks(2) {
        match (pair[0].as_str(), pair.get(1)) {
            ("--questions", Some(v)) => dir = v.clone(),
            ("--out", Some(v)) => out = v.clone(),
            ("--lists", Some(v)) => lists = v.parse().expect("--lists wants a number"),
            _ => panic!("beginnings --questions DIR --out PREFIX [--lists N]"),
        }
    }
    let mut files: Vec<PathBuf> = fs::read_dir(&dir).expect("read the directory").filter_map(|e| Some(e.ok()?.path())).filter(|p| p.extension().is_some_and(|x| x == "smt2")).collect();
    files.sort();
    let mut place: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<Vec<&PathBuf>> = vec![];
    for f in &files {
        let text = fs::read_to_string(f).expect("read a question");
        let Some(end) = text.find("(push 1)\n") else {
            eprintln!("{}: no (push 1), left out", f.display());
            continue;
        };
        let k = *place.entry(text[..end].to_string()).or_insert_with(|| {
            groups.push(vec![]);
            groups.len() - 1
        });
        groups[k].push(f);
    }
    let different = groups.len();
    groups.sort_by_key(|g| std::cmp::Reverse(g.len()));
    let mut parts: Vec<Vec<&PathBuf>> = vec![vec![]; lists];
    for g in groups {
        parts.iter_mut().min_by_key(|p| p.len()).unwrap().extend(g);
    }
    for (i, p) in parts.iter().enumerate() {
        let text: String = p.iter().map(|f| format!("{}\n", f.display())).collect();
        fs::write(format!("{out}-{i}.txt"), text).expect("write a list");
    }
    println!("{} questions with {different} different beginnings in {lists} lists", files.len());
}
