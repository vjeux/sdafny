hide.dfy(3,135): Error: assertion might not hold
  |
3 | module B { import opened A lemma K(x: int) { hide *; assert x + 0 == x; assert P(x) by { reveal P; L(x); } } lemma Z(x: int) { hide P; assert P(x); } }
  |                                                                                                                                        ^^^^^^


Dafny program verifier finished with 2 assertions verified, 1 error
