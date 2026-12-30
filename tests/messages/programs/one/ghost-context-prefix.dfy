codatatype S = N(h: int, t: S)
method M(s: S, k: nat) { var a := s ==#[k] s; var b := s !=#[k] s; print a, b; if s ==#[k] s { print 1; } }
