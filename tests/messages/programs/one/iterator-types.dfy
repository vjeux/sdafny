iterator I(x: int) yields (y: int) requires 1 ensures 2 yield requires 3 yield ensures 4 modifies 5 reads 6 decreases x { yield true; y := true; ys := 1; }
