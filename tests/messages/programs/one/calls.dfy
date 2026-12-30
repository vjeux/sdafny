function F(x: int, y: bool): int { 1 }
method M(f: int -> bool, g: (int, int) -> bool, h: () -> int) { var a := f(true); var b := g(1, true); var c: int := f(1); var d := F(true, 1); var e := h(1); var i: bool := F(1, true); var j := f(1.0); var k: string := h(); }
