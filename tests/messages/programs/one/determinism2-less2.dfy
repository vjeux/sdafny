class C { var f: int constructor () { f := *;
  } }
method M(c: C) modifies c {
  while { case x > 3 => x := x - 1;
  }
}
