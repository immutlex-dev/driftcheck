<div align="center">
  <img src="assets/logo.svg" alt="driftcheck logo" width="120"/>
  <h1>driftcheck</h1>
  <p>A small Rust CLI and MCP server for deterministic Markdown doc-reference checks.</p>

  [![Checks](https://img.shields.io/badge/checks-4%20deterministic-24292f)]()
  [![MCP Tools](https://img.shields.io/badge/mcp-5%20tools-24292f)]()
  [![Rust](https://img.shields.io/badge/rust-edition%202024-dc2626)]()
  [![License](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-24292f)]()
</div>

---

Your docs still reference `--old-flag`, `src/removed.rs`, and `deleted_helper()`. The code moved on three refactors ago, and your coding agent keeps reading the stale README as fact.

**driftcheck catches that before you ship.**

```text
$ driftcheck check --repo .
doc_file   line  check            subject                      detail
---------  ----  ---------------  ---------------------------  --------------------------------------------------------------
README.md  3     broken_path      docs/missing.md              referenced link target `docs/missing.md` does not exist
README.md  3     broken_path      src/deleted.rs               backticked path `src/deleted.rs` does not exist
README.md  4     orphaned_symbol  deleted_helper()             symbol `deleted_helper()` not found in repository source
```

Illustrative output. No LLM in the loop. Deterministic checks exit `0` when clean, `1` with exact `file:line` findings, and `2` on configuration or execution errors. It will not judge prose clarity or whether an explanation is still accurate in spirit — it checks concrete paths, identifier tokens, banned terms, and live `--help` flags.

## Demo

https://github.com/user-attachments/assets/4fe403f1-0e3b-4dc5-960f-6df04ecf401e

One continuous, tightly framed VM recording of a real agent using registry-installed driftcheck 0.1.0 on a fresh public checkout. Native diffs show a deliberately introduced README link typo (`Cargo.tuml` instead of `Cargo.toml`) and its repair. The actual `--color always` text check reports the missing target in color and exits `1`; after repair, text is clean and JSON is `[]`, both with exit `0`. JSON stays plain by design. This is a labeled demonstration exercise, not an upstream defect.

[Download the recording](assets/demo/driftcheck-demo.mp4)

The screenshots below are native captures with only unused background margins cropped; output pixels and colors are unchanged.

![Real colored missing-manifest finding and checker exit 1](assets/demo/finding.png)

![Clean text and plain JSON after repair, both exit 0](assets/demo/clean.png)

## Why This Exists

`driftcheck` was inspired by the doc-vs-code drift-report idea in [google/elephant-goldfish-model](https://github.com/google/elephant-goldfish-model). It provides a standalone native checker, without an LLM, a required planning workflow, or pre-code approval gates.

The bundled [agent skill](skills/driftcheck/SKILL.md) is four steps: run the checker, inspect each flagged `file:line`, fix the drift, and re-run.

## What It Checks

| Subcommand | What it catches |
|---|---|
| `paths` | Broken Markdown `[label](target)` links and backticked repo paths (skips web routes like `/skills/...`, MIME types, and `owner/repo` slugs) |
| `terms` | Stale or banned legacy names configured via `.driftcheck.toml` (`banned_terms`) or `--ban` |
| `cli-help` | Inline-code `--flag` tokens missing from `<cli-bin> --help` and help for its top-level `Commands:` subcommands |
| `symbols` | Backticked `snake_case`, `CamelCase`, `mod::item`, and `ENV_VAR` identifier tokens absent from `.gitignore`-filtered source |
| `check` | Runs all four checks together, sorted by `doc_file`, `line`, `check`, `subject` |

Both `driftcheck` (clap CLI) and `driftcheck-mcp` (rmcp over stdio and Streamable HTTP) call the same rendering handlers in [driftcheck-core](crates/driftcheck-core/src/lib.rs). Terminal output uses TTY-aware ANSI colors (`--color auto|always|never`, respecting `CLICOLOR_FORCE` and `NO_COLOR`), while JSON, CSV, and MCP responses stay plain.

### Limits

Symbols are matched as tokens, not resolved declarations: a name in a comment or string can count as present, and a qualified name is checked by its final component. Source indexing supports Rust, Python, TypeScript/TSX, JavaScript/JSX, Go, TOML, JSON, YAML, and SQL.

Path checks do not validate remote URLs or link fragments. CLI checks require a configured binary and inspect inline code, not fenced examples. The binary path is absolute or relative to the checked repository, not a shell command. Help subprocesses run with stdin closed, and there is no clock-based deadline: a hung binary is stopped by an event, Ctrl-C or SIGTERM for the CLI and request cancellation or client disconnect for MCP, which kills the child process tree and fails the check. Pass `--coverage` to print docs scanned, missing roots, unreadable files and skipped checks to stderr; `driftcheck-mcp` returns the same summary as a second text block. Behavior changes that retain the same names will not be detected. Missing documentation roots, walk errors, and unreadable source files are skipped; an empty source index skips symbol checks. Verify your configured inputs.

Illustrative references can produce findings; use per-repository ignores after inspecting them. A clean result means no configured check found a mismatch, not that every explanation is correct.

## Quick Start

### 1. Install

Public home: **https://github.com/immutlex-dev/driftcheck**.

Install from crates.io with Rust **1.97.1 or newer**:

```bash
cargo install driftcheck --locked
# Optional MCP server
cargo install driftcheck-mcp --locked
driftcheck --version
driftcheck-mcp --version
```

The package **driftcheck** installs the existing **driftcheck** binary.
The other product packages are **driftcheck-core** (library) and **driftcheck-mcp** (library and server binary).
Ensure `~/.cargo/bin` is on `PATH`.

Cargo manifests use unbounded lower-bound requirements (for example, `>=4.6.10`), including internal registry/path dependencies and development dependencies. [crates.io rejects bare wildcards](https://doc.rust-lang.org/cargo/reference/specifying-dependencies.html#wildcard-requirements), so each lower bound is the already validated lockfile version, without SemVer build metadata that Cargo ignores. These are not exact or major-version pins: all future major versions remain allowed. The committed [Cargo.lock](Cargo.lock) records the validated resolution; use `--locked` for reproducible binary dependency selection. Registry installation does not require the development compiler tooling.

### 2. Run against a repository

```bash
# Run all checks (auto-color on TTY; exit 0 = clean, 1 = findings)
driftcheck check --repo .

# Include an additional documentation directory and a stale term
driftcheck check --repo . --extra-doc ../guide --ban oldname

# Output formats and color control
driftcheck check --repo . --format json
driftcheck check --repo . --format csv
driftcheck check --repo . --color always

# Individual subcommands
driftcheck paths --repo .
driftcheck symbols --repo .
driftcheck terms --repo . --ban oldname
driftcheck cli-help --repo . --cli-bin target/debug/my-bin
```

### 3. Configure per-repo defaults (optional)

Add `.driftcheck.toml` at the repository root:

```toml
docs = ["README.md", "docs"]
extra_docs = []
banned_terms = ["oldname"]
cli_bin = "target/debug/my-cli"
ignore_paths = ["docs/designs"]
ignore_symbols = ["example_helper"]
```

Symbol ignores are exact names, not glob patterns.

## MCP Server

```bash
driftcheck-mcp --stdio
# Or: Streamable HTTP POST /mcp, GET /health
driftcheck-mcp --http 127.0.0.1:8781
```

Tools: `check`, `paths`, `terms`, `cli_help`, `symbols`.

The locked SDK is **rmcp 3.12.1**. The server supports the external **MCP 2026-07-28** protocol over **JSON-RPC 2.0**, using discovery and per-request client context rather than the older initialize/session lifecycle. These are SDK-owned wire contracts, not driftcheck schema generations.

HTTP is intentionally stateless: no session IDs, session retention timers, timed SSE keep-alives, or retry intervals. Clients must send:

- `Content-Type: application/json` and `Accept: application/json, text/event-stream`.
- `MCP-Protocol-Version: 2026-07-28`, a matching `Mcp-Method`, and `Mcp-Name` for tool calls.
- Per-request metadata containing the matching `io.modelcontextprotocol/protocolVersion` and `io.modelcontextprotocol/clientCapabilities`; client identity can also be supplied.

For example, a tools/list request body with those external fields is:

```json
{
  "jsonrpc": "2.0",
  "id": 1,
  "method": "tools/list",
  "params": {
    "_meta": {
      "io.modelcontextprotocol/protocolVersion": "2026-07-28",
      "io.modelcontextprotocol/clientCapabilities": {}
    }
  }
}
```

Use an MCP client implementing that revision. Earlier initialize/session clients are not supported. Simple tool replies use JSON; the SDK can use SSE for intermediate messages.

The HTTP server has no authentication. Keep it on loopback; remote use needs an authenticated boundary and matching loopback Host forwarding. Only check trusted repositories: CLI-help executes the configured binary, and both transports can read files accessible to the server process.

## Building From Source

Source development uses exactly **Rust 1.97.1**, a native linker, Python **3.11+**, and the matching compiler components. Build from the public source:

```bash
git clone https://github.com/immutlex-dev/driftcheck.git
cd driftcheck
rustup toolchain install 1.97.1 --profile minimal \
  --component clippy,rustfmt,rustc-dev,rust-src,llvm-tools-preview
python3 tools/compiler-lints/bootstrap.py --lint
cargo build --locked
cargo install --locked --path crates/driftcheck-cli
cargo install --locked --path crates/driftcheck-mcp
```

Run Cargo from the repository root or a descendant so it loads [.cargo/config.toml](.cargo/config.toml). Bootstrap on each fresh host and again after changing the compiler sources or toolchain. Do not copy compiler executables between hosts or clear the wrappers.

Normal build, Clippy, tests, and package verification run the real typed rustc/HIR gate from [tools/compiler-lints](tools/compiler-lints/ENFORCEMENT.md). It rejects timed/native waits, clock-driven control, readiness polling, internal contract generations, and compatibility surfaces. This development policy is separate from the product's token-based documentation checks; it does not make driftcheck a semantic code checker.

To install the bundled agent skill from your clone:

```bash
mkdir -p ~/.agents/skills
ln -s "$PWD/skills/driftcheck" ~/.agents/skills/driftcheck
```

If that destination exists, update it deliberately instead of overwriting it. Agents using another skills directory can copy [skills/driftcheck](skills/driftcheck/SKILL.md) there.

## Validation

After bootstrap:

```bash
cargo fmt --all -- --check
rustfmt --edition 2024 --check tools/compiler-lints/driver.rs \
  tools/compiler-lints/wrapper.rs tools/compiler-lints/tests/fixtures/*.rs
free -g
/usr/bin/time -v cargo build --locked
/usr/bin/time -v cargo clippy --workspace --all-targets --locked -- -D warnings
/usr/bin/time -v cargo test --workspace --locked
```

The full suite also runs `cargo package --workspace --exclude driftcheck-compiler-tests --locked --allow-dirty`. Compiled Rust tests check the actual archives, licenses, unbounded registry dependency requirements and HIR coverage of all packaged product entry points, and exercise a debug source installation of the CLI. The dirty-worktree option permits pre-commit validation; it does not skip verification.

The memory-reporting commands above are for Linux. No job, test-thread, memory, or CPU caps are required. CI bootstraps and runs the same gate and checks.

Tests cover doc-reference findings, source extensions, colors, CLI subprocess exit codes/formats, and direct MCP/core handler output for four checks across text, JSON, and CSV. HTTP router tests exercise health, discovery, all five tool listings, a real paths tool call, and protocol rejection. These are not subprocess CLI/stdio/HTTP parity tests or semantic correctness claims. Compiled compiler-policy tests exercise positive/negative Rust fixtures and ordinary Cargo build/Clippy integration, not text scanners.

Release validation uses ordinary `cargo publish --locked`, publishing driftcheck-core before driftcheck and driftcheck-mcp. After publication, read back registry ownership and repository metadata, install both binaries from crates.io with `--locked`, check their help/version output, and run the installed checker against this source/configuration.

## License

The product crates, CLI, MCP server, and bundled skill are dual-licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE).

The standalone development compiler tool under **tools/compiler-lints** is separately **AGPL-3.0-only**. See its [license](tools/compiler-lints/LICENSE-AGPL-3.0) and [notices](tools/compiler-lints/NOTICE). It is neither linked into nor included in the published product crates.
