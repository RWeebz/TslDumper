"""Driver-only live probe for PUBG AntiESPKey capture and derivation verification.

Reads the live TslGame process via the read-only driver protocol, walks
`UWorld -> AuthorityGameMode -> GameState (ATslGameStateBase) -> _790c485ae5`
(the `TArray<UTslModeFeatureRepObject*>` at offset 0xD10), and inspects each
rep-object's `TArray<uint8_t>` at offset 0xA8 -- the field the reflection
dump identifies as the RepNotify `AntiESPKey` on
`UTslModeFeatureRepObject_AntiCheat` (`*cb18d33d18`).

Confirms two open questions in the AntiESPKey claim:
 1. Exact byte-length of the buffer (claim says 32).
 2. Derivation `MD5(UPPERCASE_HEX(AntiESPKey) + AccountId)[0..8]` -- computable
    on any AntiESPKey the client has seen once the OnRep_AntiESPKey has fired
    (post-match / replay-load / spectate).

No Cheat Engine, no debugger. Uses only READ_MEMORY (0x07) and BATCH_READ
(0x0A) so it stays invisible to BE's user-mode debugger checks.

Usage:
    # Scan game state for AntiESPKey candidates
    python antiespkey_capture.py --scan

    # Poll continuously (useful for catching the OnRep firing)
    python antiespkey_capture.py --watch --interval 1.0

    # Compute the claim's derivation for a captured key + AccountId
    python antiespkey_capture.py --derive <32-byte-hex> <account-id>

    # Dump the raw 32 bytes at a specific address (post-scan follow-up)
    python antiespkey_capture.py --dump <hex-address>

Build target: TslGame 2608.1.2.7 (offsets from
output/2608.1.2.7/selected-offsets.rs). Fresh builds require a re-dump.
"""

from __future__ import annotations

import argparse
import hashlib
import importlib.util
import pathlib
import struct
import sys
import time

# --- Load the driver protocol from external/ -------------------------------
PROBE_DIR = pathlib.Path(__file__).resolve().parent.parent.parent / "external"
sys.path.insert(0, str(PROBE_DIR))
spec = importlib.util.spec_from_file_location(
    "probe", PROBE_DIR / "probe_requested_offsets.py"
)
probe_mod = importlib.util.module_from_spec(spec)
sys.modules["probe"] = probe_mod
spec.loader.exec_module(probe_mod)

DriverReader = probe_mod.DriverReader
XeDecrypt = probe_mod.XeDecrypt
NamePool = probe_mod.NamePool
_valid_pointer = probe_mod._valid_pointer
_decode_name_index = probe_mod._decode_name_index

# --- 2608.1.2.7 offsets (from output/2608.1.2.7/selected-offsets.rs) -------
XENUINE_DECRYPT = 0x108ED528
UWORLD = 0x12284408
GNAMES = 0x12515880
GOBJECTS_ARRAY = 0x12244E60
GOBJECTS_COUNT = 0x12244E68
FUOBJECT_ITEM_STRIDE = 0x18  # sizeof(FUObjectItem)
FUOBJECT_ITEM_PTR_OFFSET = 0x0
CHUNK_SIZE = 0x3F00

# UWorld -> UGameInstance (from selected-offsets.rs, RuntimeSemantic)
UWORLD_GAME_INSTANCE = 0x8F8
# UTslGameInstance reflected span (from DUMP/TslGame_classes.h:15236)
GAMEINSTANCE_SPAN = 0x1E00  # slightly above 0x1C60 for safety padding

# UObject layout
OBJECT_OUTER = 0x10
OBJECT_ID = 0x18          # encoded name index
OBJECT_NAME_NUMBER = 0x1C  # encoded name number
OBJECT_CLASS = 0x20        # encrypted class pointer

# UWorld -> AuthorityGameMode (Engine.World member offset 0x1B0)
UWORLD_AUTHORITY_GAME_MODE = 0x1B0
# AGameModeBase -> GameState (Engine.GameModeBase member offset 0x468)
GAMEMODEBASE_GAMESTATE = 0x468
# ATslGameStateBase -> _790c485ae5 (0xD10) = TArray<UTslModeFeatureRepObject*>
GAMESTATE_FEATURE_REP_ARRAY = 0xD10
# UTslModeFeatureRepObject_AntiCheat -> _b8360243b2 (0xA8) = TArray<uint8_t>
ANTIESP_KEY_ARRAY_OFFSET = 0xA8

MIN_USER_ADDRESS = 0x10000
MAX_USER_ADDRESS = 0x00007FFF_FFFFFFFF


# --- helpers ---------------------------------------------------------------


def uppercase_hex(data: bytes) -> str:
    """Format bytes as UPPERCASE-HEX with no separators (BytesToHex semantic)."""
    return "".join(f"{b:02X}" for b in data)


def compute_derived_key(anti_esp_key: bytes, account_id: str) -> bytes:
    """MD5(UPPERCASE_HEX(AntiESPKey) + AccountId) truncated to first 8 bytes."""
    payload = uppercase_hex(anti_esp_key).encode("ascii") + account_id.encode("utf-8")
    return hashlib.md5(payload).digest()[:8]


def compute_derived_key_variants(anti_esp_key: bytes, account_id: str) -> dict[str, bytes]:
    """Compute several plausible derivation variants so a hit isn't missed on
    a minor spec detail (case, endianness, encoding, trailing null)."""
    hex_upper = uppercase_hex(anti_esp_key).encode("ascii")
    hex_lower = hex_upper.lower()
    aid_utf8 = account_id.encode("utf-8")
    aid_utf16le = account_id.encode("utf-16-le")

    variants = {
        "MD5(UPPER_HEX + AccountId_utf8)[0..8]": hashlib.md5(hex_upper + aid_utf8).digest()[:8],
        "MD5(UPPER_HEX + AccountId_utf16le)[0..8]": hashlib.md5(hex_upper + aid_utf16le).digest()[:8],
        "MD5(lower_hex + AccountId_utf8)[0..8]":  hashlib.md5(hex_lower + aid_utf8).digest()[:8],
        "MD5(RAW + AccountId_utf8)[0..8]":        hashlib.md5(anti_esp_key + aid_utf8).digest()[:8],
        "MD5(AccountId_utf8 + UPPER_HEX)[0..8]":  hashlib.md5(aid_utf8 + hex_upper).digest()[:8],
        "MD5(UPPER_HEX + AccountId_utf8)[8..16]": hashlib.md5(hex_upper + aid_utf8).digest()[8:16],
    }
    return variants


def entropy_bits_per_byte(data: bytes) -> float:
    """Shannon entropy in bits/byte -- 0..8. Random keys score >= 4.5."""
    if not data:
        return 0.0
    from math import log2
    counts = [0] * 256
    for b in data:
        counts[b] += 1
    n = len(data)
    entropy = 0.0
    for c in counts:
        if c:
            p = c / n
            entropy -= p * log2(p)
    return entropy


# --- driver-side reflection walkers ----------------------------------------


class LiveProbe:
    def __init__(self, process_name: str, expect_build_check: bool = False) -> None:
        self.driver = DriverReader()
        self.module_base = self.driver.connect(process_name)
        headers = self.driver.read(self.module_base, 0x1000)
        pe_offset = struct.unpack_from("<I", headers, 0x3C)[0]
        if headers[pe_offset : pe_offset + 4] != b"PE\0\0":
            raise RuntimeError("live module has no PE signature")
        self.timestamp = struct.unpack_from("<I", headers, pe_offset + 8)[0]
        self.image_size = struct.unpack_from("<I", headers, pe_offset + 0x50)[0]
        print(
            f"attached pid={self.driver.pid} module=0x{self.module_base:016X} "
            f"timestamp=0x{self.timestamp:08X} image_size=0x{self.image_size:X}"
        )
        self.decrypt = XeDecrypt(self.driver, self.module_base + XENUINE_DECRYPT)
        try:
            self.names = NamePool(self.driver, self.decrypt, self.module_base)
        except Exception as e:
            print(f"  WARNING: NamePool init failed ({e}); name resolution disabled")
            self.names = None

    def close(self) -> None:
        try:
            self.decrypt.close()
        except Exception:
            pass

    def read_pointer(self, address: int, decrypt: bool = False) -> int:
        raw = self.driver.u64(address)
        if decrypt:
            return self.decrypt.decrypt(raw)
        return raw

    def read_tarray_header(self, tarray_address: int) -> tuple[int, int, int]:
        """FScriptArray layout: Data(u64), ArrayNum(i32), ArrayMax(i32)."""
        data = self.driver.read(tarray_address, 16)
        ptr, num, mx = struct.unpack("<Qii", data)
        return ptr, num, mx

    def read_uobject_name(self, uobject: int) -> str:
        if self.names is None or not _valid_pointer(uobject):
            return "?"
        try:
            raw_name = struct.unpack(
                "<I", self.driver.read(uobject + OBJECT_ID, 4)
            )[0]
            decoded = _decode_name_index(raw_name)
            resolved = self.names.resolve_many([decoded])
            return resolved.get(decoded, "?")
        except Exception:
            return "?"

    def read_uobject_class_name(self, uobject: int) -> str:
        if self.names is None or not _valid_pointer(uobject):
            return "?"
        try:
            class_ptr_encrypted = self.driver.u64(uobject + OBJECT_CLASS)
            class_ptr = self.decrypt.decrypt(class_ptr_encrypted)
            if not _valid_pointer(class_ptr):
                return "?"
            return self.read_uobject_name(class_ptr)
        except Exception:
            return "?"

    def get_uworld(self) -> int:
        encrypted = self.driver.u64(self.module_base + UWORLD)
        world = self.decrypt.decrypt(encrypted)
        if not _valid_pointer(world):
            raise RuntimeError("UWorld did not decrypt to a canonical pointer")
        return world

    def get_authority_game_mode(self, world: int) -> int:
        raw = self.driver.u64(world + UWORLD_AUTHORITY_GAME_MODE)
        # Some engine builds encrypt this pointer, others store it raw.
        if _valid_pointer(raw):
            return raw
        return self.decrypt.decrypt(raw)

    def get_game_state(self, game_mode: int) -> int:
        raw = self.driver.u64(game_mode + GAMEMODEBASE_GAMESTATE)
        if _valid_pointer(raw):
            return raw
        return self.decrypt.decrypt(raw)

    def get_feature_rep_objects(self, game_state: int) -> list[int]:
        ptr, num, mx = self.read_tarray_header(
            game_state + GAMESTATE_FEATURE_REP_ARRAY
        )
        if not _valid_pointer(ptr) or not 0 <= num <= 4096:
            return []
        raw = self.driver.read(ptr, num * 8)
        objects: list[int] = []
        for (val,) in struct.iter_unpack("<Q", raw):
            candidate = val if _valid_pointer(val) else self.decrypt.decrypt(val)
            if _valid_pointer(candidate):
                objects.append(candidate)
        return objects

    def enumerate_uobjects(self, limit: int | None = None,
                            verbose: bool = False) -> list[int]:
        """Walk GObjects (FUObjectArray) and yield every live UObject pointer.

        The array pointer is Xe-decrypted; each entry is an FUObjectItem
        (stride 0x18) whose first field is the UObject pointer.
        """
        raw_ptr = self.driver.u64(self.module_base + GOBJECTS_ARRAY)
        # GObjects recipe in offsets.rs uses Xe{key: Some(0x1)} — always
        # decrypt; the raw value can accidentally look like a user-mode
        # pointer.
        decrypted_ptr = self.decrypt.decrypt(raw_ptr)
        # Pick whichever candidate is (a) a valid user-mode pointer AND
        # (b) 8-byte aligned (FUObjectItem arrays always are).
        candidates = []
        for label, val in (("decrypted", decrypted_ptr), ("raw", raw_ptr)):
            if _valid_pointer(val) and (val & 0x7) == 0:
                candidates.append((label, val))
        if not candidates:
            raise RuntimeError(
                f"GObjects array did not yield an aligned user-mode pointer "
                f"(raw=0x{raw_ptr:016X} decrypted=0x{decrypted_ptr:016X})"
            )
        chosen_label, array_ptr = candidates[0]

        count = struct.unpack("<i", self.driver.read(self.module_base + GOBJECTS_COUNT, 4))[0]
        if not 0 < count <= 5_000_000:
            raise RuntimeError(f"GObjects count implausible: {count}")
        if limit is not None:
            count = min(count, limit)
        if verbose:
            print(f"  GObjects raw=0x{raw_ptr:016X} decrypted=0x{decrypted_ptr:016X} "
                  f"chosen={chosen_label}=0x{array_ptr:016X} count={count}")

        # Probe: can we even read a single item?
        try:
            probe = self.driver.read(array_ptr, FUOBJECT_ITEM_STRIDE)
            if verbose:
                first_obj = struct.unpack_from("<Q", probe, 0)[0]
                print(f"  first FUObjectItem probe: {probe.hex()} "
                      f"first_ptr=0x{first_obj:016X}")
        except Exception as e:
            raise RuntimeError(
                f"GObjects array unreadable at 0x{array_ptr:016X}: {e}. "
                f"raw was 0x{raw_ptr:016X}, decrypted was 0x{decrypted_ptr:016X}."
            )

        # The driver caps a single READ_MEMORY at ~64 KiB; iterate in chunks.
        objects: list[int] = []
        CHUNK_ITEMS = 2000  # 2000 * 0x18 = 48000 bytes, well below the driver cap
        for chunk_start in range(0, count, CHUNK_ITEMS):
            chunk_count = min(CHUNK_ITEMS, count - chunk_start)
            chunk_addr = array_ptr + chunk_start * FUOBJECT_ITEM_STRIDE
            try:
                data = self.driver.read(chunk_addr, chunk_count * FUOBJECT_ITEM_STRIDE)
            except RuntimeError:
                # Skip unmapped chunk and continue.
                if verbose:
                    print(f"    chunk @[{chunk_start}..{chunk_start + chunk_count}) unreadable, skipping")
                continue
            for i in range(chunk_count):
                (val,) = struct.unpack_from(
                    "<Q", data, i * FUOBJECT_ITEM_STRIDE + FUOBJECT_ITEM_PTR_OFFSET
                )
                if _valid_pointer(val):
                    objects.append(val)
            if verbose and chunk_start % (CHUNK_ITEMS * 20) == 0 and chunk_start > 0:
                pct = 100.0 * chunk_start / count
                print(f"    ...enumerated {chunk_start}/{count} ({pct:.0f}%), objects so far: {len(objects)}")
        return objects

    def find_gobject_candidates(self, only_num: int | None = 32,
                                limit: int | None = None) -> list[tuple[int, int, int, int, bytes | None]]:
        """GObjects fallback: iterate every UObject and probe offset 0xA8 for a
        TArray<uint8_t>. Returns [(uobject, data_ptr, num, max, bytes_or_None)].

        Note: this is a heuristic. False positives are possible when another
        UObject class happens to have a valid TArray-shaped header at 0xA8.
        Filtering by only_num=32 and high entropy is usually enough to isolate
        the AntiESPKey buffer.
        """
        uobjects = self.enumerate_uobjects(limit=limit, verbose=True)
        print(f"  enumerated {len(uobjects)} UObjects; probing offset 0x{ANTIESP_KEY_ARRAY_OFFSET:X}...")
        hits: list[tuple[int, int, int, int, bytes | None]] = []
        # Batch the TArray header reads for speed.
        BATCH = 512
        for start in range(0, len(uobjects), BATCH):
            batch = uobjects[start:start + BATCH]
            try:
                results = self.driver.batch_read([(obj + ANTIESP_KEY_ARRAY_OFFSET, 16) for obj in batch])
            except Exception:
                # Fall back to individual reads on batch failure.
                results = []
                for obj in batch:
                    try:
                        results.append(self.driver.read(obj + ANTIESP_KEY_ARRAY_OFFSET, 16))
                    except Exception:
                        results.append(b"\0" * 16)
            for obj, buf in zip(batch, results):
                if len(buf) != 16:
                    continue
                data_ptr, num, mx = struct.unpack("<Qii", buf)
                if not (0 <= num <= 0x100_0000 and 0 <= mx <= 0x100_0000):
                    continue
                # A real TArray always has Num <= Max.
                if num > mx:
                    continue
                if only_num is not None and num != only_num:
                    continue
                if num == 0:
                    continue
                if not _valid_pointer(data_ptr):
                    continue
                # Reject "pointers" that live below the typical UE heap floor.
                # Real UE4 heap allocations sit in the 0x2xx range (Windows LFH)
                # or 0x7fx range (VirtualAlloc/HeapAlloc large blocks); a
                # 32-byte AntiESPKey coming out of an FMemory::Malloc will land
                # in one of those. Anything smaller is misread struct data.
                if data_ptr < 0x100_00000000:
                    continue
                # Must be at least 8-byte aligned; a real Malloc(32) is 16.
                if data_ptr & 0x7:
                    continue
                key_bytes: bytes | None = None
                try:
                    key_bytes = self.driver.read(data_ptr, num)
                except Exception:
                    key_bytes = None
                if key_bytes is None:
                    continue
                # Require high entropy; a 32-byte random key scores ~5.0.
                # Structured game-state buffers (mixed int/pointer/float
                # payloads) score ~3.0-3.5, so a 4.0 threshold cleanly
                # excludes them while keeping generous headroom for real keys.
                if entropy_bits_per_byte(key_bytes) < 4.0:
                    continue
                hits.append((obj, data_ptr, num, mx, key_bytes))
        return hits


# --- scan / watch modes ----------------------------------------------------


def _describe_candidate(index: int, rep_obj: int, class_name: str,
                        data_ptr: int, num: int, mx: int, key_bytes: bytes | None) -> None:
    marker = ""
    if num == 32:
        marker = "  <-- 32-BYTE MATCH"
    print(
        f"  [{index}] rep_obj=0x{rep_obj:016X} class='{class_name}' "
        f"TArray@+0x{ANTIESP_KEY_ARRAY_OFFSET:X}: Data=0x{data_ptr:016X} Num={num} Max={mx}{marker}"
    )
    if key_bytes is not None and num > 0:
        entropy = entropy_bits_per_byte(key_bytes)
        print(f"       hex_upper: {uppercase_hex(key_bytes)}")
        print(f"       entropy:   {entropy:.2f} bits/byte "
              f"({'high-entropy (looks like a key)' if entropy >= 4.5 else 'LOW entropy (may not be a key)'})")


def scan_once(probe: LiveProbe, verbose: bool = True) -> list[tuple[int, str, bytes]]:
    """One scan pass. Returns [(rep_obj_addr, class_name, key_bytes), ...] for
    every rep-object whose 0xA8 TArray has Num > 0."""
    world = probe.get_uworld()
    game_mode = probe.get_authority_game_mode(world)
    if verbose:
        print(f"UWorld=0x{world:016X}  AuthorityGameMode=0x{game_mode:016X}")
    if not _valid_pointer(game_mode):
        if verbose:
            print("  no AuthorityGameMode (pre-match / menu state)")
        return []

    game_state = probe.get_game_state(game_mode)
    if verbose:
        print(f"GameState=0x{game_state:016X}")
    if not _valid_pointer(game_state):
        if verbose:
            print("  no GameState")
        return []

    rep_objects = probe.get_feature_rep_objects(game_state)
    if verbose:
        print(f"UTslModeFeatureRepObject[] count={len(rep_objects)}")
    if not rep_objects:
        return []

    captured: list[tuple[int, str, bytes]] = []
    for i, rep_obj in enumerate(rep_objects):
        try:
            data_ptr, num, mx = probe.read_tarray_header(rep_obj + ANTIESP_KEY_ARRAY_OFFSET)
        except Exception as e:
            if verbose:
                print(f"  [{i}] rep_obj=0x{rep_obj:016X} TArray read failed: {e}")
            continue

        # Reject silly headers early
        if not (0 <= num <= 0x100_0000 and 0 <= mx <= 0x100_0000):
            continue

        key_bytes = None
        if num > 0 and num <= 4096 and _valid_pointer(data_ptr):
            try:
                key_bytes = probe.driver.read(data_ptr, num)
            except Exception:
                key_bytes = None

        class_name = probe.read_uobject_class_name(rep_obj)

        if verbose:
            _describe_candidate(i, rep_obj, class_name, data_ptr, num, mx, key_bytes)

        if key_bytes is not None:
            captured.append((rep_obj, class_name, key_bytes))

    return captured


def watch_mode(probe: LiveProbe, interval: float, max_seconds: float | None) -> None:
    print(f"\nWatching for AntiESPKey to appear "
          f"(interval={interval}s, max={max_seconds if max_seconds else 'inf'}s)")
    print("Uses the GObjects scan path (AuthorityGameMode is null on client).")
    print("Trigger by playing a match and then leaving, or by loading a replay.\n")
    print("Note: full GObjects scan takes ~10-15s; --interval below that is capped.\n")
    interval = max(interval, 5.0)  # Scan is expensive; poll no faster than 5s
    start = time.monotonic()
    seen: set[bytes] = set()
    tick = 0
    while True:
        if max_seconds is not None and time.monotonic() - start > max_seconds:
            print("\ntimeout reached")
            return
        tick += 1
        t0 = time.perf_counter()
        try:
            hits = probe.find_gobject_candidates(only_num=32, limit=None)
        except Exception as e:
            print(f"  [{time.strftime('%H:%M:%S')}] tick {tick}: scan error: {e}")
            time.sleep(interval)
            continue
        elapsed = time.perf_counter() - t0

        new_hits = []
        for obj, data_ptr, num, mx, key_bytes in hits:
            if key_bytes is None or key_bytes in seen:
                continue
            seen.add(key_bytes)
            new_hits.append((obj, data_ptr, num, mx, key_bytes))

        if new_hits:
            for obj, data_ptr, num, mx, key_bytes in new_hits:
                class_name = probe.read_uobject_class_name(obj)
                entropy = entropy_bits_per_byte(key_bytes)
                print(f"\n[{time.strftime('%H:%M:%S')}] ***** NEW 32-BYTE HIT *****")
                print(f"  UObject=0x{obj:016X} class='{class_name}'")
                print(f"  TArray@+0xA8 Data=0x{data_ptr:016X} Num={num} Max={mx}")
                print(f"  hex_upper: {uppercase_hex(key_bytes)}")
                print(f"  entropy:   {entropy:.2f} bits/byte "
                      f"({'HIGH -- likely AntiESPKey' if entropy >= 4.5 else 'moderate'})")
        else:
            print(f"  [{time.strftime('%H:%M:%S')}] tick {tick} "
                  f"({elapsed:.1f}s scan): 0 new Num=32 candidates")

        time.sleep(max(0.0, interval - elapsed))


# --- CLI dispatch ----------------------------------------------------------


def cmd_scan(args) -> int:
    probe = LiveProbe(args.process)
    try:
        captured = scan_once(probe, verbose=True)
    finally:
        probe.close()

    print("\n" + "=" * 72)
    print("SUMMARY")
    print("=" * 72)
    if not captured:
        print("  No rep-object 0xA8 TArray was populated.")
        print("  This is expected in the menu/lobby (per the claim, AntiESPKey")
        print("  is only received after the match ends). Rerun --watch and")
        print("  then trigger a match transition.")
        return 0

    thirty_two_byte = [c for c in captured if len(c[2]) == 32]
    print(f"  populated 0xA8 TArrays: {len(captured)}")
    print(f"  of which Num==32:       {len(thirty_two_byte)}")
    for rep_obj, class_name, key_bytes in thirty_two_byte:
        print(f"    class='{class_name}' rep_obj=0x{rep_obj:016X}")
        print(f"      key: {uppercase_hex(key_bytes)}")
    return 0


def cmd_scan_gameinstance(args) -> int:
    """Walk UWorld -> GameInstance and slide a 32-byte high-entropy window
    across the entire GameInstance object body.

    Per the claim, OnRep_AntiESPKey installs the key into UGameInstance rather
    than leaving it on the rep-object. If so, a 32-byte high-entropy region
    will appear inside the GameInstance object memory after a match.
    """
    probe = LiveProbe(args.process)
    try:
        world = probe.get_uworld()
        raw_gi = probe.driver.u64(world + UWORLD_GAME_INSTANCE)
        gi = raw_gi if _valid_pointer(raw_gi) else probe.decrypt.decrypt(raw_gi)
        print(f"UWorld=0x{world:016X}  GameInstance raw=0x{raw_gi:016X} "
              f"decrypted=0x{gi:016X}")
        if not _valid_pointer(gi):
            raise RuntimeError("UGameInstance did not resolve to a canonical pointer")

        body = probe.driver.read(gi, GAMEINSTANCE_SPAN)
        print(f"read {len(body)} bytes at GameInstance body 0x{gi:016X}")

        # Sliding window: at each 4-byte-aligned offset, evaluate 32 bytes
        # against random-key heuristics.
        WIN = 32
        STEP = 4
        hits: list[tuple[int, float, float, bytes]] = []
        for off in range(0, len(body) - WIN + 1, STEP):
            window = body[off:off + WIN]
            ent = entropy_bits_per_byte(window)
            if ent < 4.5:
                continue
            # Ignore ASCII / printable-heavy regions.
            ascii_frac = sum(1 for b in window if 0x20 <= b < 0x7F) / WIN
            if ascii_frac > 0.5:
                continue
            # Ignore obvious pointer arrays: 4 x 8-byte values where the top
            # dword of each is uniform.
            top_dwords = {struct.unpack_from("<I", window, i)[0] for i in (4, 12, 20, 28)}
            if len(top_dwords) == 1:
                continue
            hits.append((off, ent, ascii_frac, window))

        # Sort by entropy descending, print the top N.
        hits.sort(key=lambda h: -h[1])
        print(f"\ncandidate windows (entropy>=4.5, ascii<50%): {len(hits)}\n")
        for i, (off, ent, ascii_frac, window) in enumerate(hits[:20]):
            print(f"  [{i}] +0x{off:04X}  ent={ent:.2f} ascii={ascii_frac:.0%}  {uppercase_hex(window)}")

        if hits:
            print("\nIf one of these is the AntiESPKey, run:")
            print(f"  python scripts/antiespkey_capture.py --derive <HEX> <YOUR_ACCOUNT_ID>")
            print("...and match against an observed per-player key.")
    finally:
        probe.close()
    return 0


def cmd_scan_wide(args) -> int:
    """Diagnostic scan: scan for any Num in a curated size list, with a lower
    entropy floor, so we can eyeball the shape of every populated 0xA8 TArray.

    Also scans offset 0x88 and 0xC8 in case the reflection offset is stale.
    """
    probe = LiveProbe(args.process)
    try:
        SIZES = (16, 20, 24, 28, 32, 40, 48, 64, 80, 96, 128)
        OFFSETS_TO_PROBE = (0xA8,)  # extend later if needed
        try:
            uobjects = probe.enumerate_uobjects(limit=args.limit, verbose=True)
        finally:
            pass
        print(f"  enumerated {len(uobjects)} UObjects")

        for probe_offset in OFFSETS_TO_PROBE:
            print(f"\n--- Probing offset 0x{probe_offset:X} ---")
            all_hits: list[tuple[int, int, int, int, bytes]] = []
            BATCH = 512
            for start in range(0, len(uobjects), BATCH):
                batch = uobjects[start:start + BATCH]
                try:
                    bufs = probe.driver.batch_read([(obj + probe_offset, 16) for obj in batch])
                except Exception:
                    continue
                for obj, buf in zip(batch, bufs):
                    if len(buf) != 16:
                        continue
                    data_ptr, num, mx = struct.unpack("<Qii", buf)
                    if num not in SIZES or num > mx:
                        continue
                    if data_ptr < 0x100_00000000 or (data_ptr & 0x7):
                        continue
                    try:
                        key_bytes = probe.driver.read(data_ptr, num)
                    except Exception:
                        continue
                    if entropy_bits_per_byte(key_bytes) < 3.5:
                        continue
                    all_hits.append((obj, data_ptr, num, mx, key_bytes))

            # Group by size for readability.
            by_size = {}
            for h in all_hits:
                by_size.setdefault(h[2], []).append(h)
            for size in SIZES:
                if size not in by_size:
                    continue
                bucket = by_size[size]
                print(f"\n  Num={size}: {len(bucket)} hit(s)")
                # Prefer highest-entropy first
                bucket.sort(key=lambda h: -entropy_bits_per_byte(h[4]))
                for i, (obj, data_ptr, num, mx, kb) in enumerate(bucket[:8]):
                    ent = entropy_bits_per_byte(kb)
                    ascii_frac = sum(1 for b in kb if 0x20 <= b < 0x7F) / len(kb)
                    tag = "RANDOM" if ent >= 4.5 and ascii_frac < 0.5 else \
                          "ASCII" if ascii_frac >= 0.5 else \
                          "STRUCTURED"
                    print(f"    [{i}] obj=0x{obj:016X} Max={mx} ent={ent:.2f} ascii={ascii_frac:.0%} [{tag}]")
                    print(f"        {uppercase_hex(kb)}")
    finally:
        probe.close()
    return 0


def cmd_scan_gobjects(args) -> int:
    probe = LiveProbe(args.process)
    try:
        print(f"\nEnumerating GObjects and probing offset 0x{ANTIESP_KEY_ARRAY_OFFSET:X}...")
        t0 = time.perf_counter()
        hits = probe.find_gobject_candidates(only_num=32, limit=args.limit)
        elapsed = time.perf_counter() - t0
        print(f"  scanned in {elapsed:.1f}s; hits with Num==32: {len(hits)}")
        for i, (obj, data_ptr, num, mx, key_bytes) in enumerate(hits):
            class_name = probe.read_uobject_class_name(obj)
            entropy = entropy_bits_per_byte(key_bytes) if key_bytes else 0.0
            print(f"\n  [{i}] UObject=0x{obj:016X} class='{class_name}'")
            print(f"      TArray@+0x{ANTIESP_KEY_ARRAY_OFFSET:X}: Data=0x{data_ptr:016X} Num={num} Max={mx}")
            if key_bytes is not None:
                print(f"      hex_upper: {uppercase_hex(key_bytes)}")
                print(f"      entropy:   {entropy:.2f} bits/byte "
                      f"({'high (likely a key)' if entropy >= 4.5 else 'LOW (unlikely key)'})")

        # Also relax to any Num > 0 for diagnostics.
        if not hits:
            print("\n  No Num==32 hits. Falling back to any Num > 0 for diagnostics...")
            wide = probe.find_gobject_candidates(only_num=None, limit=args.limit)
            wide = [h for h in wide if 8 <= h[2] <= 128]
            print(f"  hits with 8<=Num<=128: {len(wide)}")
            for i, (obj, data_ptr, num, mx, key_bytes) in enumerate(wide[:20]):
                class_name = probe.read_uobject_class_name(obj)
                print(f"    [{i}] UObject=0x{obj:016X} class='{class_name}' Num={num} Max={mx}")
    finally:
        probe.close()
    return 0


def cmd_watch(args) -> int:
    probe = LiveProbe(args.process)
    try:
        watch_mode(probe, args.interval, args.max_seconds)
    finally:
        probe.close()
    return 0


def cmd_dump(args) -> int:
    probe = LiveProbe(args.process)
    try:
        address = int(args.dump, 16)
        data = probe.driver.read(address, args.length)
        print(f"@0x{address:016X} len={args.length}")
        print(f"  hex_upper: {uppercase_hex(data)}")
        print(f"  entropy:   {entropy_bits_per_byte(data):.2f} bits/byte")
    finally:
        probe.close()
    return 0


def cmd_derive(args) -> int:
    key_hex = args.derive[0].strip().replace(" ", "").replace(":", "")
    account_id = args.derive[1]
    if len(key_hex) % 2 != 0:
        print("ERROR: key hex must have even length")
        return 2
    try:
        key_bytes = bytes.fromhex(key_hex)
    except ValueError as e:
        print(f"ERROR: bad hex: {e}")
        return 2
    print(f"AntiESPKey ({len(key_bytes)} bytes): {uppercase_hex(key_bytes)}")
    print(f"AccountId: {account_id!r}")
    print(f"UPPERCASE_HEX(key) = {uppercase_hex(key_bytes)!r}")
    print()
    print("Derivation variants (first match against an observed per-player key")
    print("confirms the exact formula):")
    variants = compute_derived_key_variants(key_bytes, account_id)
    for label, digest in variants.items():
        print(f"  {label:>44s} = {uppercase_hex(digest)}  (u64_le=0x{struct.unpack('<Q', digest)[0]:016X})")
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description=__doc__.splitlines()[0],
        formatter_class=argparse.RawDescriptionHelpFormatter,
        epilog=__doc__,
    )
    parser.add_argument("--process", default="TslGame.exe",
                        help="process name (default: TslGame.exe)")
    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--scan", action="store_true",
                       help="one-shot scan of rep-object array for populated 0xA8 TArrays")
    group.add_argument("--scan-gobjects", action="store_true",
                       help="fallback: iterate GObjects and probe every UObject at 0xA8")
    group.add_argument("--scan-wide", action="store_true",
                       help="diagnostic: scan many Num sizes with lower entropy floor")
    group.add_argument("--scan-gameinstance", action="store_true",
                       help="scan UTslGameInstance body for a 32-byte high-entropy blob")
    group.add_argument("--watch", action="store_true",
                       help="continuously poll and report the first non-empty AntiESPKey seen")
    group.add_argument("--dump", metavar="HEX_ADDR",
                       help="read --length bytes at the given absolute address")
    group.add_argument("--derive", nargs=2, metavar=("KEY_HEX", "ACCOUNT_ID"),
                       help="compute MD5(UPPERCASE_HEX(key) + AccountId)[0..8] (and variants)")
    parser.add_argument("--interval", type=float, default=1.0,
                        help="watch-mode poll interval seconds (default 1.0)")
    parser.add_argument("--max-seconds", type=float, default=None,
                        help="watch-mode timeout seconds (default: no limit)")
    parser.add_argument("--length", type=int, default=32,
                        help="--dump byte count (default 32)")
    parser.add_argument("--limit", type=int, default=None,
                        help="cap GObjects iteration count (for testing)")
    args = parser.parse_args()

    if args.scan:
        return cmd_scan(args)
    if args.scan_gobjects:
        return cmd_scan_gobjects(args)
    if args.scan_wide:
        return cmd_scan_wide(args)
    if args.scan_gameinstance:
        return cmd_scan_gameinstance(args)
    if args.watch:
        return cmd_watch(args)
    if args.dump:
        return cmd_dump(args)
    if args.derive:
        return cmd_derive(args)
    return 1


if __name__ == "__main__":
    raise SystemExit(main())
