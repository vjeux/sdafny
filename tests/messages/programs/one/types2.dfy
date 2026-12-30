newtype N = int
newtype N3 = x: bool | x
newtype N5 = x: seq<int> | |x| > 0
newtype N6 = x: real | x > 0.0 witness 1
newtype N7 = x: N | x > 0 witness 'c'
newtype N8 = map<int, int>
method M(n: N, i: int, k: N5) { var x: int := n; var y: N := i; var z := n + i; var w := n == i; var v: N := 1.5; var u := n as int + i; var t := k + [1]; var s := k[0]; var r := |k|; var q: N5 := []; var p := n as real; var o := n / 2; }
