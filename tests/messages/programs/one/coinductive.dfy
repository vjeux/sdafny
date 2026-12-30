codatatype S = N(h: int, t: S)
greatest predicate P(s: S) { s.h > 0 && !P(s.t) }
greatest predicate P2(s: S) { exists n: int :: P2(s) }
least predicate Q(s: S) { forall n: int :: Q(s) }
greatest lemma L(s: S) ensures P(s) { L(s.t); }
greatest lemma L2(s: S) ensures P(s) { L2#[_k](s.t); L2#[_k - 1](s.t); L2#[true](s); }
function F(s: S): bool { P#[1](s) && P#[true](s) && P#(s) }
function G(): S { N(1, G()) }
function H(s: S): int { H(s.t) }
least lemma K(n: nat) requires n > 0 ensures n > 0 { }
greatest predicate R[nat](s: S) { R(s.t) }
greatest lemma L3[ORDINAL](s: S) ensures R(s) { }
