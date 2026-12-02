# Implementation Plan — ADR-0004: Typed Rust ↔ Dart Management Contract Codegen & Verification

- **ADR**: [0004-management-contract-codegen-and-verification.md](../adr/0004-management-contract-codegen-and-verification.md)
- **Prerequisite**: Complete at least Phases 2 and 4 of [0004-maintainability-refactor-plan.md](./0004-maintainability-refactor-plan.md) (so management wire types live cleanly in `orcsync-core/src/management/types.rs` and Flutter tests share one fake backend).
- **Commit Rule**: Commit and verify (`make check`) each phase independently with zero unrelated feature changes.

---

## Phase Overview

| Phase | Scope | Deliverable & Independent Verification |
| --- | --- | --- |
| **Phase 1** | Rust `contract-schema` feature, schema exporter & exhaustive golden fixtures | Optional `schemars` derives on wire types; `export_contracts` binary generating `spec/contracts/management.schema.json` + `management_golden.json`; Rust exhaustiveness & round-trip tests green; default release builds unaffected. |
| **Phase 2** | Repo-owned Dart codegen + real-`serde_json` round-trip verification gate | `orcsync-app/tool/gen_contracts.dart` emitting `wire_models.g.dart` + `orcsync_api_client.g.dart`; `contract_roundtrip_test.dart` passing for 100% of variants; `make gen-contracts` & `make check-contracts` green. |
| **Phase 3** | Incremental migration of `AppController` & screens onto `OrcsyncApiClient` and generated DTOs | Replace raw `sendCommand({'cmd': ...})` maps and hand-written `fromJson` DTOs in `orcsync_models.dart` with generated DTOs + thin `wire_extensions.dart` UI helpers; all existing Flutter widget/unit tests green. |
| **Phase 4** | Unified typed test fake & `make check` enforcement | Upgrade shared `FakeOrcsyncBackend` to construct responses from typed generated DTOs (`toJson()`), eliminating raw hand-written JSON test fixtures; wire `check-contracts` into `make check`. |

---

## Phase 1: Rust Schema & Exhaustive Golden Fixture Export

### Files to Create / Modify
- `orcsync-core/Cargo.toml`:
  - Add optional exact-pinned `schemars` dependency (matching `edition = "2024"`, MSRV `1.85`) and feature `contract-schema = ["dep:schemars"]`.
  - Register `[[bin]] name = "export_contracts"`, `path = "src/bin/export_contracts.rs"`, `required-features = ["contract-schema"]`.
- `orcsync-core/src/domain.rs`, `src/persistence/records.rs`, `src/contracts.rs`, `src/identity.rs`, `src/routing.rs`, `src/migration/types.rs`, `src/transfer/progress.rs`, `src/management/types.rs`:
  - Add `#[cfg_attr(feature = "contract-schema", derive(schemars::JsonSchema))]` to every type reachable from `ManagementRequest`, `ManagementResponse`, and `AuthenticatedManagementEnvelope`.
  - Verify `#[serde(transparent)]` ID newtypes (`DeviceId`, `ContractId`, `CollectionId`, `FileId`, `VersionId`, `DeliveryId`, `ArchiveEntryId`, `TokenId`, `ContentDigest`, etc.) emit clean `string` schemas.
- `orcsync-core/src/bin/export_contracts.rs` *(new)*:
  - Exports deterministic sorted-key `spec/contracts/management.schema.json`.
  - Exports `spec/contracts/management_golden.json` containing real `serde_json` samples for **every** `ManagementRequest` and `ManagementResponse` variant, guarded by exhaustive `match` functions (`assert_all_requests_covered`, `assert_all_responses_covered`) so adding a Rust variant without updating the golden table fails compilation.
  - Supports `--check` flag to verify checked-in files match freshly generated output without rewriting.
- `orcsync-core/tests/contract_roundtrip_tests.rs` *(new)*:
  - Verifies every golden request deserializes cleanly via `serde_json::from_str::<ManagementRequest>` and every golden response deserializes cleanly via `serde_json::from_str::<ManagementResponse>`.
  - Verifies every `ManagementRequest` variant appears in `management_golden.json` and every `ManagementResponse` variant appears in `management_golden.json`.

### Phase 1 Verification
- `cd orcsync-core && cargo test` (default features — proves zero impact on normal builds).
- `cd orcsync-core && cargo test --features contract-schema --test contract_roundtrip_tests`.
- `cd orcsync-core && cargo build --release --bin orcsync-daemon` (default features, no `schemars` linked).

---

## Phase 2: Minimal Dart Generator & Cross-Language Round-Trip Gate

### Files to Create / Modify
- `orcsync-app/tool/gen_contracts.dart` *(new, target ~350–450 LOC)*:
  - Parses `../spec/contracts/management.schema.json` using `dart:convert` (zero third-party packages).
  - Fails loudly (non-zero exit with definition path) if any unsupported schema keyword or ambiguous union appears.
  - Maps the exact 5 Rust serde patterns to idiomatic null-safe Dart:
    - Named structs → immutable `final class ...Dto` with `const` constructor, `factory .fromJson(Map<String, dynamic>)`, and `Map<String, dynamic> toJson()`.
    - Simple `snake_case` enums → Dart `enum` with `wireValue` and `fromWire(String)`.
    - Internally tagged `ManagementRequest` (`cmd`) → typed methods on `OrcsyncApiClient` (one method per command, e.g., `getDiagnostics()`, `setDefaultDestinationRoot(...)`, `targetApproveContract(...)`).
    - Internally tagged `ManagementResponse` (`status`) → sealed response hierarchy (`sealed class ManagementResponseDto`) + per-command typed unwrapping in `OrcsyncApiClient` that throws `OrcsyncBackendException` on `status == 'error'`.
    - Adjacently tagged enums (`policy`/`value`, `kind`/`value`, `policy`/`zone`) → sealed Dart classes with `fromJson`/`toJson`.
  - Supports `--check` mode (compares generated text against checked-in `*.g.dart` and fails on drift).
  - Runs `dart format` on emitted files so formatting is deterministic.
- `orcsync-app/lib/models/generated/wire_models.g.dart` *(generated)*
- `orcsync-app/lib/backend/generated/orcsync_api_client.g.dart` *(generated)*
- `orcsync-app/test/contract_roundtrip_test.dart` *(new)*:
  - Loads `../spec/contracts/management_golden.json`.
  - Asserts `ManagementResponseDto.fromJson(entry)` succeeds for **100%** of Rust-emitted response variants and round-trips cleanly via `toJson()`.
  - Invokes every generated `OrcsyncApiClient` method against a recording `OrcsyncBackend` and verifies the emitted `cmd` and JSON payload keys/types match the Rust golden requests.
- `Makefile`:
  - Add `gen-contracts` and `check-contracts` targets.

### Phase 2 Verification
- `make gen-contracts`
- `make check-contracts` (must pass cleanly with zero drift)
- `make analyze && make test-app`

---

## Phase 3: Migrate `AppController` & Screens to `OrcsyncApiClient` and Generated DTOs

Keep this phase strictly mechanical—no UI redesign or behavioral changes. (If the diff exceeds ~1,500 LOC, split Phase 3 into 3a: read/query DTOs and 3b: mutation/command calls.)

### Files to Create / Modify
- `orcsync-app/lib/models/orcsync_errors.dart` *(new)*:
  - Move `OrcsyncBackendException`, `FriendlyError`, `ErrorTranslator`, `LogLevel`, and `LogLineModel` out of `orcsync_models.dart`.
- `orcsync-app/lib/models/wire_extensions.dart` *(new)*:
  - Move UI-only computed getters/helpers (e.g., `isIncoming`, `isActive`, `isExpired`, progress formatting) into Dart `extension` blocks on the generated wire DTOs.
- `orcsync-app/lib/models/orcsync_models.dart`:
  - Re-export generated wire DTOs + `orcsync_errors.dart` + `wire_extensions.dart` (or replace hand-written DTO classes cleanly so existing imports stay minimal and readable). Target reduction: **~1,378 LOC → <250 LOC** of hand-written code.
- `orcsync-app/lib/state/app_controller.dart`:
  - Hold an `OrcsyncApiClient` wrapping `backend`.
  - Replace raw `backend.sendCommand({'cmd': ...})` calls and inline `Map<String, dynamic>` parsing with typed `api.<command>(...)` calls.
- Affected screens (`sync_screen.dart`, `contract_detail_screen.dart`, `devices_screen.dart`, `approve_contract_screen.dart`, `files_screen.dart`, `settings_screen.dart`, `preset_editor_screen.dart`, `file_types_screen.dart`, `new_sync_wizard.dart`):
  - Update field names/types only where generated DTO names differ slightly (prefer keeping generated names ergonomic via consistent naming rules in `gen_contracts.dart`).

### Phase 3 Verification
- `make check` (`analyze`, `test-core`, `test-app`, `check-contracts`) all passing with zero regressions.
- Verify no raw `sendCommand({'cmd':` calls remain in `orcsync-app/lib/state/` or `orcsync-app/lib/screens/` (except inside `OrcsyncApiClient` and low-level `OrcsyncBackend.cancelActiveTransfers()`).

---

## Phase 4: Typed Test Fake Upgrade & Final Enforcement

### Files to Modify
- `orcsync-app/test/helpers/fake_orcsync_backend.dart`:
  - Replace raw canned JSON maps in the shared fake backend with typed generated DTOs serialized via `.toJson()` (so even Flutter test fixtures break at compile time if Rust changes a field!).
- `Makefile`:
  - Wire `check-contracts` into `make check` (`check: analyze check-contracts test`).
- Documentation updates:
  - Mark ADR-0004 as `Implemented` in `spec/adr/0004-management-contract-codegen-and-verification.md` and `AGENTS.md`.
  - Update `docs/agent/architecture.md`, `docs/agent/schemas-and-contracts.md`, `.github/instructions/flutter-app.instructions.md`, and `CHANGELOG.md`.

### Phase 4 Verification
- `make check` passes cleanly.
- Intentional drift smoke test (temporarily edit a field in Rust without regenerating → confirm `make check-contracts` fails loudly, then revert).
