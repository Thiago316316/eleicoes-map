# Code style

How every `.rs` file is shaped. The model crate is `crates/ingest-census/` (step 11e). The whole
codebase follows it, and new code follows it from the start.

## 1. Small functions, built as blocks

- **A function does one step.** If its body has parts you could name ("read the answer", "check
  the totals"), each part becomes its own function with that name.
- **Short:** about 30 lines of code at most (blank lines and comments don't count). A long *flat*
  list, such as the fields of one row or the columns of a table, may go past that. Loops,
  branches and logic may not.
- **The top function reads like a list of steps.** It calls the steps in order and keeps their
  details out of sight. Example (`census_tables::municipalities`):

  ```rust
  let columns = CensusColumns::read_from(answers)?;
  let rows = /* build_row for each municipality */;
  check_every_answer_has_every_municipality(&columns)?;
  ```

- **One level of detail per function.** A function that calls `build_row` doesn't also parse
  JSON by hand next to it.
- **Callers come before the functions they call.** Read the file top-down: the whole job first,
  then each step, then the steps' own helpers.

## 2. Descriptive names, even long ones

- The name says what the function does or returns, so the caller reads like a sentence:
  `check_religions_add_up_to_people_15_or_older`, `find_the_only_result`,
  `fetch_and_save_answer`.
- Checks start with `check_`, and readers of saved data start with `read_`.
- A function that only returns a value is named after the value: `answer_path`, `sum_of_religions`.
- No short or cut names (clippy `min_ident_chars` and `disallowed_names`, see `clippy.toml`).

## 3. The top doc of each file goes through all its functions

Every `.rs` file starts with this:

```rust
//! <What the file does, in one or two sentences.>
//!
//! # What this file does, function by function
//!
//! 1. [`entry_function`]: what it does, the whole job.
//!    1. [`first_step`]: what it does.
//!       - [`helper_of_first_step`]: what it does.
//!    2. [`second_step`]: what it does.
//! 2. [`other_public_function`]: what it does.
//!
//! # <Notes: the data format, the rules, the limits>
//!
//! <What a reader needs to know that isn't any single function: the shape of the input, the
//! security rules that apply here, why a check allows a gap.>
```

- **The list is the call tree.** Numbered items are the steps in the order they run. Indented
  items are what each step calls. Bullets (`-`) are helpers.
- **Every function in the file appears once,** with one line on what it does. A helper used by
  several steps is listed under the first one, and the others say "see above".
- **Functions from other files** may appear in the list when they are steps of this file's job
  (like `census_api::fetch_missing` in `main.rs`). Their own file describes them in full.
- **Tests are not listed.** Their names say what they check.
- **Each function also has its own `///` line.** It says the same thing a little more precisely,
  including what stops the run.
- **Variants of the heading:**
  - a file with only types and constants: `# What this file holds, type by type` (or just
    `# What this file holds`), listing each type;
  - a `lib.rs`: `# What this crate does, module by module`.
- **Watch out for one rustdoc trap.** A list line like ``- [`name`]: `word`.`` is read as a
  markdown link definition (clippy `doc_nested_refdefs`). Write words after the colon, not a
  single code span.

## 3b. When a file grows: submodules

- A file `name.rs` with pieces to move out gets a folder `name/`, and the pieces go into
  `name/<what_they_do>.rs`, declared in `name.rs` with `mod <what_they_do>;`. The parent's doc
  list names the submodule where its functions are steps (``[`what_they_do`]: ...``), and the
  submodule has its own full doc list.
- Items a submodule needs from its parent are reached with `super::...`. Items the parent needs
  from the submodule are made `pub(super)`.
- **Tests go first.** When a file goes over 300 lines, its `mod tests { ... }` moves to
  `name/tests.rs`, and `name.rs` keeps only `#[cfg(test)] mod tests;`. A test file has a one-line
  `//!` saying what it tests; long tests are split the same way as functions (a test checks one
  thing; shared setup goes in small helper functions).

## 4. Checking it

| What | Warns past | Fails past | Checked by |
|---|---|---|---|
| Lines of code in a function (no blank lines or comments) | 30 | 40 | clippy `too_many_lines` warns (threshold in `clippy.toml`); `just lint-sizes` fails, reading clippy's count |
| Lines in a `.rs` file (all of them, tests included) | 300 | 400 | `just lint-sizes` |

- `just lint-sizes` is part of `just ci`. Each warning and error comes with a tip:
  - **a function:** split its inner steps into small functions with descriptive names;
  - **a file:** move some pieces into `<name>/inner_<name>.rs`, declared with `mod inner_<name>;`.
    A name that says what the pieces do is better (like `census_api` next to `census_tables`).
- The limits are the variables at the top of the `lint-sizes` recipe in the `justfile`.
  `function_warn` must match `too-many-lines-threshold` in `clippy.toml`.
- **Exceptions:** `tools/size_exceptions.txt` can list items allowed over a fail limit (then
  they only warn). Since the refactor of the whole codebase there are none, and the file was
  removed (`just lint-sizes` treats a missing file as an empty list). It should stay that way. The list can only shrink: once an item is split below its limit, the check fails
  until its line is removed. New code never goes on the list.
- **The doc list** (section 3) can't be checked by a tool. Check it in review.

## 5. Tests: every function is run by one

`just coverage` (part of `just ci`) runs every test with Rust's own coverage tools (`-C
instrument-coverage`, then `llvm-profdata` and `llvm-cov` from the toolchain's `llvm-tools`:
nothing to install). It lists every `fn` declared in `crates/*/src` (not tests), and fails when
fewer than **90%** of them run in a test (`minimum_percent` at the top of the recipe). On
04/12/2026: 360 of 360.

- **Not counted:** the functions in `tools/coverage_exceptions.txt`, one `<file> <function>` per
  line, each group with why. Only two kinds go there:
  - functions that **go online** (downloads, Meta's and the IBGE's APIs) or read a token;
  - each program's `main`.
- The list can only be right: a listed function that a test now runs, or that no longer exists,
  fails the check until its line is removed.
- **How code stays testable without the network:**
  - the online step is a small function apart from the work on what it brings
    (`fetch_every_csv` → `ingest_every_dataset` in ingest-tse);
  - `main` only finds the data folder and calls a function the tests call with a temporary one
    (`build_site`, `ingest_census`);
  - a fetch loop takes the call as an argument (`fetch_sample_with` and its `AskApi` in
    ingest-ads and ingest-ig): the real run passes Meta, the tests pass their own answers
    (rate limits and dropped connections included) and zero waits.
- A test builds its data in a temporary folder (`tempfile::tempdir()`): small Parquet tables
  written with `ParquetSink`, CSVs, a ZIP, a shapefile. Never the real `data/`.
