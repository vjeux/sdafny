class C { var f: int }
iterator I(c: C, moveNext: int, MoveNext: int, x: int, xs: int, _new: int) yields (y: int, Valid: bool) yields (ys: seq<int>)
  reads c`f
  modifies c`f
{ yield 1, true; }
