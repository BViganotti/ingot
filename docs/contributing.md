# Contributing

## Principles

- Soundness over speed. A refused operation is better than a wrong result.
- Standard library only. Do not add external crates, assets, or runtime
  downloads.
- Record tolerances and sampling methods in results.
- Every parser gets hard limits and typed errors.
- No silent approximation of unsupported geometry.

## Workflow

1. Add or change a vertical slice in one crate.
2. Add a unit test in that crate, and an acceptance/property test if the change
   crosses a crate boundary.
3. Run:

   ```sh
   cargo test
   cargo test --release
   cargo build --release
   ```

4. Regenerate example assets if the part library changed:
   `cargo run --example make_parts`.
5. Update `CHANGELOG.md` and the relevant `docs/` page.
6. Commit with a focused message. Every commit must build and pass tests.

## Adding a parser

- Define a limits struct with byte, count, line, and coordinate limits.
- Reject non-finite values.
- Never allocate from an unchecked declared count.
- Add mutation tests and a limit test.
- Document the format and limits in `docs/formats.md`.

## Adding a geometric operation

- State the input envelope (closed, oriented, manifold, etc.).
- Return a typed error for every unsupported case.
- Add an analytic reference or an independent in-repo check.
- If the operation can be conservative, say so in the result/docs.
- Never claim watertightness without the independent edge-incidence check.

## Adding a feature rule

- Keep it deterministic and document the geometric predicate.
- Add positive and negative corpus cases.
- Keep the 95% precision/recall acceptance bar.

## Style

- `cargo fmt` is expected.
- Public items have doc comments.
- Avoid `unwrap` in library code. Tests may use it when the input is analytic.
- Do not introduce `unsafe`.
- Keep allocations bounded by limits or input size.

## Reporting issues

Provide a synthetic reproduction. Do not attach customer CAD data or secrets.
For geometry bugs, a small analytic file and the exact options are enough.
