module I { type T }
module J { type T = int }
abstract module A { import M : I }
module B refines A { import M = J }
