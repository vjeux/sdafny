function F(): int { var {:assumption} b: bool := true; 1 }
lemma L() { var {:assumption} x := true; }
function G(): int { calc { 1; { var {:assumption} b: bool; } 1; } 1 }
method M() { var {:assumption} b: int; var {:assumption} c: bool; }
lemma L2() { assert true by { var {:assumption} b: bool; } }
