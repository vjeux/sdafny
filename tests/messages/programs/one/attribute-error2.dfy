method M(x: int) { assert {:error "a", 2} x == x; assert {:error} x < x + 1; assert {:error "a", "b", "c"} x < x + 2; }
