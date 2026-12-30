ghost method M(c: array<int>) modifies c { while true decreases * { } for i := 0 to * { } c[0] := 1; print 1; expect true; var d := new int[1]; return; }
method N(ghost g: int, c: array<int>) modifies c { if g == 1 { c[0] := 1; print 1; return; } while g > 0 modifies c { } while g > 0 decreases * { } for i := 0 to g { print i; } c[g] := 1; var x := g; x := g; assert true by { c[0] := 2; print 1; N(1, c); var z := new int[1]; } }
lemma L(c: array<int>) { c[0] := 1; print 1; N(1, c); var d := new int[2]; modify c; }
