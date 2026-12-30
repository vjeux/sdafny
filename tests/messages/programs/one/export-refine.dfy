abstract module A { export provides T type T }
abstract module B refines A { module A { } export A ... }
