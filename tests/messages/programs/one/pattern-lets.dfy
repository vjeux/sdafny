datatype D<T> = A | B(T, int) | C(d: D<T>)
method M(d: D<int>, t: (int, bool)) { var B(x, y) := d; }
method M1(d: D<int>, t: (int, bool)) { var (p, q, r) := t; }
method M2(d: D<int>, t: (int, bool)) { match d { case B(true, _) => case B(x: bool, y) => case C(B(_, 'c')) => } }
method M3(d: D<int>, t: (int, bool)) { match d { case A(1) => case B => case _ => } }
method M4(d: D<int>, t: (int, bool)) { match t { case (true, 1) => case (_, _, _) => } }
method M5(d: D<int>, t: (int, bool)) { match 1 { case "a" => case 'a' => case 1.0 => } match "a" { case 1 => case "a" => } }
method M6(d: D<int>, t: (int, bool)) { match d { case C(C(C(B(z, true)))) => case _ => } }
function F(d: D<int>): int { match d case A => 1 case B(x, y) => true case C(_) => 'c' }
