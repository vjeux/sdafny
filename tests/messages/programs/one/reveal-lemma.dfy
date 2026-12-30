class C { opaque const l := 1 opaque function F(): int { 1 } static opaque const m := 1 opaque const n: int }
method M(c: C) { c.reveal_l(); c.reveal_n(); C.reveal_m(); C.reveal_l(); reveal c.n; }
