//! Blood has loops, conditions and `match`, but no `goto`. This puts the blocks of a method into that form: "Beyond Relooper" by Norman Ramsey,
//! ICFP 2022. A block that several ways lead to comes behind the code that jumps to it, and that code stands in a block that can be left.
//! A loop that can be entered in the middle, as in the state machines of `yield` and `await`, gets one entrance that chooses where to go on.

use crate::ir::*;
use std::collections::{BTreeMap, HashMap, HashSet};

/// Code with structure. Labels are numbers of blocks.
#[derive(Clone, Debug)]
pub enum Node {
    Stm(Stm),
    If(Opd, Vec<Node>, Vec<Node>),
    Switch(Opd, Vec<(Vec<usize>, Vec<Node>)>, Vec<Node>),
    /// It begins again when its end is reached.
    Loop(usize, Vec<Node>),
    /// Runs once.
    Block(usize, Vec<Node>),
    /// A part of a long list, so that its variables end with it.
    Part(Vec<Node>),
    /// Leaves the block or the loop with that label, or goes on with the next round of the loop.
    Exit(usize),
    Next(usize),
    Ret(Option<Opd>),
    Throw(Opd),
    Again,
    Fail(&'static str),
    Filtered(Opd),
    /// The region, what it watches, and its handlers. Each one is a region with its code; a filter has that of its condition first.
    Try(usize, Vec<Node>, Vec<(usize, Vec<Node>, Vec<Node>)>),
    /// Remembers where to go behind a `finally`, or which entrance of a loop is meant: a variable and its value.
    Go(usize, usize),
    /// Chooses by such a variable.
    Where(usize, Vec<(usize, Vec<Node>)>),
}

/// What stands for a block, for a `try` with its handlers, or for the entrance of a loop.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
enum Kind {
    Block(usize),
    Try(usize),
    Door(usize),
}
struct Graph {
    nodes: Vec<Kind>,
    next: Vec<Vec<usize>>,
    /// Jumps from one node to another that go through a door: which door, and what to tell it.
    through: HashMap<(usize, usize), (usize, usize)>,
    /// For each node, those that it alone leads to, and whether several ways lead to it.
    below: Vec<Vec<usize>>,
    meets: Vec<bool>,
    order: Vec<usize>,
    entry: usize,
}

pub struct Flow<'a> {
    u: &'a Unit,
    /// For each region, the blocks that it leads to outside of itself.
    out: Vec<Vec<usize>>,
    graphs: HashMap<usize, Graph>,
    /// Variables for doors come after the numbers of the regions.
    doors: usize,
}

const DOOR: usize = 1 << 20;
/// The label around the code of a `finally` or a `fault`.
const DONE: usize = DOOR * 4;

/// The code of a method.
pub fn structure(u: &Unit) -> Vec<Node> {
    let mut f = Flow { u, out: vec![vec![]; u.regions.len()], graphs: HashMap::new(), doors: 0 };
    for r in 0..u.regions.len() {
        let mut v: Vec<usize> = vec![];
        for b in &u.blocks {
            if f.within(b.region, r) {
                v.extend(b.end.next().into_iter().filter(|t| !f.within(u.blocks[*t].region, r)));
            }
        }
        v.sort();
        v.dedup();
        f.out[r] = v;
    }
    let v = f.region(0);
    flat(finish(v), &mut 0)
}

/// Blood looks up a name 512 levels deep at most, and each `let` is a level for all that stands behind it, with one more for what is no `let`. This is how many levels there can be.
fn levels(v: &[Node]) -> usize {
    let (mut here, mut most) = (0, 0);
    for n in v {
        let below = match n {
            Node::Stm(s) => {
                here += if s.dst.is_some() { 2 } else { 1 };
                0
            }
            Node::If(_, a, b) => levels(a).max(levels(b)),
            Node::Switch(_, arms, d) => arms.iter().map(|a| levels(&a.1)).max().unwrap_or(0).max(levels(d)),
            Node::Where(_, arms) => arms.iter().map(|a| levels(&a.1)).max().unwrap_or(0),
            Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => levels(b),
            Node::Try(_, b, hs) => hs.iter().map(|h| levels(&h.1).max(levels(&h.2))).max().unwrap_or(0).max(levels(b)),
            _ => 0,
        };
        most = most.max(here + below + 2);
    }
    most
}
/// Cuts long lists into parts where there are too many levels, each time where the fewest variables are used on both sides.
pub fn parts(v: Vec<Node>) -> Vec<Node> {
    const MOST: usize = 360;
    const LONG: usize = 90;
    if levels(&v) <= MOST {
        return v;
    }
    let mut v: Vec<Node> = v
        .into_iter()
        .map(|n| match n {
            Node::If(c, a, b) => Node::If(c, parts_of(a), parts_of(b)),
            Node::Switch(c, arms, d) => Node::Switch(c, arms.into_iter().map(|(k, b)| (k, parts_of(b))).collect(), parts_of(d)),
            Node::Where(c, arms) => Node::Where(c, arms.into_iter().map(|(k, b)| (k, parts_of(b))).collect()),
            Node::Loop(l, b) => Node::Loop(l, parts_of(b)),
            Node::Block(l, b) => Node::Block(l, parts_of(b)),
            Node::Try(t, b, hs) => Node::Try(t, parts_of(b), hs.into_iter().map(|(h, w, c)| (h, w, parts_of(c))).collect()),
            n => n,
        })
        .collect();
    let cost = |n: &Node| match n {
        Node::Stm(s) if s.dst.is_some() => 2,
        _ => 1,
    };
    if v.iter().map(cost).sum::<usize>() <= LONG {
        return v;
    }
    // Where each variable is used first and last.
    let mut ends: HashMap<V, (usize, usize)> = HashMap::new();
    for (i, n) in v.iter().enumerate() {
        let mut all = vec![];
        used(n, &mut all);
        all.into_iter().for_each(|x| {
            ends.entry(x).or_insert((i, i)).1 = i;
        });
    }
    let mut across = vec![0usize; v.len() + 1];
    ends.values().for_each(|(a, z)| (a + 1..=*z).for_each(|i| across[i] += 1));
    let mut cuts = vec![];
    let mut from = 0;
    while from < v.len() {
        let (mut sum, mut best) = (0, None);
        let mut i = from;
        while i < v.len() && sum <= LONG {
            sum += cost(&v[i]);
            i += 1;
            if sum > LONG / 2 && best.is_none_or(|b: usize| across[i] <= across[b]) {
                best = Some(i);
            }
        }
        from = if i == v.len() && sum <= LONG { i } else { best.unwrap() };
        cuts.push(from);
    }
    let mut out = vec![];
    let mut at = 0;
    for c in cuts {
        let rest = v.split_off(c - at);
        out.push(Node::Part(std::mem::replace(&mut v, rest)));
        at = c;
    }
    out
}
fn parts_of(v: Vec<Node>) -> Vec<Node> {
    parts(v)
}
/// All variables that stand in some code.
fn used(n: &Node, all: &mut Vec<V>) {
    let mut opd = |o: &Opd| {
        if let Opd::Var(v) = o {
            all.push(*v);
        }
    };
    match n {
        Node::Stm(s) => {
            let (r, d, c) = crate::live::touches(s);
            all.extend(r);
            all.extend(d);
            all.extend(c);
        }
        Node::If(c, a, b) => {
            opd(c);
            a.iter().chain(b).for_each(|n| used(n, all));
        }
        Node::Switch(c, arms, d) => {
            opd(c);
            arms.iter().flat_map(|a| &a.1).chain(d).for_each(|n| used(n, all));
        }
        Node::Where(_, arms) => arms.iter().flat_map(|a| &a.1).for_each(|n| used(n, all)),
        Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => b.iter().for_each(|n| used(n, all)),
        Node::Try(_, b, hs) => b.iter().chain(hs.iter().flat_map(|h| h.1.iter().chain(&h.2))).for_each(|n| used(n, all)),
        Node::Ret(Some(o)) | Node::Throw(o) | Node::Filtered(o) => opd(o),
        _ => {}
    }
}

/// How many conditions and loops stand in each other.
fn depth(v: &[Node]) -> usize {
    v.iter()
        .map(|n| match n {
            Node::If(_, a, b) => 1 + depth(a).max(depth(b)),
            Node::Switch(_, arms, d) => 2 + arms.iter().map(|a| depth(&a.1)).max().unwrap_or(0).max(depth(d)),
            Node::Where(_, arms) => 2 + arms.iter().map(|a| depth(&a.1)).max().unwrap_or(0),
            Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => 1 + depth(b),
            Node::Try(_, b, hs) => 1 + hs.iter().map(|h| depth(&h.1).max(depth(&h.2))).max().unwrap_or(0).max(depth(b)),
            _ => 0,
        })
        .max()
        .unwrap_or(0)
}
/// Code that a branch goes on with stands behind the condition and not in it, if the other branch ends elsewhere. And where many conditions stand in each other, each one leaves the whole when it does not hold.
fn flat(v: Vec<Node>, labels: &mut usize) -> Vec<Node> {
    const DEEP: usize = 12;
    let mut out = vec![];
    for n in v {
        match n {
            Node::If(c, a, b) if a.is_empty() != b.is_empty() && depth(if a.is_empty() { &b } else { &a }) > DEEP && falls(if a.is_empty() { &b } else { &a }) => {
                *labels += 1;
                let l = (1 << 23) + *labels;
                let mut body = vec![];
                chain(c, a, b, l, &mut body, labels);
                out.push(Node::Block(l, body));
            }
            Node::If(c, a, b) => {
                let (a, b) = (flat(a, labels), flat(b, labels));
                if !a.is_empty() && !b.is_empty() && !falls(&b) && (falls(&a) || depth(&b) < depth(&a)) {
                    out.push(Node::If(c, vec![], b));
                    out.extend(a);
                } else if !a.is_empty() && !b.is_empty() && !falls(&a) {
                    out.push(Node::If(c, a, vec![]));
                    out.extend(b);
                } else {
                    out.push(Node::If(c, a, b));
                }
            }
            Node::Switch(c, arms, d) => out.push(Node::Switch(c, arms.into_iter().map(|(k, b)| (k, flat(b, labels))).collect(), flat(d, labels))),
            Node::Where(c, arms) => out.push(Node::Where(c, arms.into_iter().map(|(k, b)| (k, flat(b, labels))).collect())),
            Node::Loop(l, b) => out.push(Node::Loop(l, flat(b, labels))),
            Node::Block(l, b) => out.push(Node::Block(l, flat(b, labels))),
            Node::Try(t, b, hs) => out.push(Node::Try(t, flat(b, labels), hs.into_iter().map(|(h, w, c)| (h, flat(w, labels), flat(c, labels))).collect())),
            n => out.push(n),
        }
    }
    out
}
/// Conditions in each other as one row of them. What does not hold leaves the block `l`.
fn chain(c: Opd, a: Vec<Node>, b: Vec<Node>, l: usize, out: &mut Vec<Node>, labels: &mut usize) {
    let mut body = if a.is_empty() {
        out.push(Node::If(c, vec![Node::Exit(l)], vec![]));
        b
    } else {
        out.push(Node::If(c, vec![], vec![Node::Exit(l)]));
        a
    };
    let last = body.pop().unwrap();
    out.extend(flat(body, labels));
    match last {
        Node::If(c, a, b) if a.is_empty() != b.is_empty() => chain(c, a, b, l, out, labels),
        n => out.extend(flat(vec![n], labels)),
    }
}

impl<'a> Flow<'a> {
    fn within(&self, mut r: usize, outer: usize) -> bool {
        loop {
            if r == outer {
                return true;
            }
            if r == 0 {
                return false;
            }
            r = self.u.regions[r].parent;
        }
    }
    /// The `try` that a region is the code or a handler of.
    fn handlers(&self, t: usize) -> &[usize] {
        match &self.u.regions[t].part {
            Part::Try(v) => v,
            _ => unreachable!(),
        }
    }
    fn finally(&self, t: usize) -> bool {
        matches!(&self.u.regions[t].part, Part::Try(v) if self.u.regions[v[0]].part == Part::Finally)
    }
    /// The node for a block in the graph of a region: the block itself, or the `try` that it is in.
    fn node_of(&self, r: usize, b: usize) -> Option<Kind> {
        let mut k = self.u.blocks[b].region;
        if k == r {
            return Some(Kind::Block(b));
        }
        while k != 0 {
            let p = self.u.regions[k].parent;
            if p == r {
                return matches!(self.u.regions[k].part, Part::Try(_)).then_some(Kind::Try(k));
            }
            k = p;
        }
        None
    }

    fn region(&mut self, r: usize) -> Vec<Node> {
        let g = self.graph(r);
        self.graphs.insert(r, g);
        let e = self.graphs[&r].entry;
        self.tree(r, e)
    }

    /// The nodes of a region and the ways between them.
    fn graph(&mut self, r: usize) -> Graph {
        let mut nodes: Vec<Kind> = vec![];
        let mut index: HashMap<Kind, usize> = HashMap::new();
        let mut next: Vec<Vec<usize>> = vec![];
        let start = self.node_of(r, self.u.regions[r].entry).expect("a region begins in itself");
        let mut todo = vec![start];
        let mut edges: Vec<(usize, Kind)> = vec![];
        while let Some(k) = todo.pop() {
            if index.contains_key(&k) {
                continue;
            }
            let n = nodes.len();
            index.insert(k, n);
            nodes.push(k);
            next.push(vec![]);
            let targets: Vec<usize> = match k {
                Kind::Block(b) => self.u.blocks[b].end.next(),
                Kind::Try(t) => {
                    let mut v = self.out[t].clone();
                    for h in self.handlers(t) {
                        v.extend(&self.out[*h]);
                    }
                    v
                }
                Kind::Door(_) => unreachable!(),
            };
            for b in targets {
                if let Some(x) = self.node_of(r, b) {
                    edges.push((n, x));
                    todo.push(x);
                }
            }
        }
        for (n, k) in edges {
            let t = index[&k];
            if !next[n].contains(&t) {
                next[n].push(t);
            }
        }
        let mut g = Graph { nodes, next, through: HashMap::new(), below: vec![], meets: vec![], order: vec![], entry: 0 };
        self.doors(&mut g);
        g.dominate();
        g
    }

    /// Gives loops with several entrances one door.
    fn doors(&mut self, g: &mut Graph) {
        let mut todo: Vec<HashSet<usize>> = vec![(0..g.nodes.len()).collect()];
        while let Some(set) = todo.pop() {
            for c in components(g, &set) {
                if c.len() == 1 && !g.next[c[0]].contains(&c[0]) {
                    continue;
                }
                let inside: HashSet<usize> = c.iter().copied().collect();
                let mut entries: Vec<usize> = c.iter().copied().filter(|n| *n == g.entry || (0..g.nodes.len()).any(|p| !inside.contains(&p) && g.next[p].contains(n))).collect();
                entries.sort();
                if entries.len() <= 1 {
                    let mut rest = inside;
                    // Loops inside of this one: without the way back to its head.
                    if let Some(h) = entries.first() {
                        rest.remove(h);
                    }
                    todo.push(rest);
                    continue;
                }
                let d = g.nodes.len();
                g.nodes.push(Kind::Door(self.doors));
                self.doors += 1;
                g.next.push(entries.clone());
                for p in 0..d {
                    for (i, e) in entries.iter().enumerate() {
                        if let Some(k) = g.next[p].iter().position(|x| x == e) {
                            g.next[p].remove(k);
                            if !g.next[p].contains(&d) {
                                g.next[p].push(d);
                            }
                            g.through.insert((p, *e), (d, i));
                        }
                    }
                }
                if entries.contains(&g.entry) {
                    // The method itself begins in the loop: the door has to know that.
                    let i = entries.iter().position(|e| *e == g.entry).unwrap();
                    g.through.insert((usize::MAX, g.entry), (d, i));
                    g.entry = d;
                }
                let mut rest = inside;
                rest.insert(d);
                todo.push(rest);
            }
        }
    }

    /// A node, and all that it alone leads to.
    fn tree(&mut self, r: usize, n: usize) -> Vec<Node> {
        let g = &self.graphs[&r];
        let mut behind: Vec<usize> = g.below[n].iter().copied().filter(|c| g.meets[*c] || matches!(g.nodes[n], Kind::Try(t) if !self.finally(t))).collect();
        behind.sort_by_key(|c| g.order[*c]);
        let head = (0..g.nodes.len()).any(|p| g.order[p] != usize::MAX && g.order[p] >= g.order[n] && g.next[p].contains(&n));
        let v = self.with(r, n, &behind);
        if head {
            vec![Node::Loop(label(r, n, &self.graphs[&r]), v)]
        } else {
            v
        }
    }
    /// The code of a node, with those behind it that several ways lead to.
    fn with(&mut self, r: usize, n: usize, behind: &[usize]) -> Vec<Node> {
        let Some((last, rest)) = behind.split_last() else { return self.code(r, n) };
        let inner = self.with(r, n, rest);
        let mut v = vec![Node::Block(label(r, *last, &self.graphs[&r]), inner)];
        v.extend(self.tree(r, *last));
        v
    }

    /// A jump from a node to a block.
    fn jump(&mut self, r: usize, n: usize, b: usize) -> Vec<Node> {
        let Some(k) = self.node_of(r, b) else { return self.leave(r, b) };
        let g = &self.graphs[&r];
        let to = g.nodes.iter().position(|x| *x == k).unwrap();
        // A block that only ends the method can stand here too.
        if let Kind::Block(b) = k {
            let x = &self.u.blocks[b];
            if x.stms.is_empty() && matches!(x.end, End::Ret(_)) && !matches!(g.nodes[n], Kind::Try(_)) {
                return self.end(r, to);
            }
        }
        if let Some((d, i)) = g.through.get(&(n, to)).copied() {
            let Kind::Door(x) = g.nodes[d] else { unreachable!() };
            let mut v = vec![Node::Go(DOOR + x, i)];
            v.extend(self.arrive(r, n, d));
            return v;
        }
        self.arrive(r, n, to)
    }
    fn arrive(&mut self, r: usize, n: usize, to: usize) -> Vec<Node> {
        let g = &self.graphs[&r];
        let l = label(r, to, g);
        if g.order[to] <= g.order[n] {
            return vec![Node::Next(l)];
        }
        if g.meets[to] || matches!(g.nodes[n], Kind::Try(t) if !self.finally(t)) {
            return vec![Node::Exit(l)];
        }
        self.tree(r, to)
    }
    /// A jump out of a region.
    fn leave(&mut self, r: usize, b: usize) -> Vec<Node> {
        let reg = &self.u.regions[r];
        let t = match reg.part {
            Part::Try(_) => r,
            // A handler belongs to the `try` that names it.
            _ => (0..self.u.regions.len()).find(|t| matches!(&self.u.regions[*t].part, Part::Try(v) if v.contains(&r))).expect("a region that is no handler"),
        };
        if t == r && self.finally(t) {
            return vec![Node::Go(t, b), Node::Exit(DOOR * 2 + t)];
        }
        let p = self.u.regions[t].parent;
        match self.node_of(p, b) {
            Some(_) => {
                let n = self.graphs[&p].nodes.iter().position(|x| *x == Kind::Try(t)).unwrap();
                self.jump(p, n, b)
            }
            None => self.leave(p, b),
        }
    }

    fn code(&mut self, r: usize, n: usize) -> Vec<Node> {
        match self.graphs[&r].nodes[n] {
            Kind::Block(b) => {
                let mut v: Vec<Node> = self.u.blocks[b].stms.iter().cloned().map(Node::Stm).collect();
                v.extend(self.end(r, n));
                v
            }
            Kind::Door(d) => {
                let to = self.graphs[&r].next[n].clone();
                let arms = to.into_iter().enumerate().map(|(i, t)| (i, self.arrive(r, n, t))).collect();
                vec![Node::Where(DOOR + d, arms)]
            }
            Kind::Try(t) => {
                let body = self.region(t);
                let handlers: Vec<usize> = self.handlers(t).to_vec();
                let hs: Vec<_> = handlers
                    .iter()
                    .map(|h| {
                        let when = match self.u.regions[*h].part {
                            Part::Filter(_, w) => self.region(w),
                            _ => vec![],
                        };
                        // The end of a `finally` or a `fault` can stand in front of other code, like a `throw` that several ways lead to. So it leaves a block around all of it.
                        let mut code = self.region(*h);
                        if matches!(self.u.regions[*h].part, Part::Finally | Part::Fault) {
                            code = vec![Node::Block(DONE + *h, code)];
                        }
                        (*h, when, code)
                    })
                    .collect();
                if !self.finally(t) {
                    return vec![Node::Try(t, body, hs)];
                }
                let ends = !ends_open(&hs[0].2);
                let mut v = vec![Node::Try(t, vec![Node::Block(DOOR * 2 + t, body)], hs)];
                if ends {
                    // A `finally` that throws: nothing goes on behind it.
                    return v;
                }
                let out = self.out[t].clone();
                let arms = out.iter().map(|b| (*b, self.jump(r, n, *b))).collect::<Vec<_>>();
                v.push(Node::Where(t, arms));
                v
            }
        }
    }
    fn end(&mut self, r: usize, n: usize) -> Vec<Node> {
        let Kind::Block(b) = self.graphs[&r].nodes[n] else { unreachable!() };
        match self.u.blocks[b].end.clone() {
            End::Goto(t) | End::Leave(t) => self.jump(r, n, t),
            End::If(c, x, y) if x == y => {
                let mut v = vec![Node::If(c, vec![], vec![])];
                v.extend(self.jump(r, n, x));
                v
            }
            End::If(c, x, y) => vec![Node::If(c, self.jump(r, n, x), self.jump(r, n, y))],
            End::Switch(c, v, d) => {
                let mut arms: BTreeMap<usize, Vec<usize>> = BTreeMap::new();
                for (i, t) in v.iter().enumerate() {
                    if *t != d {
                        arms.entry(*t).or_default().push(i);
                    }
                }
                let mut arms: Vec<(usize, Vec<usize>)> = arms.into_iter().collect();
                arms.sort_by_key(|a| a.1[0]);
                let l = arms.into_iter().map(|(t, i)| (i, self.jump(r, n, t))).collect();
                vec![Node::Switch(c, l, self.jump(r, n, d))]
            }
            End::Ret(v) => vec![Node::Ret(v)],
            End::Throw(o) => vec![Node::Throw(o)],
            End::Again => vec![Node::Again],
            End::Done => vec![Node::Exit(DONE + r)],
            End::Filtered(o) => vec![Node::Filtered(o)],
            End::Fail(s) => vec![Node::Fail(s)],
            End::None => panic!("{}: a block without an end", self.u.m),
        }
    }
}

/// Doors have numbers of their own behind those of the blocks.
fn label(_: usize, n: usize, g: &Graph) -> usize {
    match g.nodes[n] {
        Kind::Block(b) => b,
        Kind::Try(t) => DOOR * 3 + t,
        Kind::Door(d) => DOOR + d,
    }
}

impl Graph {
    /// Who dominates whom, and the order of the nodes.
    fn dominate(&mut self) {
        let n = self.nodes.len();
        let mut post = vec![];
        let mut seen = vec![false; n];
        let mut stack = vec![(self.entry, 0)];
        seen[self.entry] = true;
        while let Some((x, i)) = stack.pop() {
            if i < self.next[x].len() {
                stack.push((x, i + 1));
                let t = self.next[x][i];
                if !seen[t] {
                    seen[t] = true;
                    stack.push((t, 0));
                }
            } else {
                post.push(x);
            }
        }
        self.order = vec![usize::MAX; n];
        let all: Vec<usize> = post.into_iter().rev().collect();
        for (i, x) in all.iter().enumerate() {
            self.order[*x] = i;
        }
        let mut before: Vec<Vec<usize>> = vec![vec![]; n];
        for &x in &all {
            for &t in &self.next[x] {
                before[t].push(x);
            }
        }
        let mut dom = vec![usize::MAX; n];
        dom[self.entry] = self.entry;
        loop {
            let mut same = true;
            for &x in all.iter().skip(1) {
                let mut d = usize::MAX;
                for &p in &before[x] {
                    if dom[p] == usize::MAX {
                        continue;
                    }
                    if d == usize::MAX {
                        d = p;
                        continue;
                    }
                    let (mut a, mut b) = (p, d);
                    while a != b {
                        while self.order[a] > self.order[b] {
                            a = dom[a];
                        }
                        while self.order[b] > self.order[a] {
                            b = dom[b];
                        }
                    }
                    d = a;
                }
                if dom[x] != d {
                    dom[x] = d;
                    same = false;
                }
            }
            if same {
                break;
            }
        }
        self.below = vec![vec![]; n];
        self.meets = vec![false; n];
        for &x in all.iter().skip(1) {
            self.below[dom[x]].push(x);
            self.meets[x] = before[x].iter().filter(|p| self.order[**p] < self.order[x]).count() > 1;
        }
    }
}

/// The parts of a graph in which each node can reach each other one.
fn components(g: &Graph, set: &HashSet<usize>) -> Vec<Vec<usize>> {
    // Tarjan's algorithm, without recursion.
    let n = g.nodes.len();
    let (mut index, mut low, mut on) = (vec![usize::MAX; n], vec![0; n], vec![false; n]);
    let (mut stack, mut out, mut count) = (vec![], vec![], 0);
    let mut all: Vec<usize> = set.iter().copied().collect();
    all.sort();
    for s in all {
        if index[s] != usize::MAX {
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
            }
            let mut deeper = false;
            for k in i..g.next[x].len() {
                let t = g.next[x][k];
                if !set.contains(&t) {
                    continue;
                }
                if index[t] == usize::MAX {
                    work.push((x, k + 1));
                    work.push((t, 0));
                    deeper = true;
                    break;
                }
                if on[t] {
                    low[x] = low[x].min(index[t]);
                }
            }
            if deeper {
                continue;
            }
            if low[x] == index[x] {
                let mut c = vec![];
                loop {
                    let y = stack.pop().unwrap();
                    on[y] = false;
                    c.push(y);
                    if y == x {
                        break;
                    }
                }
                out.push(c);
            }
            if let Some((p, _)) = work.last() {
                low[*p] = low[*p].min(low[x]);
            }
        }
    }
    out
}

// ---------------------------------------------------------------- making it look like a program

/// Takes away jumps to where the code goes anyway, and blocks that nobody leaves.
fn finish(v: Vec<Node>) -> Vec<Node> {
    list(v, &HashSet::new())
}
fn list(v: Vec<Node>, after: &HashSet<usize>) -> Vec<Node> {
    let n = v.len();
    let mut out: Vec<Node> = vec![];
    for (i, x) in v.into_iter().enumerate() {
        let none = HashSet::new();
        let after = if i + 1 == n { after } else { &none };
        match x {
            Node::Exit(l) if after.contains(&l) => {}
            Node::If(c, a, b) => {
                let (a, b) = (list(a, after), list(b, after));
                out.push(Node::If(c, a, b));
            }
            Node::Switch(c, arms, d) => out.push(Node::Switch(c, arms.into_iter().map(|(k, v)| (k, list(v, after))).collect(), list(d, after))),
            Node::Where(x, arms) => {
                let mut arms: Vec<(usize, Vec<Node>)> = arms.into_iter().map(|(k, v)| (k, list(v, after))).collect();
                if arms.len() == 1 {
                    out.extend(arms.pop().unwrap().1);
                } else if !arms.is_empty() {
                    out.push(Node::Where(x, arms));
                }
            }
            Node::Block(l, b) => {
                let mut inner = after.clone();
                inner.insert(l);
                let b = list(b, &inner);
                if jumps(&b, l) { out.push(Node::Block(l, b)) } else { out.extend(b) }
            }
            Node::Loop(l, b) => {
                let b = list(b, after);
                out.push(Node::Loop(l, around(b, l)));
            }
            // What stands behind the `try` comes behind its code and its handlers alike.
            Node::Try(t, b, hs) => out.push(Node::Try(t, list(b, after), hs.into_iter().map(|(h, w, c)| (h, list(w, &none), list(c, after))).collect())),
            x => out.push(x),
        }
    }
    out
}
/// Whether something in the code leaves the block with that label.
pub fn jumps(v: &[Node], l: usize) -> bool {
    v.iter().any(|x| match x {
        Node::Exit(k) => *k == l,
        Node::If(_, a, b) => jumps(a, l) || jumps(b, l),
        Node::Switch(_, arms, d) => arms.iter().any(|a| jumps(&a.1, l)) || jumps(d, l),
        Node::Where(_, arms) => arms.iter().any(|a| jumps(&a.1, l)),
        Node::Loop(_, b) | Node::Block(_, b) | Node::Part(b) => jumps(b, l),
        Node::Try(_, b, hs) => jumps(b, l) || hs.iter().any(|h| jumps(&h.1, l) || jumps(&h.2, l)),
        _ => false,
    })
}
/// Whether code that is not finished yet can go on behind its end: there, the end of a loop's body leaves the loop.
fn ends_open(v: &[Node]) -> bool {
    match v.last() {
        Some(Node::If(_, a, b)) => ends_open(a) || ends_open(b),
        Some(Node::Switch(_, arms, d)) => arms.iter().any(|a| ends_open(&a.1)) || ends_open(d),
        Some(Node::Where(_, arms)) => arms.is_empty() || arms.iter().any(|a| ends_open(&a.1)),
        Some(Node::Block(l, b)) | Some(Node::Loop(l, b)) => ends_open(b) || jumps(b, *l),
        Some(Node::Try(_, b, hs)) => ends_open(b) || hs.iter().any(|h| ends_open(&h.2)),
        _ => falls(v),
    }
}
/// Whether the code can go on behind its end.
pub fn falls(v: &[Node]) -> bool {
    match v.last() {
        None => true,
        Some(Node::Exit(_) | Node::Next(_) | Node::Ret(_) | Node::Throw(_) | Node::Again | Node::Fail(_) | Node::Filtered(_)) => false,
        Some(Node::If(_, a, b)) => falls(a) || falls(b),
        Some(Node::Switch(_, arms, d)) => arms.iter().any(|a| falls(&a.1)) || falls(d),
        Some(Node::Where(_, arms)) => arms.iter().any(|a| falls(&a.1)),
        Some(Node::Block(l, b)) => falls(b) || jumps(b, *l),
        Some(Node::Part(b)) => falls(b),
        Some(Node::Loop(l, b)) => jumps(b, *l),
        Some(Node::Try(_, b, hs)) => falls(b) || hs.iter().any(|h| falls(&h.2)),
        Some(Node::Stm(_) | Node::Go(..)) => true,
    }
}
/// Whether the method can end in there.
pub fn returns(v: &[Node]) -> bool {
    v.iter().any(|n| match n {
        Node::Ret(_) => true,
        Node::If(_, a, b) => returns(a) || returns(b),
        Node::Switch(_, arms, d) => arms.iter().any(|a| returns(&a.1)) || returns(d),
        Node::Where(_, arms) => arms.iter().any(|a| returns(&a.1)),
        Node::Block(_, b) | Node::Loop(_, b) | Node::Part(b) => returns(b),
        Node::Try(_, b, hs) => returns(b) || hs.iter().any(|h| returns(&h.2)),
        _ => false,
    })
}
/// The body of a loop whose end leaves it, as one whose end begins the next round.
fn around(mut b: Vec<Node>, l: usize) -> Vec<Node> {
    if let Some(Node::If(..)) = b.last() {
        let Some(Node::If(c, x, y)) = b.pop() else { unreachable!() };
        let (nx, ny) = (again(&x, l), again(&y, l));
        if nx && !ny {
            let mut y = y;
            if falls(&y) {
                y.push(Node::Exit(l));
            }
            b.push(Node::If(c, vec![], y));
            b.extend(strip(x, l));
        } else if ny && !nx {
            let mut x = x;
            if falls(&x) {
                x.push(Node::Exit(l));
            }
            b.push(Node::If(c, x, vec![]));
            b.extend(strip(y, l));
        } else {
            b.push(Node::If(c, x, y));
            if falls(&b) {
                b.push(Node::Exit(l));
            }
            return strip(b, l);
        }
        return b;
    }
    if falls(&b) {
        b.push(Node::Exit(l));
    }
    strip(b, l)
}
/// Whether every way through the code ends in the next round.
fn again(v: &[Node], l: usize) -> bool {
    match v.last() {
        Some(Node::Next(k)) => *k == l,
        Some(Node::If(_, a, b)) => again(a, l) && again(b, l),
        _ => false,
    }
}
/// Without jumps to the next round where the end of the loop comes anyway.
fn strip(mut v: Vec<Node>, l: usize) -> Vec<Node> {
    match v.pop() {
        Some(Node::Next(k)) if k == l => {}
        Some(Node::If(c, a, b)) => v.push(Node::If(c, strip(a, l), strip(b, l))),
        Some(x) => v.push(x),
        None => {}
    }
    v
}
