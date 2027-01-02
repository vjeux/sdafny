// The code of a method, instruction by instruction, as the file has it.

using System;
using System.Collections.Generic;
using System.Linq;
using System.Reflection.Metadata;
using System.Reflection.Metadata.Ecma335;

sealed class Ins { public int At; public ILOpCode Op; public long N; public int Token; public int[] To; }
sealed class Handler { public ExceptionRegionKind Kind; public int Try, TryEnd, At, End, Filter; public Ty Type; }

sealed class Body {
  public readonly List<Ins> Code = new();
  public readonly Ty[] Locals;
  public readonly List<Handler> Handlers = new();
  public readonly int Size;

  public Body(MDef m) {
    var b = m.Mod.Pe.GetMethodBody(m.Rva);
    Locals = b.LocalSignature.IsNil ? new Ty[0] : m.Mod.Md.GetStandaloneSignature(b.LocalSignature).DecodeLocalSignature(m.Mod.Provider, null).ToArray();
    foreach (var r in b.ExceptionRegions)
      Handlers.Add(new Handler { Kind = r.Kind, Try = r.TryOffset, TryEnd = r.TryOffset + r.TryLength, At = r.HandlerOffset, End = r.HandlerOffset + r.HandlerLength, Filter = r.Kind == ExceptionRegionKind.Filter ? r.FilterOffset : -1, Type = r.Kind == ExceptionRegionKind.Catch ? m.Mod.Type(r.CatchType) : null });
    var c = b.GetILReader();
    Size = c.Length;
    while (c.RemainingBytes > 0) {
      var i = new Ins { At = c.Offset };
      int op = c.ReadByte();
      if (op == 0xfe) op = 0xfe00 | c.ReadByte();
      i.Op = (ILOpCode)op;
      switch (i.Op) {
        case ILOpCode.Ldarg_s: case ILOpCode.Ldarga_s: case ILOpCode.Starg_s: case ILOpCode.Ldloc_s: case ILOpCode.Ldloca_s: case ILOpCode.Stloc_s: case ILOpCode.Unaligned: case (ILOpCode)0xfe19: i.N = c.ReadByte(); break;
        case ILOpCode.Ldarg: case ILOpCode.Ldarga: case ILOpCode.Starg: case ILOpCode.Ldloc: case ILOpCode.Ldloca: case ILOpCode.Stloc: i.N = c.ReadUInt16(); break;
        case ILOpCode.Ldc_i4_s: i.N = c.ReadSByte(); break;
        case ILOpCode.Ldc_i4: i.N = c.ReadInt32(); break;
        case ILOpCode.Ldc_i8: i.N = c.ReadInt64(); break;
        case ILOpCode.Ldc_r4: i.N = BitConverter.SingleToUInt32Bits(c.ReadSingle()); break;
        case ILOpCode.Ldc_r8: i.N = BitConverter.DoubleToInt64Bits(c.ReadDouble()); break;
        case ILOpCode.Switch: { int n = c.ReadInt32(); var v = new int[n]; for (int k = 0; k < n; k++) v[k] = c.ReadInt32(); i.To = v.Select(x => x + c.Offset).ToArray(); break; }
        case >= ILOpCode.Br_s and <= ILOpCode.Blt_un_s: case ILOpCode.Leave_s: { int d = c.ReadSByte(); i.To = new[] { c.Offset + d }; break; }
        case >= ILOpCode.Br and <= ILOpCode.Blt_un: case ILOpCode.Leave: { int d = c.ReadInt32(); i.To = new[] { c.Offset + d }; break; }
        case ILOpCode.Jmp: case ILOpCode.Call: case ILOpCode.Calli: case ILOpCode.Callvirt: case ILOpCode.Cpobj: case ILOpCode.Ldobj: case ILOpCode.Ldstr: case ILOpCode.Newobj: case ILOpCode.Castclass: case ILOpCode.Isinst: case ILOpCode.Unbox:
        case ILOpCode.Ldfld: case ILOpCode.Ldflda: case ILOpCode.Stfld: case ILOpCode.Ldsfld: case ILOpCode.Ldsflda: case ILOpCode.Stsfld: case ILOpCode.Stobj: case ILOpCode.Box: case ILOpCode.Newarr: case ILOpCode.Ldelema: case ILOpCode.Ldelem: case ILOpCode.Stelem:
        case ILOpCode.Unbox_any: case ILOpCode.Refanyval: case ILOpCode.Mkrefany: case ILOpCode.Ldtoken: case ILOpCode.Ldftn: case ILOpCode.Ldvirtftn: case ILOpCode.Initobj: case ILOpCode.Constrained: case ILOpCode.Sizeof:
          i.Token = c.ReadInt32(); break;
        default: if (!Enum.IsDefined(i.Op)) throw new Exception($"{m.Id}: no instruction {op:x}"); break;
      }
      Code.Add(i);
    }
  }
}
