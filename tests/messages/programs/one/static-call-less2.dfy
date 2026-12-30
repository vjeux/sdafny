class C { function f(): int { 1 } method m() { } var x: int const c := 2 static function g(): int { f() } static method n() { m();
  } static function h(): int { this.f() + x + c } }
method M() { C.m();
  print C.g();
  }
