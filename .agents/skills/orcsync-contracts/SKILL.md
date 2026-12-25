---
name: Orcsync Contracts Codegen & Verification
description: Regenerate and verify Rust schemars -> Dart wire DTOs and OrcsyncApiClient without contract drift (ADR-0004)
---

# Orcsync Contracts Codegen & Verification

Use this skill whenever modifying `ManagementRequest`, `ManagementResponse`, or any management IPC wire types in `orcsync-core/src/management/`.

## Single Source of Truth Pipeline (ADR-0004)
1. Rust `orcsync-core` exports JSON schemas and golden payloads using feature `contract-schema` (`export_contracts` binary).
2. `orcsync-app/tool/gen_contracts.dart` generates:
   - `orcsync-app/lib/models/generated/wire_models.g.dart`
   - `orcsync-app/lib/backend/generated/orcsync_api_client.g.dart`
3. Round-trip tests verify Rust `serde_json` and Dart serialization match bit-for-bit.

## Windows PowerShell Commands

### Regenerate Contracts (`make gen-contracts`)
```powershell
Push-Location orcsync-core
cargo run --features contract-schema --bin export_contracts
if ($LASTEXITCODE -ne 0) { Pop-Location; exit $LASTEXITCODE }
Pop-Location

Push-Location orcsync-app
dart run tool/gen_contracts.dart
Pop-Location
```

### Verify Zero Drift & Round-Trip (`make check-contracts`)
```powershell
Push-Location orcsync-core
cargo run --features contract-schema --bin export_contracts -- --check
if ($LASTEXITCODE -ne 0) { Pop-Location; exit $LASTEXITCODE }
Pop-Location

Push-Location orcsync-app
dart run tool/gen_contracts.dart --check
if ($LASTEXITCODE -ne 0) { Pop-Location; exit $LASTEXITCODE }
Pop-Location

Push-Location orcsync-core
cargo test --test contract_roundtrip_tests
if ($LASTEXITCODE -ne 0) { Pop-Location; exit $LASTEXITCODE }
Pop-Location

Push-Location orcsync-app
flutter test test/contract_roundtrip_test.dart
Pop-Location
```

## Rules
- **Never hand-edit** `*.g.dart` files under `lib/models/generated/` or `lib/backend/generated/`.
- **Never add** raw `backend.sendCommand({'cmd': ...})` calls in `lib/state/` or `lib/screens/`—always go through `OrcsyncApiClient`.
- Keep `.fromDto()` adapters in `orcsync-app/lib/models/orcsync_models.dart` and typed UI error helpers in `orcsync-app/lib/models/orcsync_errors.dart`.
