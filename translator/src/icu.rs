//! ICU's order of texts as constants for `runtime/net/collate.blood`: from ICU's own data file for the root of all languages, and from its list of accents and of letters that consist of others.

use std::collections::BTreeMap;
use std::fmt::Write;
use std::path::Path;

fn u16s(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(2).map(|x| u16::from_le_bytes([x[0], x[1]]) as u32).collect()
}
fn u32s(b: &[u8]) -> Vec<u32> {
    b.chunks_exact(4).map(|x| u32::from_le_bytes([x[0], x[1], x[2], x[3]])).collect()
}

/// For each letter that is an accent or has some: the class of accents of its first part (from bit 8 on), and of its last.
fn accents(text: &str) -> BTreeMap<u32, u32> {
    let hex = |s: &str| u32::from_str_radix(s.trim(), 16).unwrap();
    let (mut class, mut parts): (BTreeMap<u32, u32>, BTreeMap<u32, Vec<u32>>) = (BTreeMap::new(), BTreeMap::new());
    for l in text.lines().map(|l| l.split('#').next().unwrap().trim()).filter(|l| !l.is_empty() && !l.starts_with('*')) {
        if let Some((who, c)) = l.split_once(':') {
            let (a, b) = who.split_once("..").unwrap_or((who, who));
            (hex(a)..=hex(b)).for_each(|x| {
                class.insert(x, c.trim().parse().unwrap());
            });
        } else {
            let (who, what) = l.split_once(['=', '>']).unwrap();
            parts.insert(hex(who), what.split_whitespace().map(hex).collect());
        }
    }
    let end = |c: u32, last: bool| {
        let mut c = c;
        while let Some(p) = parts.get(&c) {
            c = if last { *p.last().unwrap() } else { p[0] };
        }
        class.get(&c).copied().unwrap_or(0)
    };
    class.keys().chain(parts.keys()).map(|c| (*c, end(*c, false) << 8 | end(*c, true))).filter(|x| x.1 != 0).collect()
}

/// Accents that ICU 74 doesn't take for letters whose weights depend on what stands before them. Found by asking it about each one between U+0438 and U+0306, which go together across it. For those with a class of 230 or more, it makes no difference.
const LATE: [(usize, usize); 37] = [(0x7fd, 0x7fd), (0x899, 0x89b), (0x8cf, 0x8d3), (0xc3c, 0xc3c), (0xd3b, 0xd3c), (0xeba, 0xeba), (0x1715, 0x1715), (0x1abf, 0x1ac0), (0x1ac3, 0x1ac4), (0x1aca, 0x1aca), (0x1df7, 0x1dfa), (0xa82c, 0xa82c), (0x10efd, 0x10eff), (0x10f46, 0x10f47), (0x10f4b, 0x10f4b), (0x10f4d, 0x10f50), (0x10f83, 0x10f83), (0x10f85, 0x10f85), (0x11070, 0x11070), (0x1133b, 0x1133b), (0x11442, 0x11442), (0x11446, 0x11446), (0x11839, 0x1183a), (0x1193d, 0x1193e), (0x11943, 0x11943), (0x119e0, 0x119e0), (0x11a34, 0x11a34), (0x11a47, 0x11a47), (0x11a99, 0x11a99), (0x11c3f, 0x11c3f), (0x11d42, 0x11d42), (0x11d44, 0x11d45), (0x11d97, 0x11d97), (0x11f41, 0x11f42), (0x16ff0, 0x16ff1), (0x1e4ee, 0x1e4ee), (0x1e94a, 0x1e94a)];

/// The constants. `dir` is that of the runtime.
pub fn tables(dir: &Path, table: impl Fn(&str, &str, Vec<String>) -> String) -> String {
    let file = std::fs::read(dir.join("net/icu/ucadata-unihan.icu")).unwrap();
    assert_eq!(&file[12..16], b"UCol");
    let data = &file[u16::from_le_bytes([file[0], file[1]]) as usize..];
    // What is where in the file: see collationdatareader.h.
    let index = u32s(&data[..80]);
    let part = |i: usize| &data[index[i] as usize..index[i + 1] as usize];
    assert_eq!(index[1] & 0xffff, 0x2010, "other settings");
    let trie = part(7);
    let head = u16s(&trie[4..16]);
    let (n, k) = (head[1] as usize, head[2] as usize * 4);
    let ix = u16s(&trie[16..16 + 2 * n]);
    let values = u32s(&trie[16 + 2 * n..16 + 2 * n + 4 * k]);
    let accents = accents(&std::fs::read_to_string(dir.join("net/icu/nfc.txt")).unwrap());

    // Letters whose weights depend on what stands before them: those of the file, and all accents.
    let w = u16s(part(14));
    let (all, small, from) = if w[0] & 0x8000 != 0 { ((w[0] & 0x7fff) as usize, w[1] as usize, 2) } else { (w[0] as usize, w[0] as usize, 1) };
    let mut ends: Vec<u32> = w[from..from + small].to_vec();
    ends.extend(w[from + small..from + all].chunks(2).map(|x| x[0] << 16 | x[1]));
    if ends.len() % 2 == 1 {
        ends.push(0x110000);
    }
    let mut on = vec![false; 0x110000];
    ends.chunks(2).for_each(|x| on[x[0] as usize..x[1] as usize].fill(true));
    on[0xdc00..0xe000].fill(true);
    accents.iter().filter(|x| *x.1 > 0xff).for_each(|x| on[*x.0 as usize] = true);
    // ICU has that set ready in `collunsafe.h`, which was last made for Unicode 8. So it misses the accents that came later, and its answers depend on that.
    LATE.iter().for_each(|(a, b)| on[*a..=*b].fill(false));
    for lead in 0..0x400 {
        let c = 0x10000 + lead * 0x400;
        if on[c..c + 0x400].contains(&true) {
            on[0xd800 + lead] = true;
        }
    }
    let changes: Vec<u32> = (0..0x110000).filter(|c| on[*c] != (*c > 0 && on[*c - 1])).map(|c| c as u32).collect();
    // First halves of letters that can be accents.
    let mut leads = vec![0u32; 32];
    accents.iter().filter(|x| *x.0 > 0xffff && *x.1 > 0xff).for_each(|x| {
        let l = (*x.0 - 0x10000) >> 10;
        leads[l as usize / 32] |= 1 << (l % 32);
    });
    let mut ranges: Vec<u32> = vec![];
    for (c, v) in accents {
        match ranges.last_chunk_mut::<3>() {
            Some([_, to, x]) if *to + 1 == c && *x == v => *to = c,
            _ => ranges.extend([c, c, v]),
        }
    }

    let texts = |v: &[u32]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    let mut s = String::from("namespace sdafny\n\n// ICU's order of texts, from the files in `runtime/net/icu`: see `runtime/net/collate.blood`.\n\n");
    writeln!(s, "pub const UCA_HIGH_START: u32 = {}\npub const UCA_HIGH_VALUE: u32 = {}\npub const UCA_JAMO: u32 = {}\n", head[5] << 11, k - 4, index[4]).unwrap();
    s.push_str(&table("UCA_INDEX", "u16", texts(&ix)));
    s.push_str(&table("UCA_VALUES", "u32", texts(&values)));
    s.push_str(&table("UCA_CES", "u64", part(9).chunks_exact(8).map(|x| u64::from_le_bytes(x.try_into().unwrap()).to_string()).collect()));
    s.push_str(&table("UCA_CE32S", "u32", texts(&u32s(part(11)))));
    s.push_str(&table("UCA_CONTEXTS", "u16", texts(&u16s(part(13)))));
    s.push_str(&table("UCA_UNSAFE", "u32", texts(&changes)));
    s.push_str(&table("UCA_ACCENTS", "u32", texts(&ranges)));
    s.push_str(&table("UCA_LEADS", "u32", texts(&leads)));
    s
}
