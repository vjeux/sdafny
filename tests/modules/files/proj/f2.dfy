include "f1.dfy"
module P2 { import P1 function F(x: int): int { x + 2 } lemma L(x: int) ensures F(x) == x + 2 { } lemma W(x: int) ensures F(x) == x { } }
