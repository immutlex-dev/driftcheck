# Typed compiler enforcement

This is a standalone **AGPL-3.0-only development compiler tool**, not part of
the MIT/Apache driftcheck product. It uses a real Rust compiler driver,
typed HIR policy, wrapper and bootstrap, not a scanner or proxy.
See [NOTICE](NOTICE) and [LICENSE-AGPL-3.0](LICENSE-AGPL-3.0).

## Bootstrap and normal use

Use Python 3.11+, a native linker, and exactly Rust **1.97.1** with its matching
compiler components.

```sh
rustup toolchain install 1.97.1 --profile minimal \
  --component clippy,rustfmt,rustc-dev,rust-src,llvm-tools-preview
python3 tools/compiler-lints/bootstrap.py --lint
cargo build --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo test --workspace --locked
cargo package --workspace --exclude driftcheck-compiler-tests --locked
```

Run from the checkout or an owned descendant. Root .cargo/config.toml composes
the outer typed driver with Clippy, including ordinary `cargo build`.
The wrapper verifies the embedded source/toolchain fingerprints and fails if
bootstrap is missing or stale. Rust compiler-private APIs are enabled only
for building this development driver; product crates do not use them.

Repository-local source and Cargo primary packages are enforced, including
Cargo's extracted package-verification source outside the checkout. Registry
dependencies outside the checkout are not owned source. The wrapper's primary
package ownership check also covers extracted package-verification sources.

The compiler emits hard diagnostics for resolved timed/native waits,
clock-derived waiting or early completion, readiness polling, internal
schema/format/route generations, and compatibility declarations. Lint caps
are removed for owned compilations; handwritten allows/expectations cannot
disable the disallowed-method/type backstop. There are no accepted baselines,
repository exclusions, or alternative compiler paths.

Finite filesystem observations must be tied to a finite input snapshot;
driftcheck's path checker materializes parsed Markdown events before checking
their targets. Elapsed-time reporting and event-based blocking are permitted.

The request-boundary recognizer is also retained: a direct Tokio
sleep-until construction can use a value-preserving, deserialized external
request budget outside loops and callable closures. This is typed structural
analysis, not proof of arbitrary intent or cross-crate request provenance.
No driftcheck product code uses that recognizer to create internal timers.

## Tests and CI

The non-published `driftcheck-compiler-tests` workspace member compiles
[tests/compiler_policy.rs](tests/compiler_policy.rs). It invokes the installed
wrapper on two positive and seven negative Rust fixtures. Positives must
produce metadata; negatives must produce the expected HIR diagnostic and no
metadata. Coverage reports from the real driver's `after_analysis` callback
prove that each input was analyzed. A negative also supplies a lint cap to
prove it cannot suppress the failure.

The Rust harness runs unmodified Cargo build and Clippy commands on both
accepted and rejected primary-package inputs outside the checkout.
[tests/packaging.rs](tests/packaging.rs) runs Cargo package verification for
all three products, requires HIR coverage of their extracted entry points,
and inspects the real archives for unbounded registry lower bounds matching
the lockfile's resolved versions (without SemVer build metadata), lockfiles,
dual-license texts and absence of development tooling. It also performs an
offline debug source installation of the renamed CLI package and executes the
installed binary. These tests run in the full workspace suite.
`--allow-dirty` permits testing edits before a commit;
it does not disable compilation or analysis.

Test decisions belong in Rust; Python only bootstraps/invokes the tools.
CI bootstraps the same compiler and runs formatting, normal build, Clippy,
all workspace tests and their verified product packaging without resource caps.

## External protocols and licensing boundary

The product uses rmcp's typed contracts for external **MCP 2026-07-28** and
**JSON-RPC 2.0**. Required wire versions and client metadata belong to those
protocols, not to an invented internal driftcheck generation. HTTP uses the
SDK's stateless transport and NeverSessionManager, with SSE keep-alives and
retry intervals disabled; it does not retain older session-mode adapters.

No product manifest depends on this package. Product package allowlists
contain only product source/tests, metadata, README, lockfile and MIT/Apache
licenses. The compiler executables are separate processes and are not linked
or shipped in the three product crates.

Ignored bin/ and results/ hold local bootstrap executables and logs. Transfer
source and bootstrap on the destination host; never transfer these executables
or clear a wrapper to get a build through.
