class C { var f: int }
iterator I(c: C) yields (y: int)
  reads c`f
  modifies c`f
{ yield 1; }
