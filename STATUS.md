# SigmaOS-who — Current Working & Connection Status

## Component

- **Name:** SigmaOS-who
- **Description:** who(1)-compatible logged-in users reporter
- **Manifest:** `COMPONENT.toml`
- **Agent rules:** `AGENTS.md`

## Working status

- Implementation: Rust crate (`src/lib.rs` + `src/main.rs`), real working code — no stubs.
- Verification gates: `cargo build`, `cargo test`, `cargo clippy -- -D warnings`, `cargo fmt --check`.
- Tests: 12 AAA-pattern integration tests under `tests/` covering utmp parsing, time/idle formatting, tty stat, host strings, and CLI paths.
- Differential verification: byte-identical stdout/stderr/exit status vs GNU coreutils `who` 9.4 across all options (`-a -b -d -H -l -p -q -r -s -t -T -u`, `--lookup`, `-m`/`am i`) on `/var/run/utmp` and `/var/log/wtmp`, plus help/version/error paths.
- Faithful port of coreutils `who.c` + `lib/readutmp.c`: glibc `struct utmp` parsing, desirable-entry filter, Raspbian/Alpine boot-time fixups, runlevel NUL-byte semantics.

## Contract

- Provides:  `who`
- Depends on:  
- Interconnect hook: `tools-sigmaos.sh`

## Connection status

- Part of the SigmaOS multi-repository component ecosystem; single `main` branch per repository.
- Cross-component wiring is declared in `COMPONENT.toml` ([contract] provides/depends_on) and exercised through `tools-sigmaos.sh`.
- Gaps and next milestones are tracked in `COMPONENT.toml` ([maturity]) and the project wiki.

## AI agent rules for future development

See `AGENTS.md` — it is the authoritative rule set (build/test gates, no-unsafe, AAA tests,
GPL-3.0-or-later, SigmaOS identity, no upstream references, fail-fast, secure defaults).

<!-- sigmaos-whats-next:begin -->

## What's next

- **Declared maturity:** `Implemented`
- **Test evidence:** cargo test
- Harden edge cases, extend differential tests against the reference behavior, and wire the component into the ISO image / dependent suites.
- Agent entry points: `AGENTS.md` (rules), `STATUS.md` (current state + fleet connections), `COMPONENT.toml` (contract), `wiki/` (full docs).

<!-- sigmaos-whats-next:end -->
