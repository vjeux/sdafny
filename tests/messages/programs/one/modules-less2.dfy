module A { export provides T export X reveals T extends Y export Z provides zz export X provides T type T = int }
import B
import C.D
module F refines G { }
module H refines H { }
module I { import J } module J { import I }
