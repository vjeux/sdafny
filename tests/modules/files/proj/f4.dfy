include "f3.dfy"
module P4 { import P3 function F(x: int): int { x + 4 } lemma L(x: int) ensures F(x) == x + 4 { } lemma W(x: int) ensures F(x) == x { } }
