class C { var f: int constructor () { f := *; } }
method M(c: C) modifies c {
  var x: int := *;
  x := *;
  x :| x > 3;
  if * { }
  if { case true => case true => }
  if y :| y > 3 { }
  while * { }
  while { case x > 3 => x := x - 1; }
  modify c;
}
iterator I() yields (x: int) { }
