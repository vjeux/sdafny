class C { opaque function F(): int { 1 } function G(): int { 1 } opaque function H(): int method M() { } const k := 1 }
method M(c: C) { c.reveal_F(); c.reveal_G(); c.reveal_H(); c.reveal_M(); c.reveal_k(); c.reveal_zz(); C.reveal_G(); reveal_M(); reveal_zz(); }
type T
method O(t: T) { t.reveal_zz(); T.reveal_zz(); }
