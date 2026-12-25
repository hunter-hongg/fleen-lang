# Fleen 0.1.0 · Feature Completion (codename pending)

The feature-completion release: four boards — tuples, mutable map write +
`std.map.entries`, string escapes + `std.str` intrinsics, and channel `close`
+ `select`. Bytecode **v10** by the **generalized** content-driven rule: a
module is v10 iff its MIR contains at least one of the eight v10 opcodes
(`MapSet` 0xA6 / `MapSetGlobal` 0xAB / `TupleNew` 0xA7 / `TupleGet` 0xA8 /
`TupleIs` 0xA9 / `TuplePayload` 0xAA / `ChanClose` 0xCF / `Select` 0xD0);
every other module stays at its 0.0.11 version and is byte-identical.
`FieldTypeTag::Tuple = 14`; no new table.

Decisions: `docs/0.1.0/PLAN.md` (D1–D36, plus post-plan D33–D36). Tickets:
`docs/0.1.0/TICKETS.md` (59 cards). Declared breaking set: **`select` becomes
a reserved word** and **`\0` `\b` `\f` `\uXXXX` become valid escapes**.

**Version semantics**: 0.1.0 is **not** a semver stability promise — 1.0.0
is. The items needing generics / traits / closures move to 0.1.1
(`docs/0.1.0/PLAN.md §0.1` / `§0.2`).

**Publication status (E-T09 / R-T01)**: implementation and docs are complete
and the version is bumped to 0.1.0 across `Cargo.toml`, `std/VERSION`,
`CHANGELOG.md`, `release/0.1.0/` and `lang_docs/0.1.0/`. Codename, emoji,
the `v0.1.0` tag and the six target archives are settled at the release gate
(`docs/0.1.0/TICKETS.md` R-T01); `artifact_count` is `0` until those archives
are built.

## Highlights

- **Tuples (board A, D1–D12)** — `(e₁, …, eₙ)` literals, `(T₁, …, Tₙ)`
  types, positional field access `t.i`, tuple patterns in `choose`, and
  destructuring binding `(a, b) = expr;`. `is_copy` is the conjunction of
  elements; `==` and `as string` are rejected; tuples are rejected as map
  keys and accepted as map values iff all-Copy.
- **Mutable map write + iteration (board B, D13–D17)** — `m[k] = v`
  statement-only in-place upsert on a place (local or global), plus
  `std.map.entries(m) -> [(K, V)]` for `for (k, v)` in insertion order.
- **String escapes + intrinsics (board C, D18–D25)** — `\0` `\b` `\f`
  `\uXXXX` (no surrogates; `\xHH` dropped), plus `std.str.substring` /
  `slice` / `chars` as zero-opcode intrinsics.
- **Channel `close` + `select` (board D, D26–D32)** — `std.concurrent.close`
  is idempotent and wakes parked receivers/select waiters; `send` after close
  raises `SendOnClosedChannel`; `recv` drains residuals then yields `unit`
  EOF on a `channel<unit>` (or `RecvOnClosedChannelTypeMismatch` otherwise).
  `select { when ch { … } [otherwise { … }] }` returns the ready arm's `int`
  tag (`-1` for `otherwise`) and suspends when no arm is ready and there is
  no `otherwise`.
