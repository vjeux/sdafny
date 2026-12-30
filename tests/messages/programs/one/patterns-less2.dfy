datatype D<T> = A | B(T, int) | C(d: D<T>)
method M(d: D<int>, t: (int, bool)) { var B(x, y) := d;
  var (p, q, r) := t;
  match d { case B(true, _) => case B(x: bool, y) => case C(B(_, 'c')) => case A(1) => case B => } match t { case (true, 1) => case (_, _, _) => } match 1 { case "a" => case 'a' => case 1.0 => } match "a" { case 1 => case "a" => } match d { case C(C(C(B(z, true)))) => case _ => } }
