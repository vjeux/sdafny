//! Which loops have to look whether the collector waits for them. All threads stop at calls while it works, but a loop without calls can wait for what
//! another thread does, and that one stands still. A loop that counts, or goes on by some other step of its own, ends without that.

use crate::il::Bin;
use crate::ir::*;
use std::collections::{HashMap, HashSet};

/// The blocks that have to begin with such a look. `calls` says for a statement whether it looks by itself.
pub fn missing(u: &Unit, calls: impl Fn(&Stm) -> bool) -> Vec<usize> {
    let mut left: HashSet<usize> = (0..u.blocks.len()).filter(|b| !u.blocks[*b].stms.iter().any(&calls)).collect();
    // Most methods have no loop at all.
    if !u.blocks.iter().enumerate().any(|(i, b)| b.end.next().iter().any(|t| *t <= i)) && cycles(u, &left).is_empty() {
        return vec![];
    }
    let mut out = vec![];
    let mut counted = false;
    loop {
        let all = cycles(u, &left);
        if all.is_empty() {
            out.sort();
            return out;
        }
        for c in all {
            if !counted {
                steps(u, &c).iter().for_each(|b| {
                    left.remove(b);
                });
                continue;
            }
            // Where it is entered.
            let to = c.iter().copied().filter(|b| u.blocks.iter().enumerate().any(|(i, x)| !c.contains(&i) && x.end.next().contains(b))).min().or(c.iter().copied().min()).unwrap();
            out.push(to);
            left.remove(&to);
        }
        counted = true;
    }
}

/// The blocks of a loop that change what decides about its end, by a step from the value it had.
fn steps(u: &Unit, c: &HashSet<usize>) -> Vec<usize> {
    let mut from: HashMap<V, HashSet<V>> = HashMap::new();
    let mut sums: HashSet<V> = HashSet::new();
    for s in c.iter().flat_map(|b| &u.blocks[*b].stms) {
        let Some(d) = s.dst else { continue };
        // `i = (i + 1) & 1023` and `d = d * 2` go on forever: only sums and differences get somewhere.
        if matches!(s.op, Op::Bin(b, _) | Op::Exact(b, _) if !matches!(b, Bin::Add | Bin::Sub)) {
            continue;
        }
        if matches!(s.op, Op::Copy | Op::Bin(..) | Op::Exact(..) | Op::Conv(..) | Op::ConvExact(..) | Op::Shift | Op::Between | Op::Cmp(..) | Op::CmpOr(..) | Op::Not(_) | Op::Neg(_) | Op::Flip | Op::Same(_) | Op::SameLoc(_)) {
            from.entry(d).or_default().extend(s.args.iter().filter_map(|a| if let Arg::Val(Opd::Var(v)) = a { Some(*v) } else { None }));
            if matches!(s.op, Op::Bin(..) | Op::Exact(..) | Op::Shift) {
                sums.insert(d);
            }
        }
    }
    let all = |v: V| {
        let mut seen = HashSet::new();
        let mut todo = vec![v];
        while let Some(v) = todo.pop() {
            for x in from.get(&v).into_iter().flatten() {
                if seen.insert(*x) {
                    todo.push(*x);
                }
            }
        }
        seen
    };
    let mut decide: HashSet<V> = HashSet::new();
    for b in c {
        if let End::If(Opd::Var(v), ..) | End::Switch(Opd::Var(v), ..) = &u.blocks[*b].end {
            if u.blocks[*b].end.next().iter().any(|t| !c.contains(t)) {
                decide.insert(*v);
                decide.extend(all(*v));
            }
        }
    }
    let goes: HashSet<V> = decide.into_iter().filter(|v| { let a = all(*v); a.contains(v) && (sums.contains(v) || a.iter().any(|x| sums.contains(x) && all(*x).contains(v))) }).collect();
    // One that gets a new value somewhere in the loop, and not by a step from its own, can begin again and again: `if (i == n && !done) i = 0`. So can those that it goes through.
    let steady = |v: V| c.iter().flat_map(|b| &u.blocks[*b].stms).filter(|s| s.dst == Some(v)).all(|s| s.args.iter().any(|a| if let Arg::Val(Opd::Var(x)) = a { *x == v || all(*x).contains(&v) } else { false }));
    let goes: HashSet<V> = goes.into_iter().filter(|v| all(*v).into_iter().filter(|x| all(*x).contains(v)).all(steady)).collect();
    c.iter().copied().filter(|b| u.blocks[*b].stms.iter().any(|s| s.dst.is_some_and(|d| goes.contains(&d)))).collect()
}

/// The sets of blocks in which each one leads to each other one.
fn cycles(u: &Unit, of: &HashSet<usize>) -> Vec<HashSet<usize>> {
    let n = u.blocks.len();
    let (mut index, mut low, mut on) = (vec![usize::MAX; n], vec![0; n], vec![false; n]);
    let (mut stack, mut out, mut count) = (vec![], vec![], 0);
    let next: Vec<Vec<usize>> = u.blocks.iter().enumerate().map(|(i, b)| if of.contains(&i) { b.end.next().into_iter().filter(|t| of.contains(t)).collect() } else { vec![] }).collect();
    for s in 0..n {
        if !of.contains(&s) || index[s] != usize::MAX {
            continue;
        }
        let mut work = vec![(s, 0)];
        while let Some((x, i)) = work.pop() {
            if i == 0 {
                index[x] = count;
                low[x] = count;
                count += 1;
                stack.push(x);
                on[x] = true;
            } else {
                low[x] = low[x].min(low[next[x][i - 1]]);
            }
            if let Some(k) = (i..next[x].len()).find(|k| { let t = next[x][*k]; if on[t] { low[x] = low[x].min(index[t]) }; index[t] == usize::MAX }) {
                work.push((x, k + 1));
                work.push((next[x][k], 0));
                continue;
            }
            if low[x] == index[x] {
                let mut c = HashSet::new();
                loop {
                    let y = stack.pop().unwrap();
                    on[y] = false;
                    c.insert(y);
                    if y == x {
                        break;
                    }
                }
                if c.len() > 1 || next[x].contains(&x) {
                    out.push(c);
                }
            }
        }
    }
    out
}
