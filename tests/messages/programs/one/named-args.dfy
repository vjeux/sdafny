method M(a: int, b: int := 2, nameonly c: int := 3) { }
method N() { M(1, 2, 3); M(a := 1, 2, 3, 4); M(1, a := 2); M(1, 2, 3, 4, b := 1); M(b := 1); M(1, zz := 2); M(1, b := 2, b := 3); M(1, 2, c := 3, c := 4, 5, 6); }
