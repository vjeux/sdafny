function F(): int { 1 } by method { ghost var {:assumption} b: bool; return 1; }
const c := (calc { 1; { ghost var {:assumption} b: bool; } 1; } 1)
