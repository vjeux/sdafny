method Double(n: nat) returns (r: nat)
  ensures r == 2 * n
{ r := n + n + 1; }
method Main() {
  var x := Double(21);
  print x, "\n";
  assert x == 42;
  assert x == 43;
}
