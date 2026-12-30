module I { type T }
abstract module A { import X : I }
abstract module B refines A { export X ... }
