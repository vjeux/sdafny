maps.dfy(8,24): Warning: Could not find a trigger for this quantifier. Without a trigger, the quantifier may cause brittle verification. To silence this warning, add an explicit trigger using the {:trigger} attribute. For more information, see the section on quantifier instantiation rules in the reference manual.
  |
8 |   method M() { var m := map a: int | 0 <= a < 3 :: a + 7 := a; assert m[8] == 1; }
  |                         ^^^

maps.dfy(8,63): Error: assertion might not hold
  |
8 |   method M() { var m := map a: int | 0 <= a < 3 :: a + 7 := a; assert m[8] == 1; }
  |                                                                ^^^^^^

maps.dfy(8,71): Error: element might not be in domain
  |
8 |   method M() { var m := map a: int | 0 <= a < 3 :: a + 7 := a; assert m[8] == 1; }
  |                                                                        ^

maps.dfy(15,50): Error: a postcondition could not be proved on this return path
   |
15 |   lemma Wrong(s: set<int>) ensures 7 in A.Keys(s) { }
   |                                                   ^

maps.dfy(15,37): Related location: this is the postcondition that could not be proved
   |
15 |   lemma Wrong(s: set<int>) ensures 7 in A.Keys(s) { }
   |                                      ^^


Dafny program verifier finished with 10 verified, 3 errors
