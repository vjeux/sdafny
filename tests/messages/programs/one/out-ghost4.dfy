method H() returns (ghost r: int) { r := 1; }
method M() { var x: int := 3; x := H(); }
