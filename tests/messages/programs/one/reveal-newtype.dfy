newtype N = x: int | true { opaque function F(): int { 1 } static opaque function G(): int { 1 } }
type T { opaque function F(): int { 1 } }
datatype D = D { opaque function F(): int { 1 } }
method M(n: N, t: T, d: D) { n.reveal_F(); t.reveal_F(); d.reveal_F(); N.reveal_G(); T.reveal_F(); }
