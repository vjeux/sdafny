module A { export M provides f function f(): int { 1 } }
module B refines A { module M { } }
