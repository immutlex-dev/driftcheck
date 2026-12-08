---
name: driftcheck
description: Run deterministic doc-vs-code drift checks before shipping or after refactors, then inspect and fix any flagged file:line mismatches.
---
# Deterministic Doc-vs-Code Drift Check

Public source: https://github.com/immutlex-dev/driftcheck.
Product license: MIT OR Apache-2.0.

Install from crates.io with Rust 1.97.1 or newer:

```bash
cargo install driftcheck --locked
# Optional MCP server
cargo install driftcheck-mcp --locked
```

The public repository's initial source import is pending. For an existing
source checkout, install Rust 1.97.1 with
clippy, rustfmt, rustc-dev, rust-src, and llvm-tools-preview, then run from
the repository root (Python 3.11+ is required):

```bash
rustup toolchain install 1.97.1 --profile minimal \
  --component clippy,rustfmt,rustc-dev,rust-src,llvm-tools-preview
python3 tools/compiler-lints/bootstrap.py --lint
cargo build --locked
cargo install --locked --path crates/driftcheck-cli
```

Keep the Cargo compiler wrappers enabled. The standalone compiler tooling is
separately AGPL-3.0-only and is not part of the MIT/Apache product crates.
crates.io rejects bare wildcards, so dependency requirements use unbounded
lower bounds from the validated lockfile, allowing every future major version.
The committed lockfile and `--locked` preserve the validated resolution.

1. Run the deterministic checker from the repository root:
   ```bash
   driftcheck check --repo .
   ```
   (Or pass `--extra-doc ../guide` for additional Markdown, `--ban oldname` for a stale term, or `--cli-bin target/debug/example` to compare live help flags.)

2. Exit `0` means no configured check found a mismatch, not that the prose is semantically correct. Verify that the configured documentation roots exist.

3. Exit `1` means findings: inspect each reported `doc_file:line` against live code.
   - Fix stale paths, flags, symbols, or terms in the documentation.
   - If a flagged reference is intentionally external or illustrative, add it to `.driftcheck.toml` (`ignore_paths` / `ignore_symbols`).
   Exit `2` means a configuration or execution error: fix that error before interpreting results.

4. Re-run `driftcheck check --repo .` until exit code is `0`.

Use `--format json` or `--format csv` for structured output and `--color never`
for plain terminal text. Symbols are token matches, not resolved declarations;
comments and strings can count. Remote URLs, link fragments, and behavior behind
unchanged names are not checked. Missing doc roots, walk errors, unreadable
source files, and empty source indexes are skipped. Help checks inspect inline
code, execute the configured trusted binary, with stdin closed, and have no clock-based deadline (Ctrl-C/SIGTERM or MCP
request cancellation kills the child). Pass `--coverage` to
see docs scanned and skipped inputs; MCP returns that summary as a second text
block.

For MCP, run `driftcheck-mcp --stdio` or
`driftcheck-mcp --http 127.0.0.1:8781`. Both require external MCP 2026-07-28
over JSON-RPC 2.0. HTTP POST /mcp is stateless and requires protocol/method
headers plus per-request client context; see the public README for exact wire
requirements. GET /health reports health. There is no authentication: keep
HTTP on loopback and check only trusted repositories. Do not claim semantic
checking or subprocess CLI/MCP parity from the direct handler/router tests.
