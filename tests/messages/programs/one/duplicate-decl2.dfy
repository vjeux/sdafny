module N { export reveals f const f := 1 }
module M { import opened f = N  function f(): int { 1 } }
