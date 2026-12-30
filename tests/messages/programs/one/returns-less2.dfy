method M() returns (x: int, y: bool) { return true, 1;
  }
method N() returns (x: int) { return 1, 2;
  }
method O() { return 1;
  }
method P() returns (x: int) { return M();
  }
method Q() returns (x: int, y: int) { return M();
  }
method R() { var a: bool, b: int := M();
  }
