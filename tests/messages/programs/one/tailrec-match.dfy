function {:tailrecursion} F(n: nat): nat { match n case 0 => 0 case 1 => F(0) * 2 case _ => match n { case 2 => F(1) case _ => F(n - 1) + 2 } }
