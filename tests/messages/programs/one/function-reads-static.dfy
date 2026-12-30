module A { class C { var x: int function F(): int function G(): (r: int) static function H(): int } }
module B refines A { class C ... { function F(): int reads this function G(): (s: int) function H(): int } }
