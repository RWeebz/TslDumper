"""Disassemble a class's virtual functions and report member-offset accesses.

Reuses sig_gen's driver probe. Given a vtable RVA, reads its function pointers,
disassembles each virtual, and reports every [reg+disp] memory operand whose
displacement looks like a class member field -- flagging float ops (movss,
mulss, comiss, ...) which is how a radius / duration / timer is read.

    python vfunc_scan.py --vtable 0x10A0D860 --entries 48
"""

from __future__ import annotations

import argparse
import importlib.util
import pathlib
import struct
import sys

PROBE_DIR = pathlib.Path(__file__).resolve().parent.parent.parent / "external"
sys.path.insert(0, str(PROBE_DIR))
spec = importlib.util.spec_from_file_location("probe", PROBE_DIR / "probe_requested_offsets.py")
probe_mod = importlib.util.module_from_spec(spec)
sys.modules["probe"] = probe_mod
spec.loader.exec_module(probe_mod)

from capstone import CS_ARCH_X86, CS_MODE_64, Cs, CS_OP_MEM  # noqa: E402

MODULE_BASE = None
DRIVER = None
SAFE_READ = 4096

FLOAT_MNEMS = {
    "movss", "movsd", "mulss", "mulsd", "addss", "addsd", "subss", "subsd",
    "divss", "divsd", "comiss", "comisd", "ucomiss", "ucomisd", "movups",
    "movaps", "sqrtss", "maxss", "minss", "cvtss2sd", "cvtsd2ss", "movlps",
    "movhps", "shufps", "insertps", "movd",
}
# Effect-actor-specific fields measured by the overlay probe (past AActor's
# ~0x430 layout). The low 0x28/0x38 are dropped: they collide with stack slots.
CANDIDATES = {0x240, 0x478, 0x488, 0x498, 0x4A8, 0x49C, 0x50C}


def safe_read(rva, size):
    out = bytearray()
    while len(out) < size:
        chunk = min(SAFE_READ, size - len(out))
        try:
            out.extend(DRIVER.read(MODULE_BASE + rva + len(out), chunk))
        except RuntimeError:
            out.extend(b"\x00" * chunk)
    return bytes(out)


def disasm_func(rva, max_bytes=0x1400):
    """Linear disassembly until a run of int3 padding or the byte budget."""
    code = safe_read(rva, max_bytes)
    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    cs.detail = True
    out = []
    for insn in cs.disasm(code, MODULE_BASE + rva):
        # Stop at int3 padding (function boundary) once we have some body.
        if insn.mnemonic == "int3" and len(out) > 4:
            break
        out.append(insn)
    return out


def scan_vfunc(index, func_rva, text_end):
    insns = disasm_func(func_rva)
    hits = []
    for insn in insns:
        for op in insn.operands:
            if op.type != CS_OP_MEM:
                continue
            disp = op.mem.disp
            if disp <= 0 or disp > 0x2000:
                continue
            # Exclude stack locals -- only object-pointer member reads matter.
            base = insn.reg_name(op.mem.base) if op.mem.base else ""
            if base in ("rsp", "rbp", ""):
                continue
            is_float = insn.mnemonic in FLOAT_MNEMS
            is_candidate = disp in CANDIDATES
            # Report candidate fields, or any float member read at >= 0x100.
            if is_candidate or (is_float and disp >= 0x100):
                hits.append((insn.address - MODULE_BASE, insn.mnemonic,
                             insn.op_str, disp, is_float, is_candidate))
    return insns, hits


def main():
    global MODULE_BASE, DRIVER
    ap = argparse.ArgumentParser()
    ap.add_argument("--vtable", required=True, help="vtable RVA (hex)")
    ap.add_argument("--entries", type=int, default=48)
    ap.add_argument("--process", default="TslGame.exe")
    args = ap.parse_args()

    p = probe_mod.OffsetProbe(args.process)
    MODULE_BASE = p.module_base
    DRIVER = p.driver
    text_end = 0x1000 + 0x0F798000

    vt_rva = int(args.vtable, 16)
    raw = safe_read(vt_rva, args.entries * 8)
    func_rvas = []
    for i in range(args.entries):
        fp = struct.unpack_from("<Q", raw, i * 8)[0]
        rva = fp - MODULE_BASE if fp > MODULE_BASE else 0
        func_rvas.append(rva if 0x1000 <= rva < text_end else 0)

    print(f"attached pid={DRIVER.pid} module=0x{MODULE_BASE:016X}")
    print(f"vtable rva=0x{vt_rva:X}, {args.entries} entries\n")

    # Skip duplicate stubs (same RVA repeated) -- disassemble each unique once.
    seen = {}
    for index, rva in enumerate(func_rvas):
        if rva == 0:
            continue
        if rva in seen:
            continue
        seen[rva] = index
        insns, hits = scan_vfunc(index, rva, text_end)
        cand = [h for h in hits if h[5]]
        floats = [h for h in hits if h[4]]
        if not cand and not floats:
            continue
        print(f"vfunc[{index}] rva=0x{rva:08X}  ({len(insns)} insns, "
              f"{len(cand)} candidate-field, {len(floats)} float-mem)")
        for site_rva, mnem, op_str, disp, is_float, is_cand in hits:
            tag = ""
            if is_cand:
                tag += " <CANDIDATE>"
            if is_float:
                tag += " <FLOAT>"
            print(f"    0x{site_rva:08X}  {mnem:10s} {op_str:40s} disp=0x{disp:X}{tag}")
        print()

    p.close()


if __name__ == "__main__":
    raise SystemExit(main())
