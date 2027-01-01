module P0 {  function F(x: int): int { x + 0 } lemma L(x: int) ensures F(x) == x + 0 { } lemma W(x: int) ensures F(x) == x { } }
