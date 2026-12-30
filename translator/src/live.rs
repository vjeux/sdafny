//! Which references have to survive a collection. The collector never moves an object, and it sees the frames of the methods, not the
//! variables. So a variable that is needed behind a call which can collect has a copy in the frame. Each method sees to its own variables: also
//! to its arguments, if it needs them after such a call.

use crate::ir::*;
use crate::layout;
use crate::natives::{self, GC};
use crate::program::Program;
use crate::reach::Fun;
use std::collections::{BTreeSet, HashMap, HashSet};

pub struct Roots {
    /// For a variable, the places in the frame for each reference in it.
    pub of: HashMap<V, Vec<(u32, u32)>>,
    /// Words that they take.
    pub words: u32,
    /// For each `try`, the variables that its handlers or what comes behind them can still read.
    pub handled: HashMap<usize, HashSet<V>>,
}

/// The variables that a statement reads, those that it gives a new value, and those that it changes.
pub fn touches(s: &Stm) -> (Vec<V>, Option<V>, Vec<V>) {
    let mut reads = vec![];
    let mut changes = vec![];
    let opd = |o: &Opd, r: &mut Vec<V>| {
        if let Opd::Var(v) = o {
            r.push(*v)
        }
    };
    for a in &s.args {
        match a {
            Arg::Val(o) => opd(o, &mut reads),
            Arg::Lend(v, _) => {
                reads.push(*v);
                changes.push(*v);
            }
        }
    }
    if let Op::Load(p, _) | Op::Store(p, _) | Op::Addr(p) = &s.op {
        match &p.base {
            Base::Var(v) => {
                reads.push(*v);
                if matches!(s.op, Op::Store(..)) {
                    changes.push(*v);
                }
            }
            Base::Obj(o) | Base::Loc(o, _) | Base::Ptr(o, _) | Base::Odd(o, _) => opd(o, &mut reads),
            Base::Static => {}
        }
    }
    (reads, s.dst, changes)
}
pub fn end_reads(e: &End) -> Vec<V> {
    match e {
        End::If(Opd::Var(v), ..) | End::Switch(Opd::Var(v), ..) | End::Ret(Some(Opd::Var(v))) | End::Throw(Opd::Var(v)) | End::Filtered(Opd::Var(v)) => vec![*v],
        _ => vec![],
    }
}

pub fn roots(p: &Program, f: Fun, u: &Unit) -> Roots {
    let n = u.blocks.len();
    // Variables with references that lie in no frame.
    let refs: Vec<Vec<u32>> = u.vars.iter().map(|v| if v.framed { vec![] } else { layout::refs(v.ty) }).collect();
    let has = |v: V| !refs[v as usize].is_empty();
    let collects = |s: &Stm| (p.own_fx(s) | p.call_fx(s)) & GC != 0;
    if p.fun_fx(f) & GC == 0 {
        return Roots { of: HashMap::new(), words: 0, handled: HashMap::new() };
    }
    let lent: Vec<V> = (0..u.vars.len() as V).filter(|v| matches!(u.vars[*v as usize].kind, VKind::Lent(_)) && has(*v)).collect();
    // The handlers that can run after a block.
    let handlers = |b: usize| -> Vec<usize> {
        let mut v = vec![];
        let mut r = u.blocks[b].region;
        while r != 0 {
            if let Part::Try(h) = &u.regions[r].part {
                for h in h {
                    v.push(u.regions[*h].entry);
                    if let Part::Filter(_, w) = u.regions[*h].part {
                        v.push(u.regions[w].entry);
                    }
                }
            }
            r = u.regions[r].parent;
        }
        v
    };
    // The end of a `finally` leads to wherever somebody wanted to go through it.
    let mut next: Vec<Vec<usize>> = u.blocks.iter().map(|b| b.end.next()).collect();
    for (b, x) in u.blocks.iter().enumerate() {
        if let End::Leave(t) = x.end {
            let mut r = x.region;
            while r != 0 && !inside(u, u.blocks[t].region, r) {
                if let Part::Try(h) = &u.regions[r].part {
                    if u.regions[h[0]].part == Part::Finally {
                        next[b].push(u.regions[h[0]].entry);
                        for (d, y) in u.blocks.iter().enumerate() {
                            if matches!(y.end, End::Done) && y.region == h[0] && !next[d].contains(&t) {
                                next[d].push(t);
                            }
                        }
                    }
                }
                r = u.regions[r].parent;
            }
        }
    }
    let caught: HashMap<usize, V> = u
        .regions
        .iter()
        .flat_map(|r| match r.part {
            Part::Catch(_, v) => vec![(r.entry, v)],
            Part::Filter(v, w) => vec![(r.entry, v), (u.regions[w].entry, v)],
            _ => vec![],
        })
        .collect();
    let mut live: Vec<HashSet<V>> = vec![HashSet::new(); n];
    let through = |b: usize, live: &[HashSet<V>], mut each: Option<&mut dyn FnMut(&Stm, &HashSet<V>)>| -> HashSet<V> {
        let mut now: HashSet<V> = lent.iter().copied().collect();
        next[b].iter().for_each(|t| now.extend(&live[*t]));
        let mut always: HashSet<V> = HashSet::new();
        handlers(b).iter().for_each(|h| {
            always.extend(&live[*h]);
            if let Some(v) = caught.get(h) {
                always.remove(v);
            }
        });
        now.extend(&always);
        now.extend(end_reads(&u.blocks[b].end).into_iter().filter(|v| has(*v)));
        for s in u.blocks[b].stms.iter().rev() {
            let (reads, dst, _) = touches(s);
            if let Some(d) = dst {
                if !always.contains(&d) && !u.vars[d as usize].pinned {
                    now.remove(&d);
                }
            }
            if let Some(f) = &mut each {
                f(s, &now);
            }
            now.extend(reads.into_iter().filter(|v| has(*v)));
        }
        now
    };
    loop {
        let mut same = true;
        for b in (0..n).rev() {
            let new = through(b, &live, None);
            if new.len() != live[b].len() {
                live[b] = new;
                same = false;
            }
        }
        if same {
            break;
        }
    }
    let mut need: BTreeSet<V> = BTreeSet::new();
    let pinned: Vec<V> = (0..u.vars.len() as V).filter(|v| u.vars[*v as usize].pinned && has(*v)).collect();
    let mut at: Vec<HashSet<V>> = vec![];
    for b in 0..n {
        let mut see = |s: &Stm, now: &HashSet<V>| {
            let mut now = now.clone();
            // These make an object and put their arguments into it. And the runtime's functions leave it to their caller to keep the arguments.
            // A virtual call or a delegate can come to one of them, too.
            let by_hand = match &s.op {
                Op::Box(_) | Op::Delegate(..) | Op::Extra(..) => true,
                Op::Call(c) if c.by_class => p.slots_by_hand.contains(&c.m.shape()),
                Op::Call(c) => natives::of(c.m).is_some(),
                Op::Invoke(m) => p.invokes_by_hand.contains(&m.0.owner.shape()),
                _ => false,
            };
            if by_hand {
                now.extend(touches(s).0.into_iter().filter(|v| has(*v)));
            }
            if collects(s) {
                need.extend(&now);
            }
            at.push(now);
        };
        through(b, &live, Some(&mut see));
    }
    // What a handler needs has to survive the making of the exception's object.
    for r in &u.regions {
        if matches!(r.part, Part::Catch(..) | Part::Filter(..) | Part::Finally | Part::Fault) {
            let l: Vec<V> = live[r.entry].iter().copied().filter(|v| caught.get(&r.entry) != Some(v)).collect();
            need.extend(l);
        }
    }
    need.extend(pinned.iter().copied());
    // A method with a frame looks at its start whether another thread wants to collect. The caller does not keep the arguments, so all that are read later have to be in the frame by then.
    if !need.is_empty() || u.vars.iter().any(|v| v.framed) || u.regions.iter().any(|r| matches!(r.part, Part::Try(_))) || u.blocks.iter().any(|b| b.stms.iter().any(|s| s.op == Op::Room)) {
        need.extend(u.params.iter().filter(|v| live[0].contains(v)));
    }
    // Two variables that never have a value at the same time can share a place.
    let list: Vec<V> = need.iter().copied().collect();
    let index: HashMap<V, usize> = list.iter().enumerate().map(|(i, v)| (*v, i)).collect();
    let share = list.len() < 1500;
    let mut meets: Vec<HashSet<usize>> = vec![HashSet::new(); list.len()];
    if share {
        at.extend(live.iter().cloned());
        for s in &at {
            let l: Vec<usize> = s.iter().filter_map(|v| index.get(v).copied()).collect();
            for a in &l {
                meets[*a].extend(&l);
            }
        }
        // A new value must not overwrite one that is still needed. A statement can give values to several variables: they are written one after the other.
        let mut meet = |a: V, b: V| {
            if let (Some(i), Some(k)) = (index.get(&a), index.get(&b)) {
                meets[*i].insert(*k);
                meets[*k].insert(*i);
            }
        };
        for b in 0..n {
            let mut see = |s: &Stm, now: &HashSet<V>| {
                let (_, dst, changes) = touches(s);
                let new: Vec<V> = dst.into_iter().chain(changes).collect();
                for d in &new {
                    now.iter().chain(&new).for_each(|v| meet(*d, *v));
                }
            };
            through(b, &live, Some(&mut see));
        }
        // All arguments are written when a method begins, also one whose value nobody reads.
        for a in &u.params {
            u.params.iter().for_each(|b| meet(*a, *b));
        }
        // So is an exception when its handler begins.
        for (entry, v) in &caught {
            live[*entry].iter().for_each(|w| meet(*v, *w));
        }
        // An address into a pinned object can be in use after the last look at its variable.
        for a in &pinned {
            list.iter().for_each(|v| meet(*a, *v));
        }
    }
    let mut of: HashMap<V, Vec<(u32, u32)>> = HashMap::new();
    let mut words = 0;
    for (i, v) in list.iter().enumerate() {
        let r = &refs[*v as usize];
        let taken: HashSet<u32> = if share { meets[i].iter().filter(|k| **k != i).filter_map(|k| of.get(&list[*k])).flatten().map(|x| x.1).collect() } else { (0..words).collect() };
        let mut l = vec![];
        let mut k = 0;
        for off in r {
            while taken.contains(&k) {
                k += 1;
            }
            l.push((*off, k));
            k += 1;
        }
        words = words.max(k);
        of.insert(*v, l);
    }
    let handled = u.regions.iter().enumerate().filter_map(|(i, r)| match &r.part {
        Part::Try(hs) => Some((i, hs.iter().flat_map(|h| {
            let when = if let Part::Filter(_, w) = u.regions[*h].part { Some(u.regions[w].entry) } else { None };
            [Some(u.regions[*h].entry), when].into_iter().flatten().flat_map(|e| live[e].iter().copied().filter(|v| caught.get(&e) != Some(v)).collect::<Vec<_>>()).collect::<Vec<_>>()
        }).collect())),
        _ => None,
    }).collect();
    Roots { of, words, handled }
}
fn inside(u: &Unit, mut r: usize, outer: usize) -> bool {
    loop {
        if r == outer {
            return true;
        }
        if r == 0 {
            return false;
        }
        r = u.regions[r].parent;
    }
}
