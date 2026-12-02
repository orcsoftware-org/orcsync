# ADR-0004: Typed Rust ↔ Dart Management Contract Codegen & Round-Trip Verification

- **Status**: Implemented (Phases 1–4)
- **Date**: 2026-12-01
- **Related Specifications**: [core.md](../core.md), [app.md](../app.md), [0004-maintainability-refactor-plan.md](../plans/0004-maintainability-refactor-plan.md)
- **Implementation Plan**: [0004-management-contract-codegen-and-verification-plan.md](../plans/0004-management-contract-codegen-and-verification-plan.md)

---

## 1. Context

Orcsync intentionally routes **both** platforms through a single JSON management wire protocol owned by `orcsync-core`:
- **Linux desktop**: `DesktopIpcBackend` sends 4-byte length-prefixed JSON `AuthenticatedManagementEnvelope` frames over loopback TCP to `orcsync-daemon`.
- **Android**: `AndroidCoreBackend` passes the same JSON strings into `liborcsync_core.so` (`orcsync_core_execute_json`) via a persistent Dart FFI worker isolate pool.

This unified protocol is a major architectural strength, **but the boundary between Rust and Dart currently has zero compile-time or automated contract verification**. As of `v0.2.0`:
- `orcsync-core/src/management.rs` defines **74 `ManagementRequest` variants** and **~60 `ManagementResponse` variants**.
- `orcsync-app/lib/models/orcsync_models.dart` contains **1,378 LOC** of hand-written `fromJson` parsing across 29 DTO classes.
- `orcsync-app/lib/state/app_controller.dart` builds raw `'cmd': '...'` string-keyed maps across ~80 call sites and parses untyped `Map<String, dynamic>` responses inline.
- Every new feature pays a 4-place manual choreography tax (Rust enum/struct → Dart raw request map → Dart hand-written `fromJson` DTO → hand-written JSON stubs in Flutter tests), inflating commit sizes and making field renames or default-value drift invisible until runtime.

At the same time, an audit of `orcsync-core/src/management.rs` and `orcsync-core/src/domain.rs` confirms:
- **Zero** hand-written `impl Serialize` / `impl Deserialize` implementations exist on management wire types.
- All wire types use a small, uniform subset of standard `serde` derive attributes (`transparent`, `rename_all = "snake_case"`, internally tagged `tag = "cmd" | "status"`, adjacently tagged `tag = "..." , content = "..."`, `default`, and `skip_serializing_if`).

### Architectural Alternatives Considered

| Option | Summary | Trade-offs | Decision |
| --- | --- | --- | --- |
| **A. Golden Round-Trip Tests + Manual Dart DTOs** | Rust emits golden JSON fixtures for every request/response; Flutter tests assert manual `fromJson` parses them. | Zero codegen tooling and catches drift in tests, **but** preserves ~1,300+ LOC of manual Dart wire parsing and ongoing per-feature boilerplate. | Partially adopted (verification gate) |
| **B. Pure Schema Codegen (`schemars` → Dart)** | Export JSON Schema from Rust and generate Dart DTOs + API client, trusting schema parity. | Eliminates manual Dart wire boilerplate and catches breaking changes in `flutter analyze`, **but** introduces a real abstraction risk: `schemars` or the custom generator can subtly disagree with real `serde_json` output (e.g., internally-tagged newtype variants like `Diagnostics(AgentDiagnosticsReport)` or `#[serde(default)]` nullability). | Insufficient alone |
| **B+ (Selected): Schema Codegen + Thin Real-`serde_json` Round-Trip Gate** | Generate Dart wire DTOs and a typed `OrcsyncApiClient` from Rust `schemars` schema **AND** gate every build with an exhaustive real-`serde_json` round-trip test between Rust and the generated Dart code. | Cuts ongoing wire boilerplate to near-zero, gives immediate `flutter analyze` feedback on Rust changes, preserves Desktop TCP + Android FFI parity, and **eliminates generator-trust risk** by proving real `serde_json` bytes round-trip through generated Dart code. | **Selected** |
| **C. `flutter_rust_bridge` (FRB)** | Full Rust↔Dart FFI codegen. | Poor fit for Linux desktop, which deliberately communicates with an out-of-process `orcsync-daemon` over loopback TCP IPC; would split Desktop and Android onto divergent APIs. | Rejected |

---

## 2. Decision Summary

| # | Area | Decision | Scope |
| --- | --- | --- | --- |
| **D1** | Single Source of Truth in Rust (`contract-schema` feature) | Derive `schemars::JsonSchema` on `ManagementRequest`, `ManagementResponse`, and all referenced wire DTOs behind an optional Cargo feature `contract-schema` so normal release binaries (`orcsync-daemon`, `liborcsync_core.so`) pay **zero** extra compile-time or binary-size overhead. Restrict wire types to a strict, documented `serde` attribute subset. | `orcsync-core/Cargo.toml`, `orcsync-core/src/domain.rs`, `orcsync-core/src/management/` |
| **D2** | Checked-In Schema & Golden Artifacts | Generate deterministic `spec/contracts/management.schema.json` and `spec/contracts/management_golden.json` from a Rust helper binary/tool (`--features contract-schema`) whose `match` over all `ManagementRequest` and `ManagementResponse` variants is compiler-checked for exhaustiveness. | `orcsync-core`, `spec/contracts/` |
| **D3** | Minimal, Repo-Owned Dart Generator | Build a small, strict Dart generator (`orcsync-app/tool/gen_contracts.dart`, zero external dependencies beyond Dart SDK) that reads `management.schema.json`, fails loudly on unsupported schema constructs, and emits `lib/models/generated/wire_models.g.dart` and `lib/backend/generated/orcsync_api_client.g.dart` (formatted with `dart format`). | `orcsync-app/tool/gen_contracts.dart`, `orcsync-app/lib/*/generated/` |
| **D4** | Clean Separation of Generated Wire DTOs vs. Hand-Written UI Helpers | Never edit `*.g.dart` files by hand and never embed Flutter UI concerns into generated DTOs. Keep `ErrorTranslator`, `FriendlyError`, display formatting, and UI convenience extensions in slim hand-written files (`lib/models/ui_helpers.dart` / Dart `extension`s on generated DTOs). | `orcsync-app/lib/models/` |
| **D5** | Exhaustive Real-`serde_json` Round-Trip Verification Gate | Eliminate codegen abstraction risk with two automated checks: (1) Flutter test parses **every** Rust-emitted response in `management_golden.json` via generated Dart `fromJson` and emits Dart-serialized requests for every command; (2) Rust test parses every Dart-serialized request back through real `serde_json::from_str::<ManagementRequest>` and asserts exact structural equivalence. | `orcsync-core/tests/`, `orcsync-app/test/` |
| **D6** | `Makefile` Drift & Verification Targets | Add `make gen-contracts` (regenerates schema, golden fixtures, and Dart `*.g.dart`) and `make check-contracts` (verifies zero drift + runs round-trip verification), wired into `make check`. | `Makefile` |

---

## 3. Detailed Decisions

### D1. Feature-Gated `schemars` & Strict Wire `serde` Subset

1. Add exact-pinned `schemars` as an **optional** dependency in `orcsync-core/Cargo.toml` under feature `contract-schema = ["dep:schemars"]`.
2. Annotate wire types with `#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]`.
   - Default builds (`cargo build --release --bin orcsync-daemon`, `make android-core`) do **not** enable `contract-schema`, keeping release binary size and Android NDK compile times untouched.
3. **Allowed `serde` constructs on management wire types** (enforced by generator fail-fast validation and code review):
   - Structs with named fields (`snake_case`).
   - Newtype wrappers with `#[serde(transparent)]` (emitted as the inner primitive type, e.g., `String` for `DeviceId`, `ContractId`, `ContentDigest`).
   - Simple enums with `#[serde(rename_all = "snake_case")]`.
   - Internally tagged enums (`#[serde(tag = "cmd" | "status", rename_all = "snake_case")]`) with unit, struct, or single-struct newtype variants (e.g., `Diagnostics(AgentDiagnosticsReport)`).
   - Adjacently tagged enums (`#[serde(tag = "...", content = "...", rename_all = "snake_case")]`).
   - Field defaults (`#[serde(default)]`, `#[serde(default = "...")]`, `#[serde(skip_serializing_if = "...")]`).
   - **Disallowed** on management wire types: untagged enums (`#[serde(untagged)]`), custom manual `Serialize`/`Deserialize`, or non-JSON-object maps with non-string keys.

### D2. Deterministic Schema & Exhaustive Golden Fixture Export

A dedicated Rust tool target (e.g., `orcsync-core/src/bin/export_contracts.rs`, gated with `required-features = ["contract-schema"]`) writes two deterministic, sorted-key JSON files under `spec/contracts/`:

1. `spec/contracts/management.schema.json`:
   - Root schema containing `ManagementRequest`, `ManagementResponse`, `AuthenticatedManagementEnvelope`, and all reachable definitions.
2. `spec/contracts/management_golden.json`:
   - Contains a canonical example for **every** `ManagementRequest` variant and **every** `ManagementResponse` variant (including `Error(CoreError)` and populated `Some(...)` + empty/default `None` cases where applicable), serialized through real `serde_json::to_value`.
   - Uses an exhaustive Rust `match` helper over `ManagementRequest` and `ManagementResponse` so adding a new Rust variant without adding a golden sample fails `cargo check --features contract-schema` at compile time.

### D3. Repo-Owned Dart Generator (`orcsync-app/tool/gen_contracts.dart`)

Why a repo-owned Dart script instead of a heavy third-party codegen ecosystem (`build_runner` + `freezed` + `json_serializable`)?
- Zero extra `pubspec.yaml` dependencies or `build_runner` slowdowns.
- Runs in <1 second using the Dart SDK already required by `orcsync-app`, and invokes `dart format` directly on its output.
- Explicitly understands Orcsync's internally-tagged `cmd`/`status` envelope and generates **both** DTOs and a typed `OrcsyncApiClient` in one pass.
- **Fail-loud rule**: If `management.schema.json` contains an unsupported JSON Schema construct (`not`, `patternProperties`, arbitrary `anyOf` beyond nullable `T | null`, etc.), the generator exits non-zero with the offending definition path rather than silently emitting `dynamic`.

Generated outputs (committed to git with a `// GENERATED CODE - DO NOT MODIFY BY HAND` banner):
1. `orcsync-app/lib/models/generated/wire_models.g.dart`
   - Immutable Dart classes with `const` constructors, typed fields, `fromJson(Map<String, dynamic>)`, and `toJson()` for all wire records and enums.
   - Safe numeric coercion (`(v as num).toInt()`) and explicit null/default handling matching Rust `#[serde(default)]`.
2. `orcsync-app/lib/backend/generated/orcsync_api_client.g.dart`
   - Wraps `OrcsyncBackend` (preserving Desktop IPC & Android FFI abstraction untouched).
   - Exposes one strongly-typed method per `ManagementRequest` variant (e.g., `Future<AgentDiagnosticsReportDto> getDiagnostics()`, `Future<DefaultDestinationRootResponse> setDefaultDestinationRoot({required String destinationRoot})`).
   - Automatically checks `resp['status'] == 'error'` and throws `OrcsyncBackendException`, and validates that `resp['status']` matches the expected response tag (throwing a clear `FormatException` / `OrcsyncBackendException` on unexpected status rather than silently returning defaults).

### D4. Hand-Written UI Layer Stays Thin & Separate

- Generated types carry pure wire data only.
- Existing UI helpers (`OrcsyncBackendException`, `FriendlyError`, `ErrorTranslator`, `LogLevel`, `LogLineModel`, and computed display helpers like `ContractModel.isIncoming`, `MigrationJobModel.isActive`, formatting helpers) live in slim hand-written files (`lib/models/orcsync_errors.dart`, `lib/models/wire_extensions.dart`) using Dart `extension` methods on the generated DTOs.
- No generated file ever imports `package:material_ui/material_ui.dart` or Flutter widgets.

### D5. Exhaustive Real-`serde_json` Round-Trip Verification Gate

To make codegen bugs impossible to hide:
1. **Rust → Dart verification** (`orcsync-app/test/contract_roundtrip_test.dart`):
   - Loads `../spec/contracts/management_golden.json`.
   - For every response entry, asserts the generated response parser deserializes the real Rust `serde_json` payload without throwing and preserves non-null fields / status tags.
   - For every request entry, constructs the request via the generated Dart request builder / `OrcsyncApiClient` (using a capturing mock `OrcsyncBackend`), compares its JSON shape against the Rust-serialized golden request, and verifies every required field & `cmd` tag matches.
2. **Dart → Rust verification** (`orcsync-core/tests/contract_roundtrip_tests.rs`):
   - Verifies that every golden request payload deserializes cleanly through `serde_json::from_str::<ManagementRequest>` and every golden response deserializes cleanly through `serde_json::from_str::<ManagementResponse>`.
   - Optionally validates Dart-emitted request fixtures (written to a temp file during `make check-contracts`) directly through `serde_json::from_str::<ManagementRequest>`.

### D6. `Makefile` Targets & Drift Detection

- `make gen-contracts`:
  1. Runs `cd orcsync-core && cargo run --features contract-schema --bin export_contracts` → updates `spec/contracts/management.schema.json` and `spec/contracts/management_golden.json`.
  2. Runs `cd orcsync-app && dart run tool/gen_contracts.dart` → updates `lib/models/generated/wire_models.g.dart` and `lib/backend/generated/orcsync_api_client.g.dart`.
- `make check-contracts`:
  1. Re-runs generation into a temporary directory (or checks `--verify` mode) and fails with a clear diff if any checked-in schema/golden/`*.g.dart` file is out of date.
  2. Runs the Rust and Flutter contract round-trip tests.
- `make check` includes `check-contracts` alongside `analyze` and `test`.

---

## 4. Sequencing & Consequences

### Recommended Sequencing
Implement [0004-maintainability-refactor-plan.md](../plans/0004-maintainability-refactor-plan.md) **first** (at least Phases 1, 2, and 4) so that:
- `ManagementRequest` / `ManagementResponse` / DTOs are isolated in `orcsync-core/src/management/types.rs` instead of a 4,100-line monolith.
- Flutter tests share one unified fake backend rather than 5 separate stubs.

### Positive Consequences
- Adding a new management command becomes a **single Rust edit + `make gen-contracts`**, eliminating ~100–300 LOC of manual Dart JSON plumbing per feature.
- Renaming or changing any wire field produces immediate compile-time errors in `flutter analyze`.
- Real `serde_json` round-trip verification eliminates silent generator/schema divergence.
- Release builds (`orcsync-daemon` and Android `liborcsync_core.so`) incur zero extra dependencies or binary bloat.

### Trade-offs & Mitigations
- **Small custom generator to maintain** (`~300–450 LOC` of Dart): Mitigated by keeping the supported `serde` subset tiny, failing fast on unknown schema shapes, and testing every single variant against real `serde_json` output.
- **One-time migration effort in `AppController` & screens**: Handled incrementally in dedicated phases (see [Plan 0004](../plans/0004-management-contract-codegen-and-verification-plan.md)) with zero behavioral changes per commit.
