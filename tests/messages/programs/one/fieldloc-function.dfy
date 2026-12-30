class C { function F(): int { 1 } const c := 1 }
method M(c: C) { assert c`F == c`F; }
