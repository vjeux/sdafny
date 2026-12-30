module A { export X reveals f function f(): int { 1 } }
module B refines A { export X ... reveals f }
