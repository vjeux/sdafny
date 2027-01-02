module Z {
  import opened Std.Wrappers
  import Std.Strings
  method Main() { var o: Option<int> := Some(3); print o.value, " ", Strings.OfInt(42), "\n"; }
}
