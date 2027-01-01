module A { opaque function H(x: int): int { x * x } predicate P(x: int) { H(x) >= 0 }
  lemma L(x: int) ensures P(x) { reveal H(); } lemma {:isolate_assertions} I(x: int) { assert x == x; assert x + 1 > x; assert x > 3; assert x > 4; } }
module B { import opened A lemma K(x: int) { hide *; assert x + 0 == x; assert P(x) by { reveal P; L(x); } } lemma Z(x: int) { hide P; assert P(x); } }
module C { import opened A import opened B lemma K2(x: int) { hide *; K(x); assert P(x); } }
