module A { export reveals f function f(): int { 1 } }
module B refines A { export A ... provides f }
