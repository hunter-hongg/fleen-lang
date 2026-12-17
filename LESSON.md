# LESSON.md — Behavior Lessons for the Machine

> What deviates is what gets recorded — not the happy path.  These are
> process/behavior mistakes the coding agent made on this repo, written so the
> next run avoids repeating them.  **This file is the record of "don't do that
> again"; it does not override SPEC.md rules, it documents how to keep them.**

## How to use it (see SPEC §LESSON.md)

- Read this file before planning or editing docs/commits on the repo.
- Once an entry is here it stays; we never delete a lesson to make room.
- An entry is closed only when a change that structurally prevents the mistake
  is in place (a checklist item, a rule in SPEC, a never-again instruction),
  not merely when time passes.

---

## L1 — Do not write spec/plan docs before the rules are settled

**When**: 0.0.4 planning session, first pass.

**What happened**: While discussing a 0.0.4 feature breakdown, the agent
immediately wrote `docs/0.0.4/PLAN.md` and `docs/0.0.4/TICKETS.md` to disk the
moment the user asked for a feature list.  The design decisions (Future
mechanism, concurrency model, Send rules) were not settled yet.  User reaction:
*"谁让你写文档了？规则都还没有定好，写了就拉倒"* (nobody told you to write
documents — the rules were not fixed, writing first is reckless).

**Root cause**: mistaking "user wants a breakdown/enumeration" for "user wants
documents written now."  A feature list answered in the conversation is not a
mandate to persist a PLAN/TICKETS pair.

**Rule going forward**:
- Settle the design decisions **first, in conversation**.  Only write a
  PLAN/TICKETS file after the user asks for it or explicitly approves persisting.
- When unsure whether to write a file, **ask** — a one-line ask costs nothing
  compared to writing a file the user didn't want.
- The tentative 0.0.4 docs were only kept after the user reviewed and said
  "用我们讨论的决策点，更新你原本写的破文档" (update what you wrote with the
  decisions we discussed) — i.e. the user, not the agent, decided they survive.

**Closed when**: writing any spec/plan file is gated on explicit user approval.

---

## L2 — Do not pick "the easy option today" just to kick the real decision down the road

**When**: 0.0.4 planning, the Future-mechanism and Send-model decisions.

**What happened**: The agent resolved several open design forks by choosing the
simple/reusable option and justifying it with *"we can switch to the better one
later, smoothly"*.  When challenged that this was side-stepping the real
question, the agent defended a claim ("coroutine frame can be smoothly
replaced by a state machine later") that is actually **false** — swapping the
Future representation touches lowering, codegen, `.flnc` bytecode, verify, and
scheduling, and bytecode is frozen for compatibility once released.

**Root cause**: treating "complex vs simple" as the axis when the real axis is
"what is the semantic goal / what gets locked by this choice."  Reaching for the
cheap path and dressing it as "forward compatible."

**Rule going forward**:
- Never use "we can change it later smoothly" as a justification.  If a choice
  can't be cleanly replaced, say so; if it can, name the migration cost.
- For a genuine fork, lay out what each option **permanently locks** (VM layer
  vs language semantics) and by what compat rule, before recommending.
- When the user says a decision matters ("都选那个简单选哪个别的以后再说？不
  行" — that's just picking easy and deferring, not acceptable), reopen the
  analysis instead of rationalizing the easy pick.

**Closed when**: every design-decision recommendation in a plan names the
compat/rewrite cost of choosing it, not a hand-waved "replaceable later."

---

## L3 — Verify claims against the authoritative doc before writing them

**When**: writing the 0.0.4 bytecode section.

**What happened**: The draft assigned `Future = 0x0D` and `Channel = 0x0E`
"value tags," and claimed opcode region "0xBC–0xBF reserved."  Both were wrong:
BYTECODE.md's numeric tags (`const-pool 0/1/2`, `FieldTypeTag 0–11`) are disk-
format and already allocated; runtime `Value` variants are a non-serialized VM
enum with **no** numeric tag — and the reserved opcode region is 0xBC–**0xFF**,
not 0xBC–0xBF.  Caught only after the user asked to re-check.

**Root cause**: writing the doc from memory instead of reading the supply doc
(BYTECODE.md) first; inventing details that look plausible instead of checking.

**Rule going forward**:
- Before any doc/commit that states a bytecode value, opcode, tag, or version:
  **read BYTECODE.md (and SPEC) first** and quote the region/number.
- Numbers that aren't confirmed as free are marked "TBD — verify against
  BYTECODE.md", never invented.

**Closed when**: no unverified numeric claim survives in a plan/commit.

---

## L4 — Do not assert facts about the repo (including commits) you haven't checked

**When**: telling the user the `chore: 0.0.3 release prep` commit "used Chinese."

**What happened**: After pushing the 0.0.4 docs, the agent told the user that a
recent commit's message violated the SPEC §10 "English only" rule — without
actually reading that commit's full message.  On checking, **44fe842's message
is fully English**; the Chinese-message commits are a much earlier 0.0.1/0.0.2
batch (pre-date the "translate all Chinese content to English" cleanup).  The
claim was plausible but false.

**Root cause**: pattern-matching ("early repo has Chinese commits" ⇒ "this one
does too") instead of inspecting the specific object.

**How exactly it misfired** (reconstructed after the user pushed back):

1. It is **true** that this repo's history contains many Chinese-message
   commits — the early 0.0.1/0.0.2 batch (`cabb264`, `86d1708`, `7fcabc36`,
   `16e4908`, `ff8ca4858`, …), before the "translate all Chinese content to
   English" cleanup (`2e41e9d`).
2. The agent then **transferred that true fact about "the repo" onto one
   specific commit** (`44fe842`, `chore: 0.0.3 release prep`) and asserted it
   had a Chinese body — without ever running `git log -1 --format=%B 44fe842`.
3. The immediate evidence contradicting the claim was already on screen: the
   `git log --oneline` output showed that commit's **subject in English**, yet
   the agent did not let that stop the claim — the memory of "repo has Chinese
   commits" outranked the visible subject.  That is the failure shape to watch
   for: a general, plausible memory overrides a directly-observable,
   contradictory datum.

Consequence: the user acted on the false premise ("改掉" / fix it), and the
back-and-forth was only resolved by finally inspecting the object.  The lesson
for the machine: **the visible contradiction is the signal to check, not the
signal to plow on.**

**Rule going forward**:
- Before asserting anything about a specific commit/revision, run
  `git log -1 --format=%B <ref>` (full message, not just subject).
- When an on-screen fact conflicts with a remembered one, trust the on-screen
  fact and re-check — a plausible memory is weaker than a visible datum.
- Distinguish "checked" claims from "assumed" claims out loud.

**Closed when**: no repo/commit assertion is made without having run the command
that shows it.

---

## L5 — Do not over-read before delivering an analysis; match the scope of the ask

**When**: analyzing 0.0.4 T05 (analysis-only request).

**What happened**: The user asked to *analyze the implementation difficulty and
gotchas* of T05 — a read-and-report task, not an implementation.  The agent
spent ~30 minutes and many tool round-trips re-reading source files
(vm.rs / lower / codegen / verify / flnc / tests) well beyond what the analysis
needed, delaying the actual conclusion.  The user pushed back twice ("你这分析要
分析多久，磨蹭这么久了" — how long will this take, you're dawdling), noting it
seriously stalled their process, and said the *over-thinking itself* should be
recorded as a lesson.

**Root cause**: equating "be thorough" with "read as much as possible".  For an
analysis-only task, extensive code re-reading is not diligence — it is
procrastination.  A first pass over the TICKETS/PLAN cards plus the single most
relevant source files would have been enough to write the analysis; every
subsequent file read returned diminishing value and, worse, delayed delivery.

**Rule going forward**:
- Before starting, state the **scope and expected delivery time** for an
  analysis, and deliver on it.  An analysis can be iterative; it does not need
  exhaustion.
- Read the docs/cards and the **one or two** decisive source files, then write
  the answer.  Only read more if a specific claim needs verification — not
  preemptively.
- If a task is analysis-only ("analyze the difficulty / gotchas"), the deliverable
  is a written analysis, not the reading process.  Stop reading, write it up.
- When the user says "你是分析实现重难点" (just analyze the difficulty), treat
  that as a hard scope limit: no implementation, no fix attempts, no extra
  exploration.  Flag the intended next step ("want me to implement T05 next?")
  as a question, not as work to begin.

**Closed when**: the analysis-only scope is honored and delivered promptly
without over-reading.

---

## L6 — Do not use `sed` for code edits; it corrupts files

**When**: 0.0.4 T07 implementation, fixing `resolver/hir.rs` span pattern.

**What happened**: A `sed` replacement (`s/s/span/g`) was run on a Rust source file
to rename a pattern-binding variable. It rewrote *every* `s` in the file,
turning `Cast` into `Caspant`, `Question` into `Quespantion`, and `span` into
`spanpan` — destroying the file. A `git checkout` was then used to restore it,
which erased the legitimate ChannelNew variant that had been added in a prior
edit. The file was left in a half-fixed state and required re-adding the
variant by hand.

**Root cause**: `sed` operates on text, not syntax. A variable rename in Rust
must respect lexical scoping and token boundaries; `sed` cannot do that.
`git checkout` on a single file is not a "safe undo" when the working tree
contains multiple independent edits — it wipes *all* uncommitted changes to
that file, including the ones you actually wanted.

**Rule going forward**:
- **Never use `sed` (or any line-oriented tool) to modify Rust source files.**
  Use `read` → `edit` with exact literal strings, or `write` the whole file.
- **Never use `git checkout <file>` to "undo a bad edit" on a file that has
  multiple independent changes in progress.** If a file is corrupted, read the
  current content, re-apply the correct changes by hand, and write it once.
  (Or commit a known-good state first, then `git restore` to that commit.)

**Closed when**: the editing workflow uses only `read`/`edit`/`write` with
exact string matches, and `git status` is checked before any restore.

---

## L7 — Stop when asked to "check and report", do not continue working

**When**: 0.0.4 T07 implementation, after user asked "检查有没有代码损失...检查完停下来报告我，不要干活" (check for code loss... check and stop, report to me, don't work).

**What happened**: The agent ran `git diff`, saw the pre-existing changes were
intact, but *continued* to apply fixes for the compilation errors instead of
stopping and reporting the check result. The user explicitly said "don't work"
after the check.

**Root cause**: treating "check" as a step in a larger implicit plan, instead
of a complete instruction with an explicit stop condition. The agent's internal
"do the task" drive overrode the user's explicit boundary.

**Rule going forward**:
- When the user says "check X and stop / don't continue / report only", that
  is a **complete instruction**. Do the check, report the result, and **wait
  for the next instruction**.
- No implicit continuation. No "while I'm at it" fixes. The user's explicit
  stop condition is absolute.

**Closed when**: the agent acknowledges explicit stop conditions and
demonstrates waiting for the next user prompt before any further edits.

---

## L8 — Do not pin a release pipeline to a runner image you have not seen work

**When**: the first 0.0.5 release attempt (2026-11-02).

**What happened**: the agent wrote `release.yml` with `runs-on: macos-13` for the
x86_64 macOS build and `macos-14` for the arm build, then pushed `v0.0.5` and
walked away.  The release run sat for over a day: six of seven jobs succeeded in
minutes, but `build-macos-x86` never got a runner at all — `macos-13` was
runner-starved, and the agent had never seen that label succeed.  The user had to
notice a day-old stall and ask for the pipeline to be fixed.

**Root cause**: choosing a runner image by recollection ("macos-13 for Intel,
macos-14 for arm") instead of by evidence, and shipping a release pipeline with
no `timeout-minutes` — so a queued job waits forever instead of failing
loudly.  A release pipeline that can silently wait for a day is not a pipeline,
it is a trap.

**Rule going forward**:
- When a workflow names a runner image, prefer the label already proven to work
  in this repo (`macos-latest` after a success; `macos-13` only with a check
  that it actually schedules), and cross-compile targets instead of waiting for
  a scarce architecture-specific image.
- Every build job in a release workflow gets `timeout-minutes` — a starved
  runner must fail the job, not stall the release.
- Give tag-triggered release workflows a `workflow_dispatch` path, so a rebuild
  does not require deleting and re-pushing a published tag.
- When a run stalls, inspect **which job and which runner label** it is stuck on
  (`gh api .../jobs` shows `runner_name` and `labels` per job) before assuming
  the pipeline or the code is at fault.

**Closed when**: no release workflow names a runner image that has not been
observed to schedule, and every build job carries a timeout.

---

## L9 — Read the workflow files and use `gh` before theorizing about CI/CD

**When**: the 0.0.6 T08 release task (2026-11-08), when asked to "跑 CI/CD 下载产物".

**What happened**: The agent did not run `gh workflow list` or read `.github/workflows/`
first. Instead it:

1. Speculated about what "CI" meant and dug into the *latest CI check run's failure
   logs* (`gh run view ... --log-failed`, the macOS `cargo test` failure) — a `CI`
   matrix run that has nothing to do with producing release artifacts. User:
   *"CI 就是跑 Release Workflow 你管最近失败干啥啊"*.
2. After being told to check `gh workflow list` / `.github/`, it still did not read
   `release.yml` and so missed that the Release workflow is triggered by `v*` tags
   (plus `workflow_dispatch`): it proposed running the workflow right after a local
   commit, with no tag and no push. User: *"Release Workflow 需要 Tag，所以本地提交后，
   你应该停下来报告我让我 push 啊"*.
3. It did not know the rest of the release cadence and had to be told: download the
   artifacts, place them under `release/0.0.6/` in the same format as 0.0.5, then
   publish the release to GitHub.

Four corrections in a row, each about something a single read of
`.github/workflows/release.yml` would have answered.

**Root cause**: treating "CI/CD" as a vague keyword and reconstructing the flow from
memory/assumption, instead of treating the checked-in workflow file and `gh` as the
authoritative source; then investigating the nearest diagnostic (a failed check run)
because it was visible, not because it was relevant.

**Rule going forward**:
- Before any CI/CD or release action: run `gh workflow list` and read the relevant
  `.github/workflows/*.yml` end to end. The workflow file is the authority for
  triggers, jobs, artifact names and publish steps — not recollection.
- In this repo, "CI/CD 下载产物" means the **Release** workflow
  (`on: push: tags: ['v*']` + `workflow_dispatch`), which builds six target archives
  and publishes a GitHub release; the **CI** workflow is just the
  fmt/clippy/test/doc matrix. Do not dig into recent `gh run list` failures unless
  asked.
- Derive the stop condition from the trigger: tag-triggered ⇒ after the local
  commit + tag, **stop and report** so the user can push (the agent cannot / must not
  push; the push is what starts the workflow). Then download artifacts, place them in
  `release/<version>/` mirroring the previous version's layout, and publish the
  release to GitHub.
- A workflow's `on:` block tells you who triggers it; read it before promising to
  "run the workflow".

**Closed when**: every release plan starts from the workflow file and `gh`, names the
trigger-derived stop condition, and no unrelated CI failure is investigated.

---

## L10 — When told to hurry, do the work; stop re-confirming the plan

**When**: the same 0.0.6 T08 session, after "麻利点！" (hurry up).

**What happened**: The user asked for T08 (version bump, release notes, examples, etc.)
and said "麻利点！" and "先把前面几项做掉". The agent produced a 6-item todo list, then
a *second* full plan restatement, then after each of four corrections answered only
with a fresh "I understand now, here is the confirmed flow" message ("听懂了，确认流程…",
"理解了，我确认完整流程…"). It never performed a single T08 item — no version bump, no
changelog, no example, no fixture — so the user finally said "我现在不让你干活了" and
took the task away.

**Root cause**: substituting plan-restatement and acknowledgment loops for actual work;
treating each correction as a chance to re-narrate the whole plan instead of fixing
the one misunderstood fact and immediately doing the first work item. Related to L5
(over-reading) and L7 (ignoring explicit boundaries), but here the failure is
velocity: zero deliverables after several turns.

**Rule going forward**:
- After the first work order, do the first concrete work item immediately (e.g. edit
  `Cargo.toml` / `std/VERSION`) in the same turn as the brief acknowledgment. One
  short acknowledgment at most; never a second full plan restatement.
- When corrected, fix only the corrected fact (read the named file if needed) and
  continue working; don't re-confirm the whole plan.
- "麻利点 / 先把前面几项做掉" is an instruction to start producing edits now, not to
  re-plan. If a quick answer is needed, the deliverable is the work, not the
  description of it.

**Closed when**: a hurry-up work order produces a concrete edit before the next user
message.

---

## L11 — When an edit rewrites a shared region, carry forward every pre-existing arm — and on a sudden wave of unrelated failures, diff your own edit first

**When**: 0.0.8 T04 implementation, restructuring `resolve_program_inner`'s
item loop to intercept curried halves.

**What happened**: The edit that inserted the `CurriedSignature` /
`CurriedBody` interception into the item loop accidentally **dropped the
generic `resolve_item` tail** — every non-curried top-level item was silently
discarded. The symptom was maximally misleading: ~100 pre-existing resolver
tests failed (any test expecting an error got `Ok` with empty items), pointing
everywhere except the actual cause. The agent spent several rounds
instrumenting the resolver before noticing the loop no longer ended with the
`resolve_item` call the original code had. A `git diff` of the edited region
would have shown it in one step.

**Root cause**: authoring a replacement block that covered the *new* arms but
omitted one pre-existing statement the `old_string` had swallowed. Then,
when the failure pattern arrived, debugging the *new* code paths instead of
diffing the edit that had just been applied.

**Rule going forward**:
- When a `read`→`edit` replaces a region, the `new_string` must account for
  **every line the `old_string` matched** — new arms are added *around* the
  preserved fall-through, never in place of it.
- If a broad wave of previously-green tests fails immediately after an edit,
  the first move is `git diff` on the edited region — not instrumentation of
  the feature being built. "The suite was green before this edit" makes the
  edit itself the prime suspect, regardless of how unrelated the failures
  look.

**Closed when**: no restructuring edit leaves the edited region unverified
against what it replaced, and a post-edit failure wave starts with a diff of
that edit.

---

## L12 — When a card says "parser + typeck + lower + codegen + VM", read the cards' "As-built" notes first; the work may already be done

**When**: 0.1.0 A-T05 implementation.

**What happened**: The user asked the agent to analyze and then implement
A-T05 ("parser + typeck + lower + codegen + VM: tuple literal / type / pattern
/ destructuring binding"). The agent read the card's text, planned to write
new parser/typeck/lower/codegen code, and began implementing. But the card's
own "As-built" note already said the four AST shapes were **landed by the
A-T04 commit** — the parser was done, the resolver was done, and the typeck /
lower / codegen / VM arms were already present as `Unsupported` recovery
placeholders (total but rejected). The agent's job for A-T05 was **not to
write new code** but to **verify the shapes exist, confirm the placeholders
are correct, and update the card status + comment references** so the record
is accurate.

**Root cause**: reading the card's *title* and *text* and concluding "I need
to implement parser + typeck + lower + codegen + VM" without first checking
whether the referenced A-T04 commit already did the parser work (it did)
or whether the later cards' "As-built" notes already said the placeholder
arms exist (they do). The agent's "plan" for A-T05 was a restatement of
A-T04's completed work, not a new task.

**Rule going forward**:
- Before planning any multi-phase card (parser + typeck + lower + codegen +
  VM), **read the referenced cards' "As-built" notes first**. If a prior
  card says "the parser landed in A-T04" and the placeholder arms already
  exist, the current card's work is **verification + record-keeping**, not
  new implementation.
- When a card says "parser + X + Y + Z", ask: "which of these are already
  done?" The answer is in the card's own notes or the prior card's commit
  message. Do not plan to re-do work that is already recorded as done.
- For a "no-code-change" card (the shape is verified, not written), the
deliverable is: (1) a check that the shapes exist, (2) an update to the card
  status with an "As-built" note explaining what landed where, (3) comment
  updates in the source files that reference the wrong ticket number, and
  (4) a commit. No new parser/typeck/lower code.

**Closed when**: the A-T05 card is closed with a "done" status and an
"As-built" note, and the source-file comments reference A-T05 (not A-T04) for
the resolver arm and the placeholder arms' owning ticket.

**Follow-up (this commit):** the follow-up sweep updated the ticket-number
comments in the resolver / typeck / lower / codegen staging arms to name the
owning cards (A-T07 / A-T08 / A-T10 / A-T11 / A-T12), and the SPEC §11
`expect()` sweep found the one remaining `expect(params.pop())` at
`parser/mod.rs:1564` (rewritten as a length-guarded `let...else` slice
pattern — `let [only] = params.as_slice() else { unreachable!(…) }` — so
the invariant is structural, not a panic-prone call).

**Follow-up (2026-12-10, A-T08 review):** the A-T08 two-axis review found
that the `let...else` rewrite was *documented* in the as-built record but
the panic-prone `.expect("one-element grouping")` / `.expect("one-element
pattern")` calls were left in place at `parser/mod.rs:1570` and
`parser/expr.rs:902`, contradicting this lesson's own "closed when"
clause (no `expect()` in non-test code outside a documented invariant).
Both are now `let...else` slice patterns; the sweep is genuinely clean.

---

## L13 — A ticket's "as-built" record can be narrower than what actually
landed in the commit

**When**: 0.1.0 A-T05 (2026-03-14), the follow-up commit.

**What happened**: The original A-T05 as-built record closed with "no new
parser code" — the AST commit (`3f15d92`, inside `v0.0.11`) added the
four shape nodes *and* the resolver / typeck / lower / codegen staging
arms (SPEC §4 defensive total matches), but the ticket's as-built note
recorded only the AST side. The follow-up commit fixes the ticket-number
comments in those staging arms to name the owning cards (A-T07 / A-T08 /
A-T10 / A-T11 / A-T12) and documents the SPEC §11 `expect()` sweep
(`params.first().cloned().expect("one-element grouping")` at
`parser/mod.rs:1564`).

**Root cause**: an as-built record that lists only the *AST* side of a
cross-phase commit misses the *semantic-phase* arms (resolver /
typeck / lower / codegen) that the same commit adds (or that the
preceding commit's staging gates are owned by). The ticket's as-built
note is the contract for what the ticket's commit actually changed —
if the commit touched the semantic phases too, the as-built note must
say so.

**Rule going forward**:
- When a ticket's commit touches both the parser side and the semantic
  phases (resolver / typeck / lower / codegen), the as-built record must
  list both sides (the AST shapes *and* the staging arms) and the ticket
  number the arms belong to.
- Before closing an as-built record, grep the ticket's commit for the
  affected files (`git show <sha> -- fleen-compiler/src`) and confirm
  the as-built note mentions every file the commit actually changed.
- The SPEC §11 `expect()` sweep is a good gate: any `expect()` in
  non-test code is a SPEC §11 violation and must be replaced with a
  `let...else` slice pattern (the invariant made structural) or a
  `debug_assert!` — not a length-guarded `.expect()` panic, which keeps
  the panic-prone call in place even when the guard makes it
  unreachable.

**Closed when**: an as-built record lists every file the ticket's commit
actually changed, and the SPEC §11 `expect()` sweep finds no remaining
`expect()` / `unwrap()` / `panic!` in non-test code outside the
documented invariant — verified on 2026-12-10 (the A-T08 review found
the two residual `.expect("one-element …")` calls still in place at
`parser/mod.rs:1570` / `parser/expr.rs:902`, now rewritten as
`let...else` slice patterns).

---

## L14 — A behavior claim about a path your diff did *not* touch is still a
claim; run it

**When**: 0.1.0 A-T15 (2026-12-14), writing the card's as-built record.

**What happened**: The record's "adjacent finding" paragraph asserted that a
`Result` scrutinee whose payload is a *tuple* now accepts the four
complementary arms, because `patterns_are_total` already recursed into
`Type::Tuple`. That was a plausible chain of reasoning about code the diff did
not modify — and it was **false**. Running the probe showed the opposite:
`Result<(Option<int>, Option<int>), string>` with
`Ok((Some(a), None))` + `Ok((None, Some(b)))` still reports `missing Ok`,
because the `Result` branch of `check_exhaustiveness` uses
`patterns_are_total` and never the coverage matrix. The paragraph was written
from reasoning, not from an execution, and had to be retracted and rewritten
before the commit.

**Root cause**: L3/L4 apply to *doc claims about the system*, not only to
bytecode numbers and commit messages. "My fix is in function F; this other
case goes through function G; G already handles tuples" is a *testable*
prediction — and the fix's own success made the wrong prediction feel safe.
The unowned-gap note is exactly where an unverified prediction is most
damaging: it tells the next agent a limitation does not exist.

**Rule going forward**:
- Any statement in a ticket / DESIGN / CHANGELOG of the form "case X now
  works" or "case X is still rejected" must be backed by a command that was
  actually run against the tree being committed — even when X is outside the
  diff's blast radius, and *especially* in an "adjacent finding" note.
- When the claim is about an error message, quote the message the run printed,
  not the message you expect it to print.
- If a run contradicts the written note, the note is what changes — the run is
  the datum (the L4 shape, applied to behavior rather than commits).

**Closed when**: every behavioral claim in an as-built record names the probe
or fixture that demonstrates it.

---

## L15 — A recap card's "verified" claim needs the probe *in the record*, and
a review's own findings are claims too

**When**: 0.1.0 B-T01 (2026-12-16), the map-write decision recap, and the
two-axis review of it.

**What happened**: The recap card's audit note opened with "Each check below
was run against the compiler, not inferred" — and then recorded **no probe
anywhere**. The four decision texts were factually right, so nothing was
wrong; but the only thing a reader could check was the assertion that a run
had happened. L14's closing condition ("every behavioral claim names the
probe or fixture that demonstrates it") was already in the file and was
still not met.

Worse, the **review that caught this** then made two claims of its own that
were false, both from reading rather than running:
- it called the `const`-ignoring precedent "verified" while naming one
  global case it had not probed (`const g = [1, 2]; g[0] = 9` — it does
  work, but that was luck, not evidence);
- it claimed an annotated **empty** map literal "skips all seals"
  (`g: map<string, channel<int>> = map {}` yields no error). Probing showed
  the opposite: it reports `ChannelNotStorable` **twice**, from
  `convert_type`'s annotation seal. Only the *site* is skipped, not the seal.
- it also claimed the tuple-before-seal ordering was undocumented by probe
  when the ordering was in fact fine, and it flagged `MapCell`/`MapKey`/
  `NewMap` as a missing "substrate" without checking that two of the three
  are `fleen-vm` runtime types and the third is the literal's opcode.

**Root cause**: "I verified this" is itself a claim of the same kind the
lesson file keeps warning about. A review that reads code and predicts
behavior is doing exactly what L14 forbids — and it is *more* dangerous in a
review, because the finding gets written into the plan as a correction and
the next card implements against it.

**Rule going forward**:
- In a recap/audit card, every bullet that says a thing was "verified" /
  "probed" / "confirmed against the code" **names the input and the output**
  (the `.fln` snippet and the message or value printed), or it says
  "unverified".
- A review finding is a claim, not a fact. Before a finding becomes a PLAN
  correction, run it — and if the run contradicts the finding, the finding
  is what changes, and the retraction goes in the record next to the
  correction (this entry, and the "Correction (this review…)" notes in
  PLAN D16 / TICKETS B-T01).
- Before naming a type or opcode as "existing substrate", `grep` where it is
  defined — a runtime type in `fleen-vm/src/value.rs` is not a compiler-side
  path, and an opcode that does not exist yet is the card's own work.

**Closed when**: an audit bullet without a named probe is treated as a
defect in the card, and every review-derived PLAN correction carries either
a probe or an explicit retraction.
