include "f0.dfy"
module P1 { import P0 function F(x: int): int { x + 1 } lemma L(x: int) ensures F(x) == x + 1 { } lemma W(x: int) ensures F(x) == x { } }
