---
name: "Orcsync Specs, ADRs & Changelog"
description: "Use when writing or updating specifications in spec/, Architecture Decision Records (ADRs), implementation plans, design prompts, or CHANGELOG.md."
applyTo: "spec/**, CHANGELOG.md"
---

# Orcsync Spec, ADR & Changelog Guidelines

## Document Structure (`spec/`)

- `spec/core.md` — Normative Rust core specification (`MUST` / `SHOULD` / `MAY`). Retains protocol terms like *bilateral contract* for precision.
- `spec/app.md` — End-user Flutter app (`orcsync-app`) UX, 4-tab IA, and platform specification. Strictly forbids `"Archive"` in user-facing copy (ADR-0001 D1).
- `spec/adr/NNNN-slug.md` — Numbered Architecture Decision Records with Status, Date, Context, Decision Summary table (`D1`, `D2`, ...), Detailed Decisions, and cross-links to specs and originating `spec/prompts/YYYY-MM-DD.md`.
- `spec/plans/NNNN-slug-plan.md` — Incremental, independently testable phased implementation plan listing exact files to create/modify, SQLite migrations, algorithms, and verification criteria.
- `spec/prompts/YYYY-MM-DD.md` — Field testing reports, bug notes, and raw design input (with optional screenshots in `spec/prompts/YYYY-MM-DD/`).

## Keeping Knowledge Synchronized

- When an ADR moves from `Proposed` to `Accepted` or `Implemented`, update:
  1. The ADR header status and relevant sections of `spec/core.md` / `spec/app.md`.
  2. `CHANGELOG.md` with concise bullet summaries of shipped changes and verification results.
  3. `AGENTS.md` (roadmap table) and `docs/agent/*.md` (`architecture.md`, `schemas-and-contracts.md`, `gotchas-and-history.md`) so future sessions start with accurate compressed context.
