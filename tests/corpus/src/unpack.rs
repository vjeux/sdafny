//! Reads .zip, .tar and .gz: enough of them for the archives that sources.tsv names.

/// The bytes behind a deflate stream (RFC 1951).
pub fn inflate(d: &[u8]) -> Result<Vec<u8>, String> {
    struct Bits<'a> {
        d: &'a [u8],
        at: usize,
        have: u32,
        n: u32,
    }
    impl Bits<'_> {
        fn take(&mut self, k: u32) -> Result<u32, String> {
            while self.n < k {
                let b = *self.d.get(self.at).ok_or("the archive ends too early")?;
                self.at += 1;
                self.have |= (b as u32) << self.n;
                self.n += 8;
            }
            let v = self.have & ((1u32 << k) - 1);
            self.have >>= k;
            self.n -= k;
            Ok(v)
        }
    }
    struct Codes {
        count: [u16; 16],
        symbol: Vec<u16>,
    }
    fn codes(len: &[u8]) -> Codes {
        let mut count = [0u16; 16];
        for l in len {
            count[*l as usize] += 1;
        }
        count[0] = 0;
        let mut at = [0u16; 17];
        for i in 1..16 {
            at[i + 1] = at[i] + count[i];
        }
        let mut symbol = vec![0u16; at[16] as usize];
        for (s, l) in len.iter().enumerate() {
            if *l > 0 {
                symbol[at[*l as usize] as usize] = s as u16;
                at[*l as usize] += 1;
            }
        }
        Codes { count, symbol }
    }
    fn next(b: &mut Bits, c: &Codes) -> Result<usize, String> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for l in 1..16 {
            code |= b.take(1)? as i32;
            let n = c.count[l] as i32;
            if code - n < first {
                return Ok(c.symbol[(index + code - first) as usize] as usize);
            }
            index += n;
            first = (first + n) << 1;
            code <<= 1;
        }
        Err("a code that is not in the table".into())
    }
    const LEN: [(usize, u32); 29] = [(3, 0), (4, 0), (5, 0), (6, 0), (7, 0), (8, 0), (9, 0), (10, 0), (11, 1), (13, 1), (15, 1), (17, 1), (19, 2), (23, 2), (27, 2), (31, 2), (35, 3), (43, 3), (51, 3), (59, 3), (67, 4), (83, 4), (99, 4), (115, 4), (131, 5), (163, 5), (195, 5), (227, 5), (258, 0)];
    let mut b = Bits { d, at: 0, have: 0, n: 0 };
    let mut out: Vec<u8> = vec![];
    loop {
        let last = b.take(1)?;
        let (lit, dist) = match b.take(2)? {
            0 => {
                b.have = 0;
                b.n = 0;
                let n = *d.get(b.at).ok_or("too short")? as usize | (*d.get(b.at + 1).ok_or("too short")? as usize) << 8;
                out.extend_from_slice(d.get(b.at + 4..b.at + 4 + n).ok_or("too short")?);
                b.at += 4 + n;
                if last == 1 {
                    return Ok(out);
                }
                continue;
            }
            1 => {
                let mut l = [8u8; 288];
                l[144..256].fill(9);
                l[256..280].fill(7);
                (codes(&l), codes(&[5; 30]))
            }
            2 => {
                let (nl, nd, nc) = (b.take(5)? as usize + 257, b.take(5)? as usize + 1, b.take(4)? as usize + 4);
                let mut l = [0u8; 19];
                for i in [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15].iter().take(nc) {
                    l[*i] = b.take(3)? as u8;
                }
                let c = codes(&l);
                let mut all: Vec<u8> = vec![];
                while all.len() < nl + nd {
                    match next(&mut b, &c)? {
                        16 => {
                            let p = *all.last().ok_or("nothing to repeat")?;
                            for _ in 0..3 + b.take(2)? {
                                all.push(p);
                            }
                        }
                        17 => all.resize(all.len() + 3 + b.take(3)? as usize, 0),
                        18 => all.resize(all.len() + 11 + b.take(7)? as usize, 0),
                        s => all.push(s as u8),
                    }
                }
                (codes(&all[..nl]), codes(&all[nl..nl + nd]))
            }
            _ => return Err("a block of an unknown kind".into()),
        };
        loop {
            match next(&mut b, &lit)? {
                s @ 0..=255 => out.push(s as u8),
                256 => break,
                s => {
                    let (base, extra) = *LEN.get(s - 257).ok_or("a length that is not in the table")?;
                    let n = base + b.take(extra)? as usize;
                    let s = next(&mut b, &dist)?;
                    let extra = if s < 4 { 0 } else { s as u32 / 2 - 1 };
                    let far = if s < 4 { s + 1 } else { ((2 + (s & 1)) << extra) + 1 } + b.take(extra)? as usize;
                    if far > out.len() {
                        return Err("a distance beyond the beginning".into());
                    }
                    for _ in 0..n {
                        out.push(out[out.len() - far]);
                    }
                }
            }
        }
        if last == 1 {
            return Ok(out);
        }
    }
}

pub fn gunzip(d: &[u8]) -> Result<Vec<u8>, String> {
    if d.len() < 18 || d[0] != 0x1f || d[1] != 0x8b {
        return Err("not a .gz file".into());
    }
    let mut at = 10;
    if d[3] & 4 != 0 {
        at += 2 + d[at] as usize + ((d[at + 1] as usize) << 8);
    }
    for bit in [8, 16] {
        if d[3] & bit != 0 {
            at += d[at..].iter().position(|c| *c == 0).ok_or("too short")? + 1;
        }
    }
    if d[3] & 2 != 0 {
        at += 2;
    }
    inflate(&d[at..])
}

type Files = Vec<(String, Vec<u8>)>;

pub fn untar(d: &[u8]) -> Files {
    let text = |b: &[u8]| String::from_utf8_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())]).into_owned();
    let (mut at, mut long, mut out) = (0, None, vec![]);
    while at + 512 <= d.len() && d[at] != 0 {
        let h = &d[at..at + 512];
        let size = usize::from_str_radix(text(&h[124..136]).trim(), 8).unwrap_or(0);
        let body = &d[(at + 512).min(d.len())..(at + 512 + size).min(d.len())];
        match h[156] {
            b'L' => long = Some(text(body)),
            b'x' => {
                // lines "LENGTH path=NAME"
                let mut rest = body;
                while let Some(sp) = rest.iter().position(|c| *c == b' ') {
                    let n: usize = String::from_utf8_lossy(&rest[..sp]).parse().unwrap_or(0);
                    if n <= sp || n > rest.len() {
                        break;
                    }
                    if let Some(p) = rest[sp + 1..n].strip_prefix(b"path=") {
                        long = Some(String::from_utf8_lossy(p).trim_end_matches('\n').to_string());
                    }
                    rest = &rest[n..];
                }
            }
            b'0' | 0 => {
                let pre = if &h[257..262] == b"ustar" && h[263] == b'0' { text(&h[345..500]) } else { String::new() };
                let name = long.take().unwrap_or_else(|| if pre.is_empty() { text(&h[..100]) } else { format!("{pre}/{}", text(&h[..100])) });
                out.push((name, body.to_vec()));
            }
            b'g' => {}
            _ => long = None,
        }
        at += 512 + size.div_ceil(512) * 512;
    }
    out
}

pub fn unzip(d: &[u8]) -> Result<Files, String> {
    let u2 = |i: usize| -> Result<usize, String> { Ok(*d.get(i).ok_or("too short")? as usize | (*d.get(i + 1).ok_or("too short")? as usize) << 8) };
    let u4 = |i: usize| -> Result<usize, String> { Ok(u2(i)? | u2(i + 2)? << 16) };
    let end = (0..d.len().saturating_sub(21)).rev().find(|i| d[*i..].starts_with(b"PK\x05\x06")).ok_or("not a .zip file")?;
    let (n, mut at) = (u2(end + 10)?, u4(end + 16)?);
    let mut out = vec![];
    for _ in 0..n {
        if !d.get(at..).is_some_and(|x| x.starts_with(b"PK\x01\x02")) {
            return Err("the list of files is broken".into());
        }
        let (how, size, ln, lx, lc, place) = (u2(at + 10)?, u4(at + 20)?, u2(at + 28)?, u2(at + 30)?, u2(at + 32)?, u4(at + 42)?);
        let name = String::from_utf8_lossy(d.get(at + 46..at + 46 + ln).ok_or("too short")?).replace('\\', "/");
        at += 46 + ln + lx + lc;
        if name.ends_with('/') {
            continue;
        }
        let from = place + 30 + u2(place + 26)? + u2(place + 28)?;
        let body = d.get(from..from + size).ok_or("too short")?;
        match how {
            0 => out.push((name, body.to_vec())),
            8 => out.push((name, inflate(body)?)),
            _ => {}
        }
    }
    Ok(out)
}
