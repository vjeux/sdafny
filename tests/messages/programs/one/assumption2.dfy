method M() { ghost var {:assumption} b: int; ghost var {:assumption} c: bool; var {:assumption} d: bool := true; }
lemma L() { var {:assumption} x := true; }
iterator I() { ghost var {:assumption} c: bool; }
lemma L2() { calc { 1; { var {:assumption} b: bool; } 1; } forall x: int { var {:assumption} b: bool; } }
function F(): int { assert true by { var {:assumption} b: bool; } 1 }
