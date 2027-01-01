hide.dfy(2,120): Error: assertion might not hold
  |
2 |   lemma L(x: int) ensures P(x) { reveal H(); } lemma {:isolate_assertions} I(x: int) { assert x == x; assert x + 1 > x; assert x > 3; assert x > 4; } }
  |                                                                                                                         ^^^^^^

hide.dfy(2,134): Error: assertion might not hold
  |
2 |   lemma L(x: int) ensures P(x) { reveal H(); } lemma {:isolate_assertions} I(x: int) { assert x == x; assert x + 1 > x; assert x > 3; assert x > 4; } }
  |                                                                                                                                       ^^^^^^

hide.dfy(3,33): Info: hidden functions: A.H
  |
3 | module B { import opened A lemma K(x: int) { hide *; assert x + 0 == x; assert P(x) by { reveal P; L(x); } } lemma Z(x: int) { hide P; assert P(x); } }
  |                                  ^

hide.dfy(3,115): Info: hidden functions: A.P
  |
3 | module B { import opened A lemma K(x: int) { hide *; assert x + 0 == x; assert P(x) by { reveal P; L(x); } } lemma Z(x: int) { hide P; assert P(x); } }
  |                                                                                                                    ^

hide.dfy(3,135): Error: assertion might not hold
  |
3 | module B { import opened A lemma K(x: int) { hide *; assert x + 0 == x; assert P(x) by { reveal P; L(x); } } lemma Z(x: int) { hide P; assert P(x); } }
  |                                                                                                                                        ^^^^^^

hide.dfy(4,49): Info: hidden functions: A.P
  |
4 | module C { import opened A import opened B lemma K2(x: int) { hide *; K(x); assert P(x); } }
  |                                                  ^^

hide.dfy(4,76): Error: assertion might not hold
  |
4 | module C { import opened A import opened B lemma K2(x: int) { hide *; K(x); assert P(x); } }
  |                                                                             ^^^^^^


Dafny program verifier finished with 4 verified, 4 errors
