exports.dfy(10,46): Error: a postcondition could not be proved on this return path
   |
10 |   lemma W(x: int) ensures A.G(x) == 2 * x + 2 { }
   |                                               ^

exports.dfy(10,33): Related location: this is the postcondition that could not be proved
   |
10 |   lemma W(x: int) ensures A.G(x) == 2 * x + 2 { }
   |                                  ^^

exports.dfy(15,110): Error: a postcondition could not be proved on this return path
   |
15 | abstract module E { predicate P(x: int) { x == x } lemma Q(x: int) ensures P(x) lemma R(x: int) ensures !P(x) { } }
   |                                                                                                               ^

exports.dfy(15,104): Related location: this is the postcondition that could not be proved
   |
15 | abstract module E { predicate P(x: int) { x == x } lemma Q(x: int) ensures P(x) lemma R(x: int) ensures !P(x) { } }
   |                                                                                                         ^


Dafny program verifier finished with 4 verified, 2 errors
