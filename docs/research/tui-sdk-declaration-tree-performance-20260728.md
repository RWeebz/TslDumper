# SDK Declaration Tree TUI performance research

**Date:** 2026-07-28

**Status:** Research only. No production source, test, manifest, ADR, domain policy, or generated artifact was changed.

**Scope:** Explain why opening, expanding, and searching the SDK Declaration Tree can appear to hang on `output-selected-process-20260727-225645-skip-data`; assess declaration-kind filtering; and identify safe performance seams for loading, indexing, projection, search, rendering, caching, and regression measurement.

## Conclusion

The main hang is not Ratatui drawing terminal cells, and it is not primarily JSON deserialization. It is the synchronous construction of an enormous eager browser projection combined with repeated linear relationship lookup.

For the examined 60,269,075-byte SDK index, a release-mode noninteractive `SdkSnapshot::load`/verification measurement took **3.347 seconds**. That startup cost is real and the loader currently parses the same bytes twice—first into `serde_json::Value`, then into `SdkSnapshot`—before re-normalizing property types and verifying the snapshot ([loader](../../src/sdk_snapshot.rs#L3100)). However, one initial collapsed `rebuild_browser` constructs **781,446 temporary child rows** and performs **438,875 complete scans** of a 35,224-entry relationship vector, implying **15,458,933,000 relationship-entry visits**. The rebuild runs synchronously on the TUI thread and is repeated while typing search input ([projection](../../src/tui.rs#L377), [search handler](../../src/tui.rs#L1987)).

The robust order of work is therefore:

1. Build non-authoritative in-memory indexes for aggregate identity, immediate super, and relationships by `(source, kind)`.
2. Replace eager `Vec<BrowserTreeRow>` reconstruction with a stable-identity, lazy/range projection that formats only the viewport and does not enumerate descendants of collapsed nodes.
3. Make search operate over precomputed declaration documents or postings, debounce query application, and show matched declarations without automatically expanding every descendant of every matching aggregate.
4. Add an optional **Declaration Kind Filter** such as `--kind struct --kind enum`, applied before projection. Keep it optional rather than making it necessary for usable default performance.
5. Parse the durable JSON into a typed/wire model once. Consider a disposable derived cache only after the projection/index work is benchmarked.

This ordering matters: eliminating the measured 3.347-second JSON load would still leave the multi-billion-entry rebuild on every relevant interaction.

## Evidence from the examined artifact

The counts below were derived read-only from the captured [SDK index](../../output-selected-process-20260727-225645-skip-data/sdk-index.json). “Projected” counts include declarations repeated through each aggregate's inheritance sections, matching `SdkSnapshot::declaration_sections` ([implementation](../../src/sdk_snapshot.rs#L2815)).

| Item | Count |
|---|---:|
| File size | 60,269,075 bytes (60.27 MB; 57.48 MiB) |
| Packages | 857 |
| Classes | 6,467 |
| Structs | 3,658 |
| Aggregate declarations | 10,125 |
| Enums | 1,411 |
| Enum values | 9,572 |
| Direct properties | 51,666 |
| Direct functions | 14,974 |
| SDK Declaration Relationships | 35,224 |
| Inheritance declaration sections | 34,368 |
| Projected properties | 322,321 |
| Projected functions | 394,382 |
| Maximum captured inheritance depth | 12 |

The 35,224 relationships are exactly 10,125 `extends`, 10,125 `implements`, and 14,974 `overrides` records. The temporary child-row count follows directly from the current projection:

```text
3 * 10,125 aggregate rows  (metaclass + extends + implements)
  + 34,368 declaration-section rows
  + 322,321 projected property rows
  + 394,382 projected function rows
= 781,446 temporary child rows
```

At initial load all packages are collapsed, so only package rows survive into the displayed `browser_rows`; nevertheless, `rebuild_browser` first constructs and stores every aggregate's complete `children` vector inside `by_package`, then discards those children when it encounters each collapsed package ([projection](../../src/tui.rs#L377)). This is why a visually tiny collapsed tree can have a huge construction cost.

The relationship work is similarly derivable from the source. `relationships` filters and collects by scanning the entire relationship vector ([lookup](../../src/sdk_snapshot.rs#L2841)). `rebuild_browser` scans it once per aggregate for `extends`/`implements`, `declaration_sections` resolves a super for every projected section, and every projected function resolves its override relationship. Thus:

```text
10,125 aggregate scans
  + 34,368 immediate-super scans
  + 394,382 function-override scans
= 438,875 full scans

438,875 * 35,224 relationships = 15,458,933,000 entry visits
```

These are deterministic work counts from this artifact and implementation, not wall-clock timings. Allocation, string construction, sorting, canonical display lookup, and aggregate lookup add further work.

## Where the time is spent

### 1. Loading is wasteful but bounded

`SdkSnapshot::load` reads the complete file, parses it into a generic `Value` to inspect `schema_version` and `authority_model`, parses the same bytes again into `SdkSnapshot`, re-normalizes all property types, and calls full verification ([load](../../src/sdk_snapshot.rs#L3100), [normalization](../../src/sdk_snapshot.rs#L2763), [verification](../../src/sdk_snapshot.rs#L3164)). The first generic tree remains live until after the typed parse in the current function scope, increasing peak memory as well as CPU work.

**Evidence:** the exact release measurement for the examined index was 3.347 seconds for load and verification.

**Inference:** one typed parse should reduce parse work and peak memory, but the gain must be measured independently from filesystem cache state, normalization, and verification. `serde_json::from_reader` can avoid retaining the input byte buffer, but Serde JSON's own documentation warns that it is usually slower than reading the file and using `from_slice`; it also says callers should add `BufReader` because Serde JSON does not buffer the stream ([official `from_reader` documentation](https://docs.rs/serde_json/latest/serde_json/fn.from_reader.html)). Therefore “streaming” should not be assumed faster. Benchmark typed `from_slice` once against `BufReader`/`from_reader` and record both time and peak memory.

A one-pass implementation can deserialize a wire model with optional/versioned fields, issue the existing specific legacy-schema diagnostics during conversion, then construct and verify `SdkSnapshot`. This keeps JSON the durable SDK index and avoids promoting old schemas. A custom deserializer is another option, but is more complex and should not be the first performance change.

### 2. Projection dominates the perceived hang

`TuiState::new_with_presentation` calls `rebuild_browser` before the first frame is drawn ([state](../../src/tui.rs#L205), [projection](../../src/tui.rs#L377)). The method constructs inherited properties and functions for all 10,125 aggregates regardless of collapsed package state. Each `BrowserNode` owns cloned strings, identities, functions, relationships, and ancestor chains ([row model](../../src/tui.rs#L121)), so “781,446 rows” understates allocation volume.

The event loop is single-threaded: it draws, blocks in `event::read`, then handles the event synchronously ([event loop](../../src/tui.rs#L2206)). While `rebuild_browser` runs, there is no draw or input handling, which presents as a frozen terminal.

### 3. Rendering is already viewport-sliced

`draw_browser` applies `.skip(browser_top).take(capacity)` before it formats and collects Ratatui `ListItem`s ([renderer](../../src/tui.rs#L2410)). Consequently terminal rendering is proportional to the pane height once `browser_rows` exists. Ratatui supports stateful scrolling through `ListState`, but changing widgets alone cannot remove upstream eager construction ([official Ratatui `List` documentation](https://docs.rs/ratatui/0.29.0/ratatui/widgets/struct.List.html)).

**Conclusion from evidence:** optimize the SDK-to-browser projection first. Replacing `List` or tuning terminal draw calls is not supported as the primary fix.

### 4. Search multiplies the same work

Every search character and Backspace copies the buffer and calls `rebuild_browser` immediately ([handler](../../src/tui.rs#L1987)). For every aggregate, `browser_aggregate_matches` concatenates aggregate text plus every child's newly generated searchable text, lowercases it, and applies substring matching ([aggregate search](../../src/tui.rs#L2690), [child search](../../src/tui.rs#L2714)). A function document always contains `flags:0x...`; therefore the broad query `flag` matches every function document. On this artifact it retains the entire class projection—about **743,942 child rows**—rather than narrowing the tree.

Search also forces packages, aggregates, and declaration sections open whenever the query is nonempty. A broad match therefore turns search into “expand all matching subtrees,” which is hostile to both responsiveness and usability.

## Recommended design

### A. Build a detached navigation index once

After the authoritative JSON is typed, normalized, and verified, build an internal `SdkNavigationIndex` that stores compact declaration IDs and borrowed/index references rather than cloned declaration records:

- `AggregateIdentity -> AggregateId`;
- `(DeclarationId, RelationshipKind) -> range/list of relationship IDs`;
- `AggregateId -> immediate super AggregateId` when exactly resolved;
- package/kind/sort-order lists of aggregate IDs;
- function/property IDs and precomputed parent/owner links;
- optionally, precomputed inheritance chains as ID ranges.

This is derived navigation state, not SDK authority. The persisted relationship records remain the evidence. Standard `HashMap` lookup is expected amortized O(1), while `BTreeMap` lookup is O(log n); Rust's official collections documentation gives those costs ([standard collection performance](https://doc.rust-lang.org/std/collections/index.html#performance)). A sorted vector plus binary search/ranges may use less memory and preserve deterministic order. Benchmark both rather than assuming a hash table is best.

With adjacency lookup, the relationship work changes from roughly `O(relationship lookups * all relationships)` to `O(all relationships)` index construction plus `O(matches)` retrieval. For this sample, that removes the 15.46-billion-entry hot path.

### B. Expose a lazy/range browser projection

Make the TUI consume a small interface rather than an owned global row vector, for example:

```text
row_count(view_state) -> usize
rows(view_state, visible_range) -> Iterator<BrowserRowRef>
row_key(rank) -> StableBrowserIdentity
rank_of(stable_identity) -> Option<usize>
```

The implementation should:

- enumerate only packages at a fully collapsed root;
- enumerate aggregates only for expanded packages;
- enumerate declaration sections and members only for expanded aggregates;
- seek to `browser_top` using cached subtree row counts, then generate at most the viewport plus a small overscan;
- format strings and clone evidence only for rows that will be rendered or inspected;
- anchor selection to stable declaration identity, not a transient numeric row index.

This makes collapsed startup proportional to package/index construction rather than inherited declaration count. Rust iterators expose `skip` and `take` for range consumption ([official `Iterator` API](https://doc.rust-lang.org/stable/std/iter/trait.Iterator.html)), but merely changing `Vec` to an iterator is insufficient if reaching the requested offset still walks and constructs every prior subtree. Cached subtree counts or an explicit rank/select tree are the important seam.

As a smaller intermediate step, an expansion-aware flattened `Vec<RowKey>` would already avoid owning full `BrowserNode` clones and avoid collapsed descendants. True viewport/range projection is preferable for “expand many” and broad search cases.

### C. Separate search results from tree expansion

Preserve the current canonical/raw/fielded search vocabulary, but precompute normalized search documents or structured fields once. A practical progression is:

1. Cache one lowercase search document per declaration and aggregate.
2. Parse structured tokens such as `package:`, `owner:`, `property:`, `type:`, and a new `kind:` into candidate-set intersections.
3. Scan only those candidates for residual substring terms.
4. If measurement still requires it, add an inverted token/trigram index using compact sorted posting lists.

An exact token index changes current substring semantics, so that change requires an explicit product decision and compatibility tests. Precomputed documents plus structured candidate narrowing are safer first steps.

Search results should contain matching declaration rows and enough ancestor context to navigate, not every descendant of a matching aggregate. Selecting a hit can reveal/open its exact tree path. This turns `flag` into a bounded result list rather than a 743,942-row class expansion.

Debounce expensive query application while updating the input buffer immediately. The current blocking `event::read` loop can use `crossterm::event::poll(timeout)` to wake when the debounce deadline expires; Crossterm documents that `poll` waits up to a timeout and that `Ok(true)` guarantees a following `read` will not block ([official Crossterm 0.28 API](https://docs.rs/crossterm/0.28.1/crossterm/event/fn.poll.html)). A proposed 75–150 ms idle window is a UX hypothesis, not a measured repository requirement. Test it with a fake clock. If indexed search remains slow, compute it on a worker using generation IDs and discard stale results; do not begin with threading as a substitute for fixing the algorithm.

### D. Add a Declaration Kind Filter, but do not rely on it

A kind filter is valuable for the stated struct/enum-heavy workflow, provided it is applied before projection. On this sample:

- class starts account for 743,942 temporary child rows;
- struct starts account for only 37,504 temporary child rows;
- the index contains 1,411 enums and 9,572 enum values.

A struct-only scope would therefore remove about 95.2% of the current eager child-row work. That is a meaningful operator control, not a substitute for lazy projection.

Use a precise interface such as repeatable `--kind class --kind struct --kind enum` or search token `kind:struct`. Avoid naming the option `--flag`: `flag` already appears in every function's searchable `flags:0x...` field and is semantically ambiguous.

Enums require real implementation work. `SdkSnapshot::aggregates` currently returns only classes and structs ([aggregate iterator](../../src/sdk_snapshot.rs#L2780)), and `BrowserNode` has no enum/value variant ([browser model](../../src/tui.rs#L121)). A CLI option that accepts `enum` without adding enum projection would be misleading. The filter should scope the presentation, never delete declarations or relationships from the verified SDK index. Default unfiltered browsing should remain responsive after the lazy/indexed work.

### E. Treat any on-disk cache as disposable

JSON should remain the durable, reviewable SDK index. An optional navigation cache can store compact IDs, relationship ranges, inheritance links, sort keys, and search documents/postings. It must be keyed by at least:

- a cryptographic digest of the complete SDK-index bytes;
- SDK schema version;
- navigation/search cache schema version;
- canonical display-overlay identity when canonical names enter sort/search documents;
- implementation/build version if layout is not explicitly stable.

The safe load sequence is `read JSON -> typed deserialize -> normalize -> verify -> accept matching cache or rebuild it`. Cache corruption, absence, or version mismatch must fall back to the verified JSON. The cache must never bypass schema/authority checks, become evidence, or contain ephemeral live addresses.

No binary-cache crate is recommended by this note. First measure the indexed lazy projection; the known JSON load is seconds, while the current projection performs billions of visits. If a disk cache is still justified, benchmark encodings and peak memory with representative current-schema and pinned indexes before adding a dependency.

## Complexity and memory tradeoffs

| Design | Time behavior | Memory behavior | Main risk |
|---|---|---|---|
| Current eager rows + linear relationships | Rebuild approaches `O(projected declarations * relationships)` | Hundreds of thousands of owned/cloned rows, strings, chains | Multi-second/minute hangs and input starvation |
| Hash adjacency + eager row keys | `O(R)` index build; near `O(visible logical rows)` rebuild | Hash-table overhead plus compact row keys | Still large if search expands all matches |
| Sorted relationship ranges + lazy viewport | `O(R log R)` once or `O(R)` if capture order is grouped; range lookup `O(log R)` | Lower overhead, deterministic compact arrays | More rank/subtree bookkeeping |
| Cached lowercase documents | Query `O(candidate text)` without rebuilding strings | Duplicates searchable text | Memory growth with long diagnostics/chains |
| Inverted postings | Fast candidate intersection | Potentially large token/trigram postings | Search-semantics and cache-version complexity |
| Disposable disk cache | Faster repeat startup | Extra disk and cache invalidation surface | Accidentally treating cache as authority |

Prefer numeric IDs and ranges into canonical vectors over cloning `SdkDeclarationRelationship`, `SdkFunction`, selector strings, and ancestor chains. Record allocation counts or peak resident memory alongside elapsed time; latency improvements that double persistent memory may be unacceptable on the same large artifact.

## Test and benchmark seams

Extract pure modules before optimizing so correctness can be compared against the current small-fixture behavior:

- `SdkNavigationIndex::build(&SdkSnapshot)`;
- `BrowserProjection::rows(view_state, range)` and stable `BrowserRowKey`;
- `SearchIndex::query(parsed_query, kind_scope)`;
- a cache codec/invalidation adapter outside `SdkSnapshot` authority.

Required behavioral tests:

1. On existing small fixtures, lazy projection produces the same declaration order, canonical/raw labels, exact relationship outcomes, navigation targets, and sort behavior as the eager reference.
2. A collapsed root does not visit or allocate property/function rows; instrumented work is bounded by packages and index construction.
3. Relationship lookup returns byte-for-byte/equality-equivalent records while performing no full-vector scan after index construction.
4. Expansion, collapse, sort, search, and relationship navigation preserve selection by stable identity.
5. Search retains the existing fielded-token semantics; `flag` does not materialize unrelated descendants.
6. Kind scope is applied before projection; enum scope either renders enums/values correctly or is rejected until supported.
7. Debounce uses a fake clock and applies only the latest pending query.
8. Missing, corrupt, stale, wrong-overlay, and wrong-schema caches rebuild from verified JSON and never alter authority failures.

Add release benchmarks over both a checked-in synthetic fixture and the operator's local large artifact. Keep these stages separate so improvements are attributable:

- read bytes;
- typed JSON deserialize;
- normalize;
- verify;
- build navigation/search indexes;
- collapsed projection;
- one package expansion;
- one deep aggregate expansion;
- broad `flag` query and a selective fielded query;
- random viewport/rank access and row formatting.

Track elapsed time, rows/records visited, relationships scanned, allocations/peak memory where available, and output cardinality. The work counters are important CI invariants even when wall-clock gates are noisy. Criterion.rs is an appropriate optional dev benchmark harness because its official documentation describes statistical run-to-run comparison and regression detection ([Criterion.rs documentation](https://bheisler.github.io/criterion.rs/book/)); its own FAQ cautions that virtualized CI timing is noisy, so CI should emphasize deterministic work bounds and treat wall-clock trends carefully ([Criterion.rs CI guidance](https://bheisler.github.io/criterion.rs/book/faq.html#how-should-i-run-criterionrs-benchmarks-in-a-ci-pipeline)).

Proposed acceptance invariants, to validate rather than hard-code as universal timing numbers:

- collapsed projection visits no declaration descendants;
- post-build relationship retrieval performs zero complete relationship-vector scans;
- viewport formatting is bounded by pane capacity plus fixed overscan;
- one keypress never causes one full SDK-tree rebuild;
- default unfiltered mode remains usable; kind filtering is an optimization and workflow preference, not a correctness prerequisite.

## Decision summary

The highest-value design is an indexed, lazy SDK Declaration Tree with search presented as bounded hits. Add `--kind`/`kind:` because it materially benefits struct/enum work, but implement it as an early presentation scope and add genuine enum rows. Clean up double JSON parsing in parallel or immediately afterward; retain JSON as the authoritative handoff and defer any disk cache until benchmarks show repeat-startup load is still material.

The evidence does not support blaming Serde or Ratatui as the principal cause. Serde contributes a measurable startup cost; Ratatui receives only viewport-sized items. The multi-billion relationship traversal and hundreds of thousands of temporary owned rows are the dominant architectural defects exposed by this sample.
