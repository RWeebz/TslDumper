# First-milestone live acceptance procedure

**Status:** Required operational procedure. A passing replay is necessary but
does not substitute for this fresh current-build run.

## Preconditions

- Start from a clean, reviewed Pattern Catalog for the attached module. It
  must contain only closed AOB/decoder policy and no resolved addresses, RVAs,
  offsets, keys, fallback values, or executable expressions.
- Choose a gameplay state with a loaded World, Level, actors, a local player,
  a controller, and observable movement. The first-milestone profile requires
  World ownership, actor, transform, and velocity results.
- Preserve the module identity and catalog used for the run alongside the
  artifacts. Do not promote an older SDK index or generated file as current.

## Procedure

1. Run the deterministic offline gate from the repository root:

   ```powershell
   cargo test --all-targets --offline
   ```

2. Run one capture invocation with the reviewed catalog:

   ```powershell
   cargo run -- run --pattern-catalog <reviewed-catalog.yaml> --output <new-output-directory>
   ```

   Select the configured memory transport explicitly when it is not the
   process transport. Do not retry the command with a catalog-order or
   historical-value change to resolve an ambiguity.

3. Verify that the generated SDK index has the current schema, one accepted
   record for every first-milestone bootstrap/runtime requirement, complete
   typed paths, and no ephemeral live addresses. `BoneArray` and
   `TrajectoryGravityZ` may appear only as typed deferred omissions when
   requested. `OBJECT_ID_2` must not be emitted.

4. Verify terminal accounting: one complete GNames walk and one complete
   GObjects walk occurred, every reported entry has an outcome, and no later
   full-registry access was required to render declarations or artifacts.

5. Run detached generation from that index and preserve both the Rust output
   and its provenance JSON. Confirm `OBJECT_ID`, `DecryptNameIndex`, and
   `DecryptNameNumber` each trace to the accepted UObject-layout evidence.

## Failure handling

Any missing, ambiguous, unsupported, or read-failed required stage is a
non-acceptance result. Preserve prior artifacts as historical data, record the
terminal diagnostics, and obtain new current-invocation evidence; do not add a
fallback value, static layout, or manual tie-breaker.
