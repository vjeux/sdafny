method M() { yield; yield 1; }
iterator I(x: int) yields (y: int) { yield 1, 2; yield; return; return 1; x := 2; y := 3; ys := []; }
