module A { export provides T export X reveals T extends Y export Z provides zz export X provides T type T = int }
import B
import C.D
import opened A = E
import A`Q
module F refines G { }
module H refines H { }
module I { import J } module J { import I }
module K.L { } module K { module L { } }
