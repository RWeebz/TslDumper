"""Driver-only live probe for the PUBG (TslGame 2608.1.2.7) encrypted-health block.

Reads the live TslGame process via the read-only driver protocol, walks
UWorld -> CurrentLevel -> NativeActorContainer -> ActorArray, filters each
actor for the ATslCharacterBase-derived health-block shape, and decodes the
current health value using the 64-byte XOR S-box baked into
`FUN_7ff702c2e914` (Ghidra RVA 0xD3E914).

This is the driver-only counterpart to §10 of
`docs/research/tslgame-2608-1-2-7-health-decoder-offsets-20260827.md` -- for
in-match capture where Cheat Engine and Ghidra are not usable (BE may kill
usermode debuggers; the driver uses only READ_MEMORY (0x07) and BATCH_READ
(0x0A) so it stays invisible to BE's user-mode debugger checks).

Usage:
    # One-shot scan of every actor's health.
    python health_esp_probe.py --scan

    # Poll every 1s until interrupted (Ctrl+C).
    python health_esp_probe.py --watch --interval 1.0

    # Dump one actor's full health block (parent + subclass slot) for inspection.
    python health_esp_probe.py --dump 0x1E6E6EEA060

    # Monitor ONE actor to find the live current-HP offset:
    # keep your character in view, take damage, watch which field drops.
    python health_esp_probe.py --monitor 0x1E6E6EEA060 --interval 0.2

    # Verify the codec on synthetic data: XOR `cipher_hex` with S-box @ `seed`.
    python health_esp_probe.py --decode 0102030405060708 34911D0A

    # Skip the class-name resolution (NamePool init) -- faster, no class label.
    python health_esp_probe.py --scan --no-names

Build target: TslGame 2608.1.2.7 (offsets from
output/2608.1.2.7/selected-offsets.rs and the health-decoder audit note).
Fresh builds require re-verifying the S-box and offsets.
"""

from __future__ import annotations

import argparse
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

# UWorld -> CurrentLevel -> NativeActorContainer -> ActorArray
UWORLD_CURRENT_LEVEL = 0x9A8       # Xe encrypted
LEVEL_ACTOR_CONTAINER = 0x2A0      # Xe encrypted
ACTOR_CONTAINER_ARRAY = 0x0        # inline TArray (data, num, max)

# UObject layout
OBJECT_ID = 0x18            # encoded name index
OBJECT_CLASS = 0x20         # encrypted class pointer

# ATslCharacterBase health-block offsets (parent-class cipher context).
#
# The 24-byte F_ce4d8ce187 struct at +0xA58 is the "cipher context".  Live
# evidence from actor 0x000002248E070040 (Health2 mirror=100.0, DBNO=100.0,
# seed=0x131, enc_flag=1) shows the ACTUAL layout is:
#
#     +0xA58  u32  ciphertext     (encrypted HP; low 32 of what looked like "salt")
#     +0xA5C  u32  rotating_cover (RDTSC-derived; changes on every write)
#     +0xA60  u64  mirror_ptr     (points to the plaintext copy, usually actor+0xA40)
#     +0xA68  u32  seed           (XOR offset into the 64-byte S-box)
#     +0xA6C  u8   slot_idx       (constructor path; ignored on the read path)
#     +0xA6D  u8   enc_flag       (1 = decrypt required; 0 = read via mirror_ptr)
#
# The ciphertext at +0xA58, XOR'd byte-by-byte with sbox[(seed+i)&0x3F], yields
# the plaintext HP as a float.  The plaintext mirror at +0xA40 exists as a
# backup and is what the fallback path returns when HeaFlag==3 or counter==0.
#
HEA_FLAG = 0x1A8            # uint8  - HeaFlag: 3 -> plaintext fallback (DBNO/dead)
HEALTH1_COUNTER = 0xA44     # int32  - replication counter; 0 -> plaintext
HEALTH2_MIRROR = 0xA40      # float  - plaintext mirror
BUFF_COMPONENT_PTR = 0xA50  # UBuffComponent* - identifies ATslCharacterBase
CIPHER_CTX_CIPHERTEXT = 0xA58   # u32 encrypted HP (low 32 of the "salt qword")
CIPHER_CTX_COVER = 0xA5C        # u32 rotating RDTSC-derived cover (high 32 of "salt")
CIPHER_CTX_MIRROR_PTR = 0xA60   # u64 pointer to the plaintext mirror
CIPHER_CTX_SEED = 0xA68         # u32 XOR seed
CIPHER_CTX_SLOT_IDX = 0xA6C     # u8  constructor path index; ignored on read
CIPHER_CTX_ENC = 0xA6D          # u8  enc_flag
# Legacy aliases (retained for verbose diagnostics only).
HEALTH4_SLOTS = 0xA58
HEALTH6_SEED = 0xA68
HEALTH3_SLOT_INDEX = 0xA6C
HEALTH5_ENC_FLAG = 0xA6D

# ATslCharacter reflected DBNO / GroggyHealth (SDK-reflected, from selected-offsets.rs)
DBNO_HEALTH = 0x19A0        # float  - TslCharacter::DBNOHealth (aka GroggyHealth)
DBNO_HEALTH_MAX = 0x1830    # float  - TslCharacter::DBNOHealthMax

# ATslCharacter subclass cipher-context (primary damage-path, §4b of the audit doc).
# Same 24-byte F_ce4d8ce187 layout as the parent-slot at +0xA58.
ASC_ENGAGED_FLAG = 0x3552       # uint8  - if set, dispatch to AbilitySystem-mediated getter
SUB_CIPHER_CIPHERTEXT = 0x3568  # u32 encrypted HP
SUB_CIPHER_COVER = 0x356C       # u32 rotating cover
SUB_CIPHER_MIRROR_PTR = 0x3570  # u64 pointer to plaintext mirror
SUB_CIPHER_SEED = 0x3578        # u32 seed
SUB_CIPHER_SLOT_IDX = 0x357C    # u8  slot_idx
SUB_CIPHER_ENC = 0x357D         # u8  enc_flag
# Legacy aliases.
SUB_HEALTH_SLOTS = 0x3568
SUB_HEALTH_SEED = 0x3578
SUB_HEALTH_SLOT_INDEX = 0x357C
SUB_HEALTH_ENC_FLAG = 0x357D

MIN_USER_ADDRESS = 0x10000
MAX_USER_ADDRESS = 0x00007FFF_FFFFFFFF


# --- 64-byte XOR S-box (concat of the 16 Health_keys, little-endian) -------
# Verified byte-for-byte against FUN_7ff702c2e914's 16 `MOV imm32` sequence.
HEALTH_SBOX_U32 = (
    0xCEC7A58F, 0x9B63B216, 0xCA2B72A5, 0x163848B3,
    0x34911D0A, 0x23DDBD34, 0x0945B3C8, 0xA521A621,
    0x0BBD7A58, 0xB0EF1687, 0xE27503A6, 0x878ADB28,
    0xBD34D3D5, 0x1693B307, 0xB3099E38, 0xF2C72ACC,
)
HEALTH_SBOX = b"".join(struct.pack("<I", v) for v in HEALTH_SBOX_U32)
assert len(HEALTH_SBOX) == 64


# --- Health decoder --------------------------------------------------------


def xor_apply_4bytes(cipher: bytes, seed: int) -> bytes:
    """Apply the game's 4-byte symmetric XOR codec (FUN_7ff702c2e914).

    `data[i] ^= sbox[(seed + i) & 0x3F]` for i in 0..3.
    """
    if len(cipher) != 4:
        raise ValueError(f"cipher must be 4 bytes, got {len(cipher)}")
    return bytes(
        cipher[i] ^ HEALTH_SBOX[(seed + i) & 0x3F] for i in range(4)
    )


def decode_slot(cipher: bytes, seed: int) -> tuple[float, int]:
    """Return (float_value, uint32_value) after applying the codec."""
    plain = xor_apply_4bytes(cipher, seed)
    return struct.unpack("<f", plain)[0], struct.unpack("<I", plain)[0]


# --- Actor filter (§10.6 of the audit doc) ---------------------------------


def looks_like_encrypted_character(
    block: bytes,
    module_base: int,
    module_size: int,
) -> bool:
    """Predicate for identifying ATslCharacterBase-derived instances.

    `block` must be the first ~0xA70 bytes of the candidate actor, starting
    at its base address.  Returns True if every field in the health block
    reads as plausible for a live character.
    """
    if len(block) < 0xA70:
        return False

    # 1. vtable pointer at +0x00 must lie inside the TslGame image.
    (vtable,) = struct.unpack_from("<Q", block, 0x0)
    if not (module_base <= vtable < module_base + module_size):
        return False

    # 2. HeaFlag byte at +0x1A8 must be a valid state enum (0..3).
    hea_flag = block[HEA_FLAG]
    if hea_flag > 3:
        return False

    # 3. Health1 replication counter: small non-negative int.
    (counter,) = struct.unpack_from("<i", block, HEALTH1_COUNTER)
    if counter < 0 or counter > 1_000_000:
        return False

    # 4. Health3 slot index: within the 16-byte slot buffer.
    if block[HEALTH3_SLOT_INDEX] > 15:
        return False

    # 5. Health5 encryption flag: strictly 0 or 1.
    if block[HEALTH5_ENC_FLAG] > 1:
        return False

    # 6. Health2 plaintext-mirror: not NaN, and either 0 or in [0, 2000].
    (mirror,) = struct.unpack_from("<f", block, HEALTH2_MIRROR)
    if mirror != mirror:  # NaN
        return False
    if mirror != 0.0 and (mirror < 0.0 or mirror > 2000.0):
        return False

    return True


# --- Actor walk ------------------------------------------------------------


def walk_actors(probe: "LiveProbe", verbose: bool = False) -> tuple[list[int], int, int]:
    """Return (actor_pointers, container_data_addr, container_count).

    Walks UWorld -> CurrentLevel -> NativeActorContainer -> ActorArray using
    the recipe from selected-offsets.rs.  When `verbose`, prints each hop.
    """
    world = probe.get_uworld()
    if verbose:
        print(f"  UWorld                = 0x{world:016X}")

    try:
        encrypted_level = probe.driver.u64(world + UWORLD_CURRENT_LEVEL)
    except RuntimeError as exc:
        raise RuntimeError(
            f"failed reading CurrentLevel at 0x{world + UWORLD_CURRENT_LEVEL:016X}: {exc}. "
            f"UWorld decrypt likely landed on an unmapped address -- game may be in a "
            f"world-transition state (main menu loading, match loading, or between rounds). "
            f"Wait for the character-select or in-match world to finish loading and retry."
        ) from None
    level = probe.decrypt.decrypt(encrypted_level)
    if verbose:
        print(f"  CurrentLevel enc/dec  = 0x{encrypted_level:016X} / 0x{level:016X}")
    if not _valid_pointer(level):
        raise RuntimeError("CurrentLevel did not decrypt to a canonical pointer")

    try:
        encrypted_container = probe.driver.u64(level + LEVEL_ACTOR_CONTAINER)
    except RuntimeError as exc:
        raise RuntimeError(
            f"failed reading NativeActorContainer at 0x{level + LEVEL_ACTOR_CONTAINER:016X}: {exc}"
        ) from None
    container = probe.decrypt.decrypt(encrypted_container)
    if verbose:
        print(f"  ActorContainer enc/dec= 0x{encrypted_container:016X} / 0x{container:016X}")
    if not _valid_pointer(container):
        raise RuntimeError("NativeActorContainer did not decrypt to a canonical pointer")

    header = probe.driver.read(container + ACTOR_CONTAINER_ARRAY, 16)
    data_ptr, num, mx = struct.unpack("<Qii", header)
    if verbose:
        print(f"  ActorArray            = data=0x{data_ptr:016X} num={num} max={mx}")
    if not _valid_pointer(data_ptr) or not 0 <= num <= 65536:
        raise RuntimeError(
            f"ActorArray header implausible: data=0x{data_ptr:016X} num={num} max={mx}"
        )
    raw = probe.driver.read(data_ptr, num * 8)
    actors = [
        val for (val,) in struct.iter_unpack("<Q", raw)
        if _valid_pointer(val)
    ]
    return actors, data_ptr, num


# --- Class name resolution -------------------------------------------------


def resolve_class_names(
    probe: "LiveProbe", actors: list[int]
) -> dict[int, str]:
    """Batch-resolve the class name for every actor.

    Two rounds of decryption per actor (class pointer, then its name index),
    so we batch aggressively to amortise driver round-trips.
    """
    if probe.names is None:
        return {}
    # Round 1: read encrypted class pointer for every actor.
    class_reads = probe.driver.batch_read(
        [(actor + OBJECT_CLASS, 8) for actor in actors]
    )
    class_ptrs: dict[int, int] = {}
    for actor, blob in zip(actors, class_reads):
        try:
            enc = struct.unpack("<Q", blob)[0]
        except struct.error:
            continue
        try:
            dec = probe.decrypt.decrypt(enc)
        except Exception:
            continue
        if _valid_pointer(dec):
            class_ptrs[actor] = dec

    if not class_ptrs:
        return {}

    # Round 2: read the class's own OBJECT_ID (encoded name index).
    uniq_classes = list({ptr for ptr in class_ptrs.values()})
    id_reads = probe.driver.batch_read(
        [(cls + OBJECT_ID, 4) for cls in uniq_classes]
    )
    encoded_ids: dict[int, int] = {}
    for cls, blob in zip(uniq_classes, id_reads):
        try:
            (raw,) = struct.unpack("<I", blob)
        except struct.error:
            continue
        encoded_ids[cls] = _decode_name_index(raw)

    resolved = probe.names.resolve_many(list(encoded_ids.values()))
    class_name_by_actor: dict[int, str] = {}
    for actor, cls in class_ptrs.items():
        idx = encoded_ids.get(cls)
        if idx is not None:
            name = resolved.get(idx, "?")
            class_name_by_actor[actor] = name
    return class_name_by_actor


# --- Per-actor health readout ---------------------------------------------


def _decode_ciphertext(cipher_u32: int, seed: int, enc_flag: int) -> tuple[float, int]:
    """XOR the 4-byte ciphertext with the S-box at `seed` and interpret as f32.

    When enc_flag == 0 the value is already plaintext; no XOR is applied.
    Returns (float_value, uint32_value).
    """
    raw = struct.pack("<I", cipher_u32 & 0xFFFFFFFF)
    if enc_flag:
        return decode_slot(raw, seed)
    return (struct.unpack("<f", raw)[0], cipher_u32 & 0xFFFFFFFF)


def read_health(probe: "LiveProbe", actor: int, block: bytes) -> dict:
    """Decode the actor's health block into a dict of labeled fields.

    Uses the cipher-context-inline model (§10.7 of the audit doc, revised):
    the ciphertext is the low 32 bits of the first qword of the cipher-context
    struct.  Follows the same conditional-fallback logic as the game's own
    getter functions (§4 and §4b).
    """
    hea_flag = block[HEA_FLAG]
    (counter,) = struct.unpack_from("<i", block, HEALTH1_COUNTER)
    (mirror_f,) = struct.unpack_from("<f", block, HEALTH2_MIRROR)

    # Parent cipher context @ +0xA58 (24 bytes).
    (cipher_parent,)    = struct.unpack_from("<I", block, CIPHER_CTX_CIPHERTEXT)
    (cover_parent,)     = struct.unpack_from("<I", block, CIPHER_CTX_COVER)
    (mirror_ptr_parent,)= struct.unpack_from("<Q", block, CIPHER_CTX_MIRROR_PTR)
    (seed_parent,)      = struct.unpack_from("<I", block, CIPHER_CTX_SEED)
    slot_idx_parent     = block[CIPHER_CTX_SLOT_IDX]
    enc_flag_parent     = block[CIPHER_CTX_ENC]

    # Subclass cipher context @ +0x3568 -- one batch call for everything past the block.
    tail = probe.driver.batch_read([
        (actor + DBNO_HEALTH_MAX, 4),
        (actor + DBNO_HEALTH, 4),
        (actor + ASC_ENGAGED_FLAG, 1),
        (actor + SUB_CIPHER_CIPHERTEXT, 4),
        (actor + SUB_CIPHER_COVER, 4),
        (actor + SUB_CIPHER_MIRROR_PTR, 8),
        (actor + SUB_CIPHER_SEED, 4),
        (actor + SUB_CIPHER_SLOT_IDX, 2),  # 0x357C + 0x357D
    ])
    dbno_max = struct.unpack("<f", tail[0])[0]
    dbno = struct.unpack("<f", tail[1])[0]
    asc_engaged = tail[2][0]
    cipher_sub = struct.unpack("<I", tail[3])[0]
    cover_sub = struct.unpack("<I", tail[4])[0]
    mirror_ptr_sub = struct.unpack("<Q", tail[5])[0]
    sub_seed = struct.unpack("<I", tail[6])[0]
    sub_slot_idx = tail[7][0]
    sub_enc_flag = tail[7][1]

    parent_hp_f, parent_hp_u32 = _decode_ciphertext(cipher_parent, seed_parent, enc_flag_parent)
    sub_hp_f, sub_hp_u32 = _decode_ciphertext(cipher_sub, sub_seed, sub_enc_flag)

    # Legacy getter (FUN_7ff702eeff60) semantics.
    if hea_flag == 3 or counter == 0:
        parent_getter_val = mirror_f
    else:
        parent_getter_val = parent_hp_f

    # Primary getter (FUN_7ff702c4eb54) semantics.
    if hea_flag == 3:
        sub_getter_val = dbno   # fallback A
    elif asc_engaged:
        sub_getter_val = parent_getter_val  # ESP approximation for ASC path
    elif counter == 0:
        sub_getter_val = dbno   # fallback B
    else:
        sub_getter_val = sub_hp_f

    return {
        "hea_flag": hea_flag,
        "counter": counter,
        "mirror": mirror_f,
        # Parent context
        "parent_cipher": cipher_parent,
        "parent_cover": cover_parent,
        "parent_mirror_ptr": mirror_ptr_parent,
        "parent_seed": seed_parent,
        "parent_slot_idx": slot_idx_parent,
        "parent_enc": enc_flag_parent,
        "parent_hp": parent_hp_f,
        "parent_hp_u32": parent_hp_u32,
        "parent_getter_val": parent_getter_val,
        # Sub context
        "asc_engaged": asc_engaged,
        "sub_cipher": cipher_sub,
        "sub_cover": cover_sub,
        "sub_mirror_ptr": mirror_ptr_sub,
        "sub_seed": sub_seed,
        "sub_slot_idx": sub_slot_idx,
        "sub_enc": sub_enc_flag,
        "sub_hp": sub_hp_f,
        "sub_hp_u32": sub_hp_u32,
        "sub_getter_val": sub_getter_val,
        # Groggy fields
        "dbno": dbno,
        "dbno_max": dbno_max,
    }


# --- LiveProbe wrapper -----------------------------------------------------


class LiveProbe:
    def __init__(self, process_name: str, want_names: bool = True) -> None:
        self.driver = DriverReader()
        self.module_base = self.driver.connect(process_name)
        headers = self.driver.read(self.module_base, 0x1000)
        pe_offset = struct.unpack_from("<I", headers, 0x3C)[0]
        if headers[pe_offset:pe_offset + 4] != b"PE\0\0":
            raise RuntimeError("live module has no PE signature")
        self.timestamp = struct.unpack_from("<I", headers, pe_offset + 8)[0]
        self.image_size = struct.unpack_from("<I", headers, pe_offset + 0x50)[0]
        print(
            f"attached pid={self.driver.pid} module=0x{self.module_base:016X} "
            f"timestamp=0x{self.timestamp:08X} image_size=0x{self.image_size:X}"
        )
        self.decrypt = XeDecrypt(self.driver, self.module_base + XENUINE_DECRYPT)
        self.names = None
        if want_names:
            try:
                self.names = NamePool(self.driver, self.decrypt, self.module_base)
            except Exception as exc:
                print(f"  WARNING: NamePool init failed ({exc}); class names disabled")

    def close(self) -> None:
        try:
            self.decrypt.close()
        except Exception:
            pass

    def get_uworld(self) -> int:
        enc = self.driver.u64(self.module_base + UWORLD)
        world = self.decrypt.decrypt(enc)
        if not _valid_pointer(world):
            raise RuntimeError("UWorld did not decrypt to a canonical pointer")
        return world


# --- CLI actions -----------------------------------------------------------


def action_scan(probe: LiveProbe, verbose: bool = False) -> int:
    """One-shot scan: enumerate actors, filter, and print health for hits."""
    actors, data_ptr, num = walk_actors(probe, verbose=verbose)
    print(
        f"walked UWorld -> ActorArray "
        f"(data=0x{data_ptr:016X} count={num} valid={len(actors)})"
    )

    # Read the first 0xA70 bytes of every actor in one batch pass.
    blocks = probe.driver.batch_read([(a, 0xA70) for a in actors])
    hits = []
    for actor, block in zip(actors, blocks):
        if looks_like_encrypted_character(block, probe.module_base, probe.image_size):
            hits.append((actor, block))

    if not hits:
        print("no ATslCharacterBase-shaped actors matched the tight filter.")
        print("  (in lobby state this is expected; in-match should show local+remotes)")
        return 0

    class_names = resolve_class_names(probe, [a for a, _ in hits])

    print(f"\n{len(hits)} matching actor(s):\n")
    print(
        f"  {'address':>18}  {'class':<32}  "
        f"{'HeaFlag':>7}  {'H1':>6}  {'H5':>2}  {'S5':>2}  "
        f"{'AliveHP':>8}  {'GroggyHP':>8}  {'GroggyMax':>9}"
    )
    print("  " + "-" * 120)
    for actor, block in hits:
        info = read_health(probe, actor, block)
        klass = class_names.get(actor, "?")
        alive = info["sub_getter_val"]
        print(
            f"  0x{actor:016X}  {klass:<32}  "
            f"{info['hea_flag']:>7}  {info['counter']:>6}  "
            f"{info['parent_enc']:>2}  {info['sub_enc']:>2}  "
            f"{alive:>8.2f}  {info['dbno']:>8.2f}  {info['dbno_max']:>9.2f}"
        )
        if verbose:
            print(
                f"    parent: seed=0x{info['parent_seed']:08X} "
                f"cipher=0x{info['parent_cipher']:08X} "
                f"-> decoded=0x{info['parent_hp_u32']:08X} ({info['parent_hp']:.3f}) "
                f"mirror={info['mirror']:.3f}"
            )
            print(
                f"    sub   : seed=0x{info['sub_seed']:08X} asc={info['asc_engaged']} "
                f"cipher=0x{info['sub_cipher']:08X} "
                f"-> decoded=0x{info['sub_hp_u32']:08X} ({info['sub_hp']:.3f})"
            )
    return len(hits)


def action_watch(probe: LiveProbe, interval: float, verbose: bool) -> None:
    """Poll continuously.  Ctrl+C to stop."""
    print(f"watching every {interval:.2f}s; Ctrl+C to stop")
    try:
        while True:
            print(f"\n[{time.strftime('%H:%M:%S')}]")
            action_scan(probe, verbose=verbose)
            time.sleep(interval)
    except KeyboardInterrupt:
        print("\ninterrupted.")


def action_dump(probe: LiveProbe, actor: int) -> None:
    """Dump the full health block on a single actor for inspection."""
    block = probe.driver.read(actor, 0xA70)
    if not looks_like_encrypted_character(block, probe.module_base, probe.image_size):
        print(
            f"WARNING: actor 0x{actor:016X} does NOT pass the tight filter.\n"
            f"  Its fields probably do not follow the ATslCharacterBase layout, "
            f"and the decoded values below may be meaningless."
        )
    info = read_health(probe, actor, block)
    (vtable,) = struct.unpack_from("<Q", block, 0x0)
    print(f"actor = 0x{actor:016X}")
    print(f"  vtable          = 0x{vtable:016X}")
    print(f"  HeaFlag  @0x1A8 = {info['hea_flag']}")
    print(f"  Health2  @0xA40 = {info['mirror']:.3f}  (plaintext mirror)")
    print(f"  Health1  @0xA44 = {info['counter']}  (replication counter)")
    print(f"  BuffComp @0xA50 = 0x{struct.unpack_from('<Q', block, BUFF_COMPONENT_PTR)[0]:016X}")
    print()
    print(f"  Parent cipher context (F_ce4d8ce187 @+0xA58):")
    print(f"    ciphertext @0xA58 = 0x{info['parent_cipher']:08X}")
    print(f"    cover      @0xA5C = 0x{info['parent_cover']:08X}  (RDTSC rotating)")
    print(f"    mirror_ptr @0xA60 = 0x{info['parent_mirror_ptr']:016X}"
          f"{'  (== actor+0xA40)' if info['parent_mirror_ptr'] == actor + 0xA40 else ''}")
    print(f"    seed       @0xA68 = 0x{info['parent_seed']:08X}")
    print(f"    slot_idx   @0xA6C = {info['parent_slot_idx']}  (constructor path; ignored on read)")
    print(f"    enc_flag   @0xA6D = {info['parent_enc']}")
    print(f"    decoded HP        = 0x{info['parent_hp_u32']:08X} = {info['parent_hp']:.3f} f32")
    print(f"    legacy getter     = {info['parent_getter_val']:.3f}")
    print()
    print(f"  Subclass cipher context (F_ce4d8ce187 @+0x3568):")
    print(f"    ASC engaged @0x3552 = {info['asc_engaged']}")
    print(f"    ciphertext  @0x3568 = 0x{info['sub_cipher']:08X}")
    print(f"    cover       @0x356C = 0x{info['sub_cover']:08X}")
    print(f"    mirror_ptr  @0x3570 = 0x{info['sub_mirror_ptr']:016X}"
          f"{'  (== actor+0xA40)' if info['sub_mirror_ptr'] == actor + 0xA40 else ''}")
    print(f"    seed        @0x3578 = 0x{info['sub_seed']:08X}")
    print(f"    slot_idx    @0x357C = {info['sub_slot_idx']}")
    print(f"    enc_flag    @0x357D = {info['sub_enc']}")
    print(f"    decoded HP          = 0x{info['sub_hp_u32']:08X} = {info['sub_hp']:.3f} f32")
    print(f"    primary getter      = {info['sub_getter_val']:.3f}")
    print()
    print(f"  DBNO_HEALTH     @0x19A0 = {info['dbno']:.3f}  (groggy pool)")
    print(f"  DBNO_HEALTH_MAX @0x1830 = {info['dbno_max']:.3f}  (groggy max)")


def action_monitor(
    probe: LiveProbe,
    actor: int,
    interval: float,
    lo: int,
    hi: int,
    changes_only: bool,
) -> None:
    """Poll one actor at ~1/`interval` Hz and print every float in [lo, hi).

    Use this to identify which offset holds live current HP: keep the actor
    in view in-game, take damage, watch which value drops.

    - `changes_only=True` prints only fields that changed since the last tick.
    - Highlighted rules:
        * Values in (0, 200] are almost certainly current-HP candidates.
        * Values of exactly 100.0 are max-HP mirrors (stable across ticks).
    """
    print(
        f"monitoring actor 0x{actor:016X} range 0x{lo:X}..0x{hi:X} "
        f"every {interval:.2f}s. Ctrl+C to stop."
    )
    prev: dict[int, tuple[int, float]] = {}
    span = hi - lo
    while True:
        try:
            block = probe.driver.read(actor, span)
        except RuntimeError as exc:
            print(f"  read failed: {exc}")
            return
        vt = struct.unpack_from("<Q", block, 0)[0] if lo == 0 else 0
        if lo == 0 and (vt < probe.module_base
                        or vt >= probe.module_base + probe.image_size):
            print(f"  actor vtable 0x{vt:016X} is invalid — the actor was freed. exiting.")
            return

        header = f"[{time.strftime('%H:%M:%S')}]"
        rows = []
        for off in range(0, span, 4):
            (u32,) = struct.unpack_from("<I", block, off)
            (f,)   = struct.unpack_from("<f", block, off)
            addr = lo + off
            key = addr
            was = prev.get(key)
            prev[key] = (u32, f)
            if changes_only and was is not None and was[0] == u32:
                continue
            # Skip fields that don't look like plausible floats.
            if f != f:
                continue
            if u32 == 0:
                # Only show zeros the first time OR when they just became zero.
                if changes_only and was is not None:
                    if was[0] == 0:
                        continue
                elif changes_only:
                    continue
            # Skip pointer-shaped high 32 bits (image-base signatures).
            if u32 == 0x00007FF7:
                continue
            marker = ""
            if 0.0 < f <= 200.0:
                marker = " <- HP candidate"
            elif abs(f) > 1e6:
                marker = " (huge)"
            change = ""
            if was is not None and was[0] != u32:
                change = f"  changed from {was[1]:.3f} (0x{was[0]:08X})"
            rows.append(f"  +0x{addr:04X}: 0x{u32:08X} = {f:12.3f}{marker}{change}")
        if rows:
            print(header)
            for r in rows:
                print(r)
        try:
            time.sleep(interval)
        except KeyboardInterrupt:
            print("\ninterrupted.")
            return


def action_decode(cipher_hex: str, seed_hex: str) -> None:
    """Offline verifier: XOR `cipher_hex` (8 hex chars) with the S-box at `seed_hex`."""
    cipher = bytes.fromhex(cipher_hex.replace(" ", ""))
    if len(cipher) != 4:
        raise SystemExit(f"cipher must be 4 bytes (8 hex chars), got {len(cipher)} bytes")
    seed = int(seed_hex, 16) if not seed_hex.startswith("0x") else int(seed_hex, 16)
    hp_f, hp_u = decode_slot(cipher, seed)
    print(f"cipher    = {cipher.hex(' ').upper()}")
    print(f"seed      = 0x{seed:08X}  (starts at S-box byte {seed & 0x3F})")
    tap = " ".join(f"{HEALTH_SBOX[(seed + i) & 0x3F]:02X}" for i in range(4))
    print(f"sbox tap  = {tap}")
    print(f"decoded   = 0x{hp_u:08X}  ({hp_f:.6f} f32)")


# --- CLI entry point -------------------------------------------------------


def main() -> None:
    parser = argparse.ArgumentParser(
        formatter_class=argparse.RawDescriptionHelpFormatter,
        description=__doc__,
    )
    parser.add_argument("--process", default="TslGame.exe",
                        help="target process name (default: TslGame.exe)")
    parser.add_argument("--no-names", action="store_true",
                        help="skip NamePool init and class-name resolution")
    parser.add_argument("--verbose", "-v", action="store_true",
                        help="print raw slot bytes and decoded uint32 per actor")

    group = parser.add_mutually_exclusive_group(required=True)
    group.add_argument("--scan", action="store_true",
                       help="one-shot scan of every actor's health")
    group.add_argument("--watch", action="store_true",
                       help="poll continuously")
    group.add_argument("--dump", metavar="ADDR",
                       help="dump one actor's full health block (hex address)")
    group.add_argument("--monitor", metavar="ADDR",
                       help="poll ONE actor and print every changing float in "
                            "the health-region offset range; keep the actor "
                            "in view in-game and take damage to identify the "
                            "current-HP offset")
    group.add_argument("--decode", nargs=2, metavar=("CIPHER_HEX", "SEED_HEX"),
                       help="offline S-box XOR verifier")
    parser.add_argument("--interval", type=float, default=1.0,
                        help="watch/monitor mode: seconds between polls (default 1.0)")
    parser.add_argument("--range", nargs=2, metavar=("LO", "HI"), default=("0x0", "0x2000"),
                        help="monitor mode: hex offset range to sweep (default 0x0..0x2000)")
    parser.add_argument("--all", action="store_true",
                        help="monitor mode: print every field each tick (not "
                             "just changes)")

    args = parser.parse_args()

    # Offline mode doesn't need a live attach.
    if args.decode:
        action_decode(args.decode[0], args.decode[1])
        return

    probe = LiveProbe(args.process, want_names=not args.no_names)
    try:
        if args.scan:
            action_scan(probe, verbose=args.verbose)
        elif args.watch:
            action_watch(probe, interval=args.interval, verbose=args.verbose)
        elif args.dump:
            actor = int(args.dump, 16) if args.dump.startswith("0x") else int(args.dump, 16)
            action_dump(probe, actor)
        elif args.monitor:
            actor = int(args.monitor, 16) if args.monitor.startswith("0x") else int(args.monitor, 16)
            lo = int(args.range[0], 16)
            hi = int(args.range[1], 16)
            if lo & 3 or hi & 3 or hi <= lo:
                raise SystemExit(f"--range LO HI must be 4-byte aligned and HI > LO")
            action_monitor(probe, actor, args.interval, lo, hi, changes_only=not args.all)
    finally:
        probe.close()


if __name__ == "__main__":
    main()
