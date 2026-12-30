method M() { yield;
  }
iterator I(x: int) yields (y: int) { yield 1, 2;
  yield;
  y := 3;
  }
