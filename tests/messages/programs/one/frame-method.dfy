class C { var x: int method m() { } function f(): int { 1 } }
method M(c: C) modifies c`m { }
function F(c: C): int reads c`f { 1 }
function G(c: C): int reads c`zz { 1 }
