module A {
  export reveals F provides G, L
  export Body reveals F, G provides L
  function F(x: int): int { x + 1 }
  function G(x: int): int { F(x) * 2 }
  lemma L(x: int) ensures G(x) > x || x < 0 { }
}
module B { import A
  lemma L(x: int) ensures A.F(x) == x + 1 { }
  lemma W(x: int) ensures A.G(x) == 2 * x + 2 { }
}
module C { import A`Body
  lemma L(x: int) ensures A.G(x) == 2 * x + 2 { }
}
abstract module E { predicate P(x: int) { x == x } lemma Q(x: int) ensures P(x) lemma R(x: int) ensures !P(x) { } }
module D refines E { lemma Q(x: int) ensures P(x) { } }
