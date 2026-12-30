//! Dafny programs inside of pages: the N-th block of a page is `PAGE#N.dfy`.

/// - a page of a wiki: what stands between <syntaxhighlight lang="dafny"> and </syntaxhighlight>
/// - HTML: what stands between <pre...> and </pre>, without tags
/// - Markdown: what stands between a line ```dafny... and the next line ```
pub fn blocks(text: &str) -> Vec<String> {
    let text = text.replace("\r\n", "\n");
    let mut out = vec![];
    if text.contains("<syntaxhighlight") {
        for p in text.split("<syntaxhighlight").skip(1) {
            let Some((head, body)) = p.split_once('>') else { continue };
            if head.to_lowercase().contains("dafny") {
                let body = body.split("</syntaxhighlight>").next().unwrap();
                out.push(format!("{}\n", body.trim_matches('\n')));
            }
        }
    } else if text.trim_start().starts_with('<') && text.contains("<pre") {
        for p in text.split("<pre").skip(1) {
            let Some((_, body)) = p.split_once('>') else { continue };
            out.push(format!("{}\n", plain(body.split("</pre>").next().unwrap()).trim_matches('\n')));
        }
    } else {
        let mut open: Option<(usize, String)> = None;
        for l in text.lines() {
            let t = l.trim_start();
            let indent = l.len() - t.len();
            match &mut open {
                None => {
                    if t.to_lowercase().starts_with("```dafny") || t.to_lowercase().starts_with("~~~dafny") {
                        open = Some((indent, String::new()));
                    }
                }
                Some((n, b)) => {
                    if t.starts_with("```") || t.starts_with("~~~") {
                        out.push(open.take().unwrap().1);
                    } else {
                        let cut = l.char_indices().take_while(|(i, c)| *i < *n && *c == ' ').count();
                        b.push_str(&l[cut..]);
                        b.push('\n');
                    }
                }
            }
        }
    }
    out
}

fn plain(html: &str) -> String {
    let (mut out, mut tag) = (String::new(), false);
    for c in html.chars() {
        match c {
            '<' => tag = true,
            '>' if tag => tag = false,
            c if !tag => out.push(c),
            _ => {}
        }
    }
    let mut r = String::new();
    let mut rest = out.as_str();
    while let Some(p) = rest.find('&') {
        r.push_str(&rest[..p]);
        rest = &rest[p..];
        let known = rest.find(';').filter(|e| *e < 12).and_then(|e| {
            let c = match &rest[1..e] {
                "lt" => '<',
                "gt" => '>',
                "amp" => '&',
                "quot" => '"',
                "apos" => '\'',
                "nbsp" => ' ',
                n => char::from_u32(match n.strip_prefix('#')? {
                    h if h.starts_with(['x', 'X']) => u32::from_str_radix(&h[1..], 16).ok()?,
                    d => d.parse().ok()?,
                })?,
            };
            Some((c, e + 1))
        });
        let (c, n) = known.unwrap_or(('&', 1));
        r.push(c);
        rest = &rest[n..];
    }
    r + rest
}

/// The text behind `"FIELD":` in JSON.
pub fn field(json: &str, name: &str) -> Option<String> {
    let at = json.find(&format!("\"{name}\":"))? + name.len() + 3;
    let mut c = json[at..].trim_start().strip_prefix('"')?.chars();
    let mut out = String::new();
    loop {
        match c.next()? {
            '"' => return Some(out),
            '\\' => match c.next()? {
                'n' => out.push('\n'),
                't' => out.push('\t'),
                'r' => out.push('\r'),
                'b' => out.push('\u{8}'),
                'f' => out.push('\u{c}'),
                'u' => {
                    let mut four = || u32::from_str_radix(&(0..4).filter_map(|_| c.next()).collect::<String>(), 16).ok();
                    let mut v = four()?;
                    if (0xd800..0xdc00).contains(&v) {
                        c.next();
                        c.next();
                        let mut four = || u32::from_str_radix(&(0..4).filter_map(|_| c.next()).collect::<String>(), 16).ok();
                        v = 0x10000 + ((v - 0xd800) << 10) + four()?.checked_sub(0xdc00)?;
                    }
                    out.push(char::from_u32(v)?);
                }
                x => out.push(x),
            },
            x => out.push(x),
        }
    }
}
