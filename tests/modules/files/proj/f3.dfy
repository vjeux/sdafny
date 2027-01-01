include "f2.dfy"
module P3 { import P2 function F(x: int): int { x + 3 } lemma L(x: int) ensures F(x) == x + 3 { } lemma W(x: int) ensures F(x) == x { } }
