module UsesLib {
  import Lib
  method Main() { print Lib.Inc(Lib.X), "\n"; assert Lib.Inc(1) == 2; }
}
