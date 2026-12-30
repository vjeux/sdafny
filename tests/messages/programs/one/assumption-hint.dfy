method M() { calc { 1; { ghost var {:assumption} b: bool; } 1; } assert true by { ghost var {:assumption} c: bool; } var f := (x: int) => (assert true by { ghost var {:assumption} c: bool; } 1); }
