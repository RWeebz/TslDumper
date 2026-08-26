"""Driver-only AOB signature generator for arbitrary TslGame offsets.

Reads code from the live process via the read-only driver protocol, scans
for instructions that use a given displacement, and generates globally
unique AOB signatures. No Cheat Engine or Ghidra required.

Usage:
    python sig_gen.py --displacement 0x3E0
    python sig_gen.py --displacement 0x3E0 --scan-size 32 --verify-full
    python sig_gen.py --rva 0xD50E2C0 --context 30
    python sig_gen.py --displacement 0x628 0x824 --vector-cluster

Arguments:
    --displacement HEX [HEX ...]  One or more displacements to find code sites for.
    --rva HEX                     Known RVA to generate a signature from directly.
    --scan-size MB                How many MB of .text to scan for displacement hits (default 16).
    --verify-full                 Verify uniqueness across the entire .text section (slow but definitive).
    --vector-cluster              Only report sites where all given displacements appear within 128 bytes.
    --context N                   Number of instructions to disassemble at each site (default 20).
    --sig-lengths N [N ...]       Signature lengths to try (default: 20 24 28 32 40 48).
    --process NAME                Process name (default: TslGame.exe).
    --output FILE                 Write results to a file as well as stdout.
"""

from __future__ import annotations

import argparse
import importlib.util
import pathlib
import struct
import sys
import time
from collections import Counter

PROBE_DIR = pathlib.Path(__file__).resolve().parent.parent.parent / "external"
sys.path.insert(0, str(PROBE_DIR))
spec = importlib.util.spec_from_file_location("probe", PROBE_DIR / "probe_requested_offsets.py")
probe_mod = importlib.util.module_from_spec(spec)
sys.modules["probe"] = probe_mod
spec.loader.exec_module(probe_mod)

from capstone import CS_ARCH_X86, CS_MODE_64, Cs

MODULE_BASE = None
DRIVER = None
SAFE_READ = 4096


def init(process_name):
    global MODULE_BASE, DRIVER
    p = probe_mod.OffsetProbe(process_name)
    MODULE_BASE = p.module_base
    DRIVER = p.driver
    return p


def safe_read(rva, size):
    result = bytearray()
    while len(result) < size:
        chunk = min(SAFE_READ, size - len(result))
        try:
            result.extend(DRIVER.read(MODULE_BASE + rva + len(result), chunk))
        except RuntimeError:
            result.extend(b'\x00' * chunk)
    return bytes(result)


def to_aob(data):
    return " ".join(f"{b:02X}" for b in data)


def get_text_section():
    headers = safe_read(0, 0x1000)
    pe_off = struct.unpack_from("<I", headers, 0x3C)[0]
    num_sections = struct.unpack_from("<H", headers, pe_off + 6)[0]
    opt_size = struct.unpack_from("<H", headers, pe_off + 20)[0]
    section_start = pe_off + 24 + opt_size
    for i in range(num_sections):
        off = section_start + i * 40
        name = headers[off:off + 8].split(b'\0')[0].decode()
        s_rva = struct.unpack_from("<I", headers, off + 12)[0]
        s_size = struct.unpack_from("<I", headers, off + 8)[0]
        if name == ".text":
            return s_rva, s_size
    raise RuntimeError("no .text section found")


def disasm_at(rva, count=20):
    code = safe_read(rva, count * 15)
    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    result = []
    for insn in cs.disasm(code, MODULE_BASE + rva):
        result.append(insn)
        if len(result) >= count:
            break
    return result


def gen_sig(rva, sig_len=32):
    code = safe_read(rva, sig_len)
    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    wildcard = set()
    for insn in cs.disasm(code, MODULE_BASE + rva):
        off = insn.address - MODULE_BASE - rva
        if off >= sig_len:
            break
        if "[rip" in insn.op_str:
            for i in range(insn.size - 4, insn.size):
                if off + i < sig_len:
                    wildcard.add(off + i)
        if insn.mnemonic == "call" and insn.size == 5:
            for i in range(1, 5):
                if off + i < sig_len:
                    wildcard.add(off + i)
        if insn.mnemonic.startswith("j") and insn.size == 6:
            for i in range(2, 6):
                if off + i < sig_len:
                    wildcard.add(off + i)
        if off + insn.size >= sig_len:
            break
    parts = []
    for i, b in enumerate(code):
        parts.append("??" if i in wildcard else f"{b:02X}")
    return " ".join(parts)


def scan_aob(aob_pattern, text_rva, text_size, window_rva=None,
             window_size=None, max_matches=10):
    parts = aob_pattern.split()
    pat_len = len(parts)
    pat_bytes = []
    mask = []
    for p in parts:
        if p == "??":
            pat_bytes.append(0)
            mask.append(False)
        else:
            pat_bytes.append(int(p, 16))
            mask.append(True)

    start = text_rva if window_rva is None else max(text_rva, window_rva)
    end = text_rva + text_size
    if window_size is not None:
        end = min(end, start + window_size)

    matches = []
    chunk = 0x10000
    overlap = pat_len - 1
    pos = 0
    total = end - start
    progress_interval = 0x1000000

    while pos < total:
        read_size = min(chunk, total - pos)
        if read_size < pat_len:
            break
        try:
            data = DRIVER.read(MODULE_BASE + start + pos, read_size)
        except RuntimeError:
            data = bytearray()
            for sub in range(0, read_size, SAFE_READ):
                sz = min(SAFE_READ, read_size - sub)
                try:
                    data.extend(DRIVER.read(MODULE_BASE + start + pos + sub, sz))
                except RuntimeError:
                    data.extend(b'\x00' * sz)
            data = bytes(data)

        for i in range(len(data) - pat_len + 1):
            ok = True
            for j in range(pat_len):
                if mask[j] and data[i + j] != pat_bytes[j]:
                    ok = False
                    break
            if ok:
                matches.append(start + pos + i)
                if len(matches) >= max_matches:
                    return matches

        pos += read_size - overlap

        if total > 0x2000000 and pos % progress_interval < chunk:
            pct = pos / total * 100
            print(f"    {pct:.0f}% scanned, {len(matches)} matches so far")

    return matches


def scan_displacement(target_disp, text_rva, text_size, scan_limit):
    disp_bytes = struct.pack("<i", target_disp)
    hits = []
    effective = min(text_size, scan_limit)
    chunk = 0x10000
    for pos in range(0, effective, chunk):
        read_size = min(chunk, effective - pos)
        try:
            data = DRIVER.read(MODULE_BASE + text_rva + pos, read_size)
        except RuntimeError:
            data = bytearray()
            for sub in range(0, read_size, SAFE_READ):
                sz = min(SAFE_READ, read_size - sub)
                try:
                    data.extend(DRIVER.read(MODULE_BASE + text_rva + pos + sub, sz))
                except RuntimeError:
                    data.extend(b'\x00' * sz)
            data = bytes(data)

        idx = 0
        while True:
            idx = data.find(disp_bytes, idx)
            if idx == -1:
                break
            hits.append(text_rva + pos + idx)
            idx += 1
    return hits


def classify_sites(hits, target_disp, text_rva):
    cs = Cs(CS_ARCH_X86, CS_MODE_64)
    disp_hex = f"0x{target_disp:x}"
    confirmed = []
    for hit_rva in hits:
        start = max(text_rva, hit_rva - 16)
        try:
            code = safe_read(start, 48)
        except Exception:
            continue
        for insn in cs.disasm(code, MODULE_BASE + start):
            irva = insn.address - MODULE_BASE
            if irva <= hit_rva < irva + insn.size:
                if disp_hex in insn.op_str.lower():
                    confirmed.append({
                        'rva': irva,
                        'size': insn.size,
                        'mnemonic': insn.mnemonic,
                        'op_str': insn.op_str,
                    })
                break
    return confirmed


def find_func_start(rva, text_rva):
    start = max(text_rva, rva - 0x400)
    code = safe_read(start, rva - start)
    for i in range(len(code) - 1, 0, -1):
        if code[i - 1] == 0xCC and code[i] != 0xCC:
            return start + i
    return rva


def find_vector_clusters(confirmed, displacements):
    if len(displacements) < 2:
        return confirmed
    extra = [d for d in displacements[1:]]
    clusters = []
    for site in confirmed:
        rva = site['rva']
        start = max(0, rva - 32)
        window = safe_read(start, 128)
        if all(struct.pack("<i", d) in window for d in extra):
            clusters.append(site)
    return clusters


def try_sig(rva, text_rva, text_size, sig_lengths, verify_full):
    window_size = 0x2000000 if not verify_full else text_size
    window_rva = None if verify_full else max(text_rva, rva - window_size // 2)
    for sig_len in sig_lengths:
        aob = gen_sig(rva, sig_len)
        matches = scan_aob(aob, text_rva, text_size,
                           window_rva=window_rva,
                           window_size=window_size)
        if len(matches) == 1:
            scope = "GLOBALLY" if verify_full else "in +/-16MB window"
            print(f"  UNIQUE {scope} at len={sig_len}")
            print(f"    AOB: {aob}")
            return aob, sig_len
        else:
            print(f"  len={sig_len}: {len(matches)} matches")
    return None, None


def run_displacement_mode(args, text_rva, text_size):
    displacements = [int(d, 16) if isinstance(d, str) else d for d in args.displacement]
    primary = displacements[0]
    scan_limit = args.scan_size * 1024 * 1024

    print(f"\nScanning first {args.scan_size}MB of .text for displacement "
          f"0x{primary:X}...")
    t0 = time.time()
    hits = scan_displacement(primary, text_rva, text_size, scan_limit)
    print(f"  raw hits: {len(hits)} ({time.time() - t0:.1f}s)")

    print(f"\nClassifying instruction sites...")
    confirmed = classify_sites(hits, primary, text_rva)
    print(f"  confirmed [reg+0x{primary:X}] sites: {len(confirmed)}")

    by_mnem = Counter(s['mnemonic'] for s in confirmed)
    print(f"\n  By mnemonic:")
    for mnem, n in by_mnem.most_common(10):
        print(f"    {mnem}: {n}")

    float_mnems = {'movss', 'movsd', 'movups', 'movaps', 'addss', 'subss',
                   'mulss', 'divss', 'comiss', 'ucomiss', 'shufps', 'addps',
                   'subps', 'mulps', 'movlps', 'movhps'}
    float_sites = [s for s in confirmed if s['mnemonic'] in float_mnems]
    print(f"\n  Float instruction sites: {len(float_sites)}")
    for s in float_sites[:10]:
        print(f"    0x{s['rva']:08X} {s['mnemonic']} {s['op_str']}")

    if args.vector_cluster and len(displacements) > 1:
        print(f"\n  Finding vector clusters "
              f"({'/'.join(f'0x{d:X}' for d in displacements)})...")
        targets = find_vector_clusters(confirmed, displacements)
        print(f"  vector clusters: {len(targets)}")
    elif len(displacements) > 1:
        targets = find_vector_clusters(confirmed, displacements)
        if targets:
            print(f"\n  Auto-detected {len(targets)} vector clusters")
        else:
            targets = float_sites if float_sites else confirmed
    else:
        targets = float_sites if float_sites else confirmed

    for c in targets[:8]:
        print(f"    0x{c['rva']:08X} {c['mnemonic']} {c['op_str']}")

    sig_results = []
    print(f"\n--- Generating signatures for {min(len(targets), 10)} sites ---")

    for site in targets[:10]:
        rva = site['rva']
        func_rva = find_func_start(rva, text_rva)
        print(f"\n  site 0x{rva:08X} ({site['mnemonic']} {site['op_str']}) "
              f"-> func ~0x{func_rva:X}")

        insns = disasm_at(func_rva, 4)
        for insn in insns[:3]:
            r = insn.address - MODULE_BASE
            raw = safe_read(r, insn.size)
            print(f"    {r:08X}  {to_aob(raw):<38s} {insn.mnemonic} {insn.op_str}")

        aob, sig_len = try_sig(func_rva, text_rva, text_size,
                                args.sig_lengths, args.verify_full)
        if aob:
            sig_results.append({
                'anchor': 'func_start',
                'func_rva': func_rva,
                'site_rva': rva,
                'aob': aob,
                'sig_len': sig_len,
                'disp_offset': rva - func_rva,
                'instruction': f"{site['mnemonic']} {site['op_str']}",
            })
            continue

        print(f"  trying direct anchor at instruction...")
        aob, sig_len = try_sig(rva, text_rva, text_size,
                                args.sig_lengths, args.verify_full)
        if aob:
            sig_results.append({
                'anchor': 'instruction',
                'func_rva': rva,
                'site_rva': rva,
                'aob': aob,
                'sig_len': sig_len,
                'disp_offset': 0,
                'instruction': f"{site['mnemonic']} {site['op_str']}",
            })

    return sig_results


def run_rva_mode(args, text_rva, text_size):
    rva = int(args.rva, 16)
    print(f"\nDisassembly at RVA 0x{rva:X}:")
    insns = disasm_at(rva, args.context)
    for insn in insns:
        r = insn.address - MODULE_BASE
        raw = safe_read(r, insn.size)
        print(f"  {r:08X}  {to_aob(raw):<46s}  {insn.mnemonic} {insn.op_str}")

    print(f"\nGenerating signature from RVA 0x{rva:X}:")
    aob, sig_len = try_sig(rva, text_rva, text_size,
                            args.sig_lengths, args.verify_full)
    if aob:
        return [{
            'anchor': 'direct',
            'func_rva': rva,
            'site_rva': rva,
            'aob': aob,
            'sig_len': sig_len,
            'disp_offset': 0,
            'instruction': 'user-specified RVA',
        }]
    return []


def main():
    parser = argparse.ArgumentParser(
        description="Driver-only AOB signature generator for TslGame offsets.",
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog="""Examples:
  python sig_gen.py --displacement 0x3E0
  python sig_gen.py --displacement 0x3E0 0x3E4 0x3E8 --vector-cluster
  python sig_gen.py --displacement 0x628 0x824 --vector-cluster --verify-full
  python sig_gen.py --rva 0xD50E2C0 --context 30
""")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--displacement", nargs="+",
                       help="Displacement(s) to search for (hex, e.g. 0x3E0)")
    group.add_argument("--rva",
                       help="Known RVA to generate a signature from directly (hex)")
    parser.add_argument("--scan-size", type=int, default=16,
                        help="MB of .text to scan for displacement hits (default 16)")
    parser.add_argument("--verify-full", action="store_true",
                        help="Verify uniqueness across the entire .text (slow)")
    parser.add_argument("--vector-cluster", action="store_true",
                        help="Only report sites where all displacements appear nearby")
    parser.add_argument("--context", type=int, default=20,
                        help="Instructions to disassemble at each site (default 20)")
    parser.add_argument("--sig-lengths", type=int, nargs="+",
                        default=[20, 24, 28, 32, 40, 48],
                        help="Signature lengths to try (default: 20 24 28 32 40 48)")
    parser.add_argument("--process", default="TslGame.exe",
                        help="Process name (default: TslGame.exe)")
    parser.add_argument("--output", help="Write results to file")
    args = parser.parse_args()

    probe = init(args.process)
    text_rva, text_size = get_text_section()
    print(f"attached pid={DRIVER.pid} module=0x{MODULE_BASE:016X} "
          f"build=0x{probe.timestamp:08X}/0x{probe.image_size:X}")
    print(f".text: RVA=0x{text_rva:X} size=0x{text_size:X} "
          f"({text_size // (1024 * 1024)}MB)")

    if args.displacement:
        sig_results = run_displacement_mode(args, text_rva, text_size)
    else:
        sig_results = run_rva_mode(args, text_rva, text_size)

    print(f"\n{'=' * 72}")
    print("RESULTS")
    print("=" * 72)

    if sig_results:
        for i, sr in enumerate(sig_results):
            print(f"\n  [{i}] anchor={sr['anchor']} "
                  f"func=0x{sr['func_rva']:08X} site=0x{sr['site_rva']:08X} "
                  f"len={sr['sig_len']}")
            print(f"      {sr['instruction']}")
            print(f"      AOB: {sr['aob']}")
            if sr['disp_offset']:
                print(f"      displacement at sig+0x{sr['disp_offset']:X}")
    else:
        print("\n  No unique signatures found.")

    if args.output and sig_results:
        with open(args.output, "w") as f:
            for sr in sig_results:
                f.write(f"# {sr['instruction']}\n")
                f.write(f"anchor={sr['anchor']} "
                        f"func=0x{sr['func_rva']:08X} "
                        f"site=0x{sr['site_rva']:08X}\n")
                f.write(f"AOB: {sr['aob']}\n\n")
        print(f"\n  Results written to {args.output}")

    probe.close()


if __name__ == "__main__":
    raise SystemExit(main())
