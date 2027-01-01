wide.dfy(3,46): Error: a postcondition could not be proved on this return path
  |
3 |   lemma L0(x: int) ensures x * 0 == x * 0 + 1 { }
  |                                               ^

wide.dfy(3,33): Related location: this is the postcondition that could not be proved
  |
3 |   lemma L0(x: int) ensures x * 0 == x * 0 + 1 { }
  |                                  ^^


Dafny program verifier finished with 0 assertions verified, 1 error
