maps.dfy(8,24): Warning: Could not find a trigger for this quantifier. Without a trigger, the quantifier may cause brittle verification. To silence this warning, add an explicit trigger using the {:trigger} attribute. For more information, see the section on quantifier instantiation rules in the reference manual.
  |
8 |   method M() { var m := map a: int | 0 <= a < 3 :: a + 7 := a; assert m[8] == 1; }
  |                         ^^^


Dafny program verifier finished with 2 assertions verified, 0 errors
Compilation failed because warnings were found and --allow-warnings is false
