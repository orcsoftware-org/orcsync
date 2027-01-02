.DEFAULT_GOAL := help

REBUILD ?= 0
INSTANCE ?=
DISPLAY_NAME ?=
DATA_DIR ?=

CORE_BUILD_FLAGS := $(if $(filter 1 true yes,$(REBUILD)),--rebuild,)

.PHONY: help check test test-core test-app analyze gen-contracts check-contracts daemon run-linux linux-package windows-package windows-msix macos-package android-core android-apk android-aab clean-android-core clean-debug

help: ## Show available targets
	@echo "ORCSync build & development targets:"
	@grep -E '^[a-zA-Z0-9_-]+:.*##' $(MAKEFILE_LIST) | awk 'BEGIN {FS = ":.*## "}; {printf "  make %-20s %s\n", $$1, $$2}'

check: analyze check-contracts test ## Run static analysis, contract drift/round-trip checks, and all tests

test: test-core test-app ## Run Rust core and Flutter app test suites

test-core: ## Run orcsync-core Rust tests
	cd orcsync-core && cargo test

test-app: daemon ## Run orcsync-app Flutter tests (ensures release orcsync-daemon exists for e2e tests)
	cd orcsync-app && flutter test

analyze: ## Run flutter analyze on orcsync-app
	cd orcsync-app && flutter analyze

gen-contracts: ## Export Rust management schema/goldens and regenerate Dart wire DTOs & API client
	cd orcsync-core && cargo run --features contract-schema --bin export_contracts
	cd orcsync-app && dart run tool/gen_contracts.dart

check-contracts: ## Verify zero drift in contract schema/goldens/Dart codegen and run round-trip tests
	cd orcsync-core && cargo run --features contract-schema --bin export_contracts -- --check
	cd orcsync-app && dart run tool/gen_contracts.dart --check
	cd orcsync-core && cargo test --test contract_roundtrip_tests
	cd orcsync-app && flutter test test/contract_roundtrip_test.dart

daemon: ## Build release orcsync-daemon binary for Linux desktop
	cd orcsync-core && cargo build --release --bin orcsync-daemon

run-linux: ## Build (if stale) and run Linux desktop app (optional: REBUILD=1 INSTANCE=node-a DISPLAY_NAME="PC A")
	./scripts/run-ubuntu-instance.sh $(CORE_BUILD_FLAGS) $(INSTANCE) $(if $(DISPLAY_NAME),"$(DISPLAY_NAME)",) $(if $(DATA_DIR),"$(DATA_DIR)",)

linux-package: ## Build portable Linux x86_64 zip bundle into dist/linux/ (optional: REBUILD=1)
	./scripts/package-linux.sh $(CORE_BUILD_FLAGS)

windows-package: ## Build portable Windows x86_64 zip bundle into dist/windows/ (run on Windows; optional: REBUILD=1)
	pwsh -File ./scripts/package-windows.ps1 $(if $(filter 1 true yes,$(REBUILD)),-Rebuild,)

windows-msix: ## Build Microsoft Store MSIX package into dist/windows/ (run on Windows; requires ORCSYNC_MSIX_* env vars)
	pwsh -File ./scripts/package-windows-msix.ps1 $(if $(filter 1 true yes,$(REBUILD)),-Rebuild,)

macos-package: ## Build portable macOS universal zip bundle into dist/macos/ (run on macOS; optional: REBUILD=1)
	./scripts/package-macos.sh $(CORE_BUILD_FLAGS)

android-core: ## Cross-compile liborcsync_core.so (arm64-v8a) into orcsync-app jniLibs (optional: REBUILD=1)
	./scripts/build-android-core.sh --core-only $(CORE_BUILD_FLAGS)

android-apk: ## Build Android native core (if stale) and release APK into dist/android/ (optional: REBUILD=1)
	./scripts/build-android-core.sh $(CORE_BUILD_FLAGS)

android-aab: ## Build Android native core (if stale) and signed Play Store AAB into dist/android/ (optional: REBUILD=1)
	./scripts/build-android-core.sh --aab $(CORE_BUILD_FLAGS)

clean-android-core: ## Remove generated Android jniLibs native binaries
	rm -rf orcsync-app/android/app/src/main/jniLibs

clean-debug: ## Remove Cargo debug/test build artifacts (keeps release daemon & Android builds)
	rm -rf orcsync-core/target/debug
