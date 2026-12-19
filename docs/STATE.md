# Darkhold — state

Darkhold is a federated fanfiction reading and writing site: Rust/Axum server, SvelteKit SPA, Postgres (SQLite for tests).

This file is the first read. It holds pointers, not a state list; it is rewritten, never appended, and stays under 200 words.

- Open work: `docs/plans/roadmap-remaining.md`, section "Current state — open work" (queue, gates, blocked table — authoritative).
- What exists: `docs/FEATURE-LEDGER.md`, derived from `docs/requirements.csv`; row evidence stays in the CSV.
- Why: `docs/DECISIONS.md` and `docs/adr/`.
- What is specified: `docs/spec/`, start at `00-index.md`. Post-Milestone-4 text is in `docs/POSSIBLE.md`, which no build reads.
- How we got here: `docs/handoff.md` (chronological; this file replaces it as first read).

Checks:

- `python3 scripts/check-split-spec.py` — the split spec matches its masters.
- `cargo test -p darkhold-app --test wasm_gate` — the §55.6 WASM gate stays recorded.
- `cargo test --workspace` — the suite.
