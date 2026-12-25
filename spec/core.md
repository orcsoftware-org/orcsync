# Orcsync Rust Core Specification

Status: Proposed implementation baseline (v2 evolution — see [ADR-0001](./adr/0001-design-evolution-v2.md))

## 1. Purpose

The Rust core implements an autonomous, direct peer-to-peer file sharing and sync agent shared by applications for Ubuntu, Windows, macOS, and Android. Each agent owns its configuration, credentials, SQLite database, source access, receiving policies, and immutable received-file storage.

Agents cooperate through explicitly approved bilateral contracts. The source initiates transfers; the target validates and stores them under its own private local organization rules. No central coordinator, cloud relay, or shared database is required.

Normative terms: **MUST** is required for correctness; **SHOULD** is the default unless a documented platform constraint prevents it; **MAY** is optional.

## 2. Scope

### Included

- Incremental ingestion of new files and detected modifications into immutable received storage.
- Multiple source collections and mappings within a contract.
- Private target-local routing based on paths, names, filesystem metadata, embedded media metadata, user-configurable file-type (category) mappings, and peer/sync context.
- Local indexing, durable change journals, resumable multi-gigabyte streaming delivery, and independent contract progress.
- LAN discovery, ergonomic explicit pairing (`v2` compact QR/invite + LAN numeric verification), authenticated transport, and streamlined bilateral contract negotiation.
- Receiving-capability negotiation and runtime permission checks.
- Received-file catalog queries and retrieval/export of committed entries.
- Restart recovery, database migrations, diagnostics, and platform adapter interfaces.

### Excluded

- Propagation of source deletions to received storage.
- Bidirectional folder synchronization or conflict merging.
- Content classification, OCR, face recognition, and other semantic content analysis.
- Cloud coordination, database replication, and Internet relay infrastructure.
- Filesystem snapshots or a guarantee of capturing every intermediate file edit.
- GUI rendering and native operating-system lifecycle implementation.
- Automatic pruning, garbage collection of committed content, and cross-node cascading replication in the initial release.

Parsing EXIF, container, or MIME metadata is metadata extraction, not semantic content analysis, and is in scope.

## 3. Behavioral guarantees

1. Source disappearance, deletion, or permission loss MUST NOT delete committed received entries.
2. Each successfully captured source version produces an immutable logical received entry for each accepting contract mapping.
3. Retries of the same delivery MUST NOT create duplicate logical entries.
4. Equal content MAY share stored bytes, but MUST retain distinct provenance where it represents distinct entries.
5. A transfer is acknowledged as committed only after its content and catalog record satisfy the target's advertised durability requirements.
6. The source advances durable delivery progress only after processing that acknowledgement.
7. An accepted contract MUST NOT silently change bilateral consent or weaken agreed durability/acceptance guarantees when metadata, permissions, or capabilities change.
8. Nodes MAY independently pause or revoke cooperation.
9. Watchers and in-memory notifications are optimizations, never the only record of pending work.

Orcsync captures observed and successfully read versions. Files created and removed, or modified repeatedly, between observations may not be captured. The GUI/API MUST expose this limitation.

## 4. Deployment boundaries and technology

### Baseline stack

- Rust shared library for domain logic and orchestration.
- Tokio for asynchronous coordination and networking.
- SQLite through SQLx for node-local persistence and migrations.
- Serde for typed protocol and management payloads.
- HTTPS with mutual TLS using Rustls for paired peer traffic.
- BLAKE3 with an explicit algorithm identifier for content integrity and identity.
- Flutter integration through a typed bridge such as flutter_rust_bridge.

Exact crate versions MUST be pinned through the implementation's dependency policy and lockfile. Native dependencies MUST be checked against all target platforms before adoption.

### Desktop

A headless agent process owns the database and core. A separate GUI communicates through local IPC. Closing the GUI does not stop the agent. Service installation and startup are platform application responsibilities.

### Android

The app embeds the core. Kotlin supplies storage access, Keystore access, WorkManager/foreground-service lifecycle, network state, and platform discovery hooks as needed. The core MUST support bounded execution sessions, cooperative cancellation, and restart from persisted state; it MUST NOT assume permanent process residency or incoming reachability.

The GUI MUST NOT directly modify agent database tables. Only one agent instance owns a database at a time.

## 5. Logical modules

| Module | Responsibility |
| --- | --- |
| Domain | IDs, immutable records, validation rules, error types |
| Persistence | SQLite transactions, migrations, repositories, recovery state |
| Platform | Storage, credentials, lifecycle, discovery, network interfaces |
| Observation | Enumeration, incremental reconciliation, change detection |
| Metadata | Extraction, normalization, provenance, availability |
| Routing | Versioned templates, user file-type mappings, fallback rules, portable path validation |
| Contracts | Proposals, approvals, auto-activation, revisions, compatibility, local controls |
| Identity | Pairing (`v2` compact QR/SAS), peer trust, credential access, key rotation hooks |
| Protocol | Peer sessions, manifests, transfer messages, acknowledgements |
| Transfer | Staging, resumability, hashing, retries, delivery progress |
| Storage | Immutable received entries, content publication, catalog and export |
| Management | GUI/API commands, queries, presets, file types, subscriptions, audit events |

These are logical boundaries; the initial implementation need not create one crate per module. Domain and routing code SHOULD remain testable without networking or platform services.

## 6. Storage abstraction

The core MUST NOT require every storage resource to have a POSIX-style path or file descriptor.

Source adapters expose:

- Enumeration with explicit scope and completion status.
- Opaque entry references and optional provider-stable identity.
- Streaming reads and supported seek/reopen behavior.
- Metadata values and the provenance of those values.
- Current authorization and availability status.
- Optional change notifications.

Target adapters expose:

- Staging and publication mechanisms.
- Supported name/path constraints.
- Read-back/integrity and recovery behavior.
- Atomic visibility and durability guarantees as separate properties.
- Capacity information where available.

Linux, Windows, and macOS initially use ordinary filesystem adapters. Android supports relevant MediaStore and Storage Access Framework access through native adapters. Unsupported guarantees MUST be surfaced rather than emulated silently.

Application-owned storage and user-selected provider storage MUST NOT be assumed to have identical capabilities. The initial target implementation MAY support only endpoints that meet the required commit and recovery semantics; other providers can initially be source-only.

Symlinks MUST NOT be followed by default. Special files such as devices, sockets, and FIFOs are excluded. Sources are read-only from the agent's perspective.

## 7. Source collections and observation

A source collection identifies a user-authorized local root or provider collection. Multiple contracts MAY subscribe to the same collection so enumeration and metadata extraction can be shared.

Each scan has a generation and outcome: complete, partial, unavailable, permission_denied, or cancelled. A partial scan MUST NOT mark unvisited entries as confirmed absent.

The index stores at least:

- Collection ID and internal file ID.
- Provider reference and optional provider identity.
- Relative logical path and filename.
- Size and available timestamps.
- Extracted metadata, provenance, and extractor version.
- Content digest when computed.
- Last observed generation and availability state.

Size, timestamps, and provider change identifiers can select candidates for hashing. These heuristics do not prove unchanged content. Optional verification scans SHOULD be supported.

No source filesystem operations such as `list` or `read` are offered as remotely callable peer capabilities. They are internal adapter functions.

## 8. Captured versions and durable journal

Observation changes and their journal records MUST be committed in the same SQLite transaction. Events have monotonically increasing local sequence numbers.

Observation events MAY include discovery, possible modification, path change, disappearance, and access-state change. Only a successfully captured version is eligible for content delivery.

A captured version identifies immutable bytes plus observed metadata. It includes an internal version ID, collection/file provenance, original relative path, byte length, content digest, and capture information. Metadata-only changes MAY create a new logical version while reusing the same content.

For the initial implementation, capture SHOULD use a local spool: stream into a staging object while hashing, validate available pre/post-read change indicators, then persist a ready version. Spool exhaustion pauses capture with an actionable error. A captured version referenced by pending deliveries MUST NOT be evicted silently.

Adapters without reliable change detection cannot guarantee a coherent point-in-time read. Their limitations MUST be explicit; a content hash proves the bytes transferred, not that the file was unchanged throughout reading.

If a pending observation becomes unreadable before capture, record it as unavailable/missed; do not claim it was saved. A scheduling policy distinguishes observation/capture timing from delivery windows.

Each contract has independent durable delivery state. A single cursor is insufficient when deliveries complete out of order: use per-delivery records or an acknowledged contiguous watermark plus outstanding records.

Journal compaction MUST preserve outstanding work. If observation history is compacted, current-state reconciliation may replace it, but MUST NOT discard already promised captured versions.

## 9. Metadata and routing

### Metadata model

Fields distinguish supported extraction from actual presence. Values record provenance, such as filesystem mtime, EXIF capture time, media container creation time, or configured fallback.

Dates MUST preserve available offsets. Missing timezone information MUST NOT be guessed silently. Each contract declares an interpretation policy for timestamps without an offset and a calendar timezone for routing.

Metadata extraction MUST have bounded input sizes, resource limits, cancellation, and explicit failure handling. Invalid media metadata MUST NOT crash a scan or execute external content.

### Routing

The target exclusively owns routing configuration as **private, target-local storage policy**. Routing templates, destination roots, timezones, fallback rules, organization presets, and file-type mappings MUST NOT be included in the bilateral contract document or its `canonical_digest`, and MUST NOT be transmitted to the source by default.

Because routing policy is target-local, the target MAY update a contract's destination folder or routing rule locally at any time; updates apply strictly to newly arriving deliveries. Existing committed entry paths MUST NOT be recomputed or moved after template, preset, file-type, peer-name, or extractor updates.

If the receiver explicitly opts in per contract (disabled by default), the target MAY send an informational, non-binding preview string to the sender outside the contract digest.

The template language (version 2, backward-compatible with version 1) SHOULD support the following placeholders in **both directory segments and filenames**:

- Original filename, stem, and extension (`{filename}`, `{stem}`, `{ext}`).
- Original relative directory (`{rel_dir}`).
- File category resolved via user-configurable file-type mappings (`{category}`).
- Selected timestamps formatted by calendar components (`{yyyy}`, `{mm}`, `{dd}`, `{yyyy_mm}`, `{yyyy_mm_dd}`).
- Peer and sync context variables: `{peer_name}` (sanitized sending device display name), `{peer_id}` (short stable 8-char device identifier), `{sync_name}` (sanitized sync/mapping label), and `{sync_id}` (short stable sync/contract identifier).
- A content-digest suffix for collision resolution (`{digest8}`).

Example logical results:

- `PHOTO/2026-11/IMG_1234.jpg`
- `Pixel 8/2026-11/IMG_1234.jpg`
- `2026-11/Pixel 8_IMG_1234.jpg`
- `Vacation Photos/2026/IMG_1234_Pixel 8.jpg`

Dynamic context values (`{peer_name}`, `{sync_name}`) MUST pass through a deterministic path-component sanitizer before path validation: replacing path separators (`/`, `\`), NUL/control characters, and platform-forbidden characters (`<>:"|?*`) with `_`; collapsing/rejecting traversal (`..`); trimming leading/trailing spaces and dots; bounding component byte length (e.g., 64 bytes); prefixing platform-reserved names (`CON`, `NUL`, etc.); and falling back to `{peer_id}` / `{sync_id}` if sanitization produces an empty string.

Templates MUST NOT execute code, access arbitrary environment variables, or read arbitrary files. Their language version and fallback behavior belong to the target's local routing policy.

#### User-configurable file-type (category) mappings

Each node maintains a device-local **File Types Registry** mapping category labels (used by `{category}`) to lists of lowercase file extensions (without leading dot) and MIME types/prefixes (exact e.g. `image/heic` or wildcard e.g. `image/*`, matched against `ExtractedMetadata.detected_mime` or provider-reported MIME). Sensible defaults (`PHOTO`, `VIDEO`, `AUDIO`, `DOCUMENT`, with `OTHER` as the unmatched fallback) are pre-seeded and fully editable, removable, and restorable by the user.

Category resolution precedence MUST be deterministic:

1. Rule/preset-specific explicit override (if configured).
2. Device-local File Types Registry: exact extension match → exact MIME match → wildcard MIME prefix match (`type/*`).
3. Fallback category `OTHER`.

Missing metadata policy is explicit: use another named field, route to a named fallback directory, or defer/reject the entry with a reason.

Path generation MUST reject traversal, absolute paths, invalid components, and platform-reserved names. Unicode normalization, case equivalence, path lengths, and separator rules MUST be evaluated against the target's declared naming policy.

Different entries MUST NOT overwrite one another. Collision allocation uses content-derived names and, where necessary, an additional stable entry identifier, with exclusive creation/reservation. Arrival order MUST NOT cause data loss.

## 10. Identity, discovery, and authorization

Discovery uses local-network UDP/mDNS-SD and a manually configured peer-address fallback. Advertisements contain minimal identification and protocol information, not contracts, source selections, or private paths.

Discovery is not trust. Pairing requires explicit user approval and out-of-band identity verification before persisting mutual TLS trust. Established peer connections authenticate both device identities with mutual TLS.

### Ergonomic pairing protocol (`v2`)

To avoid cumbersome multi-hundred-character full-certificate copy-paste on desktop/Linux devices while preserving strong cryptographic authentication:

1. **Compact PEM-less pairing payload (`v2`)**:
   - Pairing QR codes and copyable invite URIs (`orcsync://pair?v=2&...`) MUST NOT embed the full X.509 certificate PEM.
   - Instead, a `v2` invite encodes `{endpoint, device_name, cert_fp, token}` where `cert_fp` is the 32-byte BLAKE3 fingerprint of the host's X.509 certificate and `token` (`T`) is a 128-bit cryptographically random, single-use, memory-only secret with a short TTL (default 5 minutes, immediately invalidated when the pairing session closes or upon first verification attempt).
   - Full peer certificates are exchanged during the TLS handshake and pinned only after verifying `BLAKE3(peer_tls_cert) == cert_fp`.
2. **One-way QR + channel-bound handshake (Phone ↔ Desktop)**:
   - The scanner reads the host's `v2` QR, connects over TLS, verifies `BLAKE3(host_tls_cert) == cert_fp` (blocking active LAN MitM), presents its own X.509 client certificate, and sends a channel-bound pairing proof:
     `HMAC-BLAKE3(T, "orcsync-pair-v2" || host_cert_fp || scanner_cert_fp)`.
   - The host verifies the proof in constant time, **immediately burns `T`**, and displays a mandatory 1-click confirmation prompt (`Trust` / `Reject`) showing the scanner's device name and short verification code (mitigating shoulder-surfing / photographed-QR attacks).
   - Once confirmed, both nodes persist mutual trust for the pinned certificates.
3. **LAN discovery + numeric verification (Camera-less / Desktop ↔ Desktop)**:
   - A user selects a peer discovered on LAN, triggering an ephemeral TLS handshake between the two devices.
   - Both devices derive and display an identical 6-digit Short Authentication String (SAS) / grouped verification code from `BLAKE3("orcsync-sas-v2" || sort(fp_a, fp_b))`. Trust is persisted only after explicit user confirmation on both devices.
4. **Compact manual invite fallback**:
   - When discovery or camera scanning is unavailable (e.g., cross-subnet), users can copy/paste the compact `v2` URI (~100–130 chars) and confirm the short verification code.

The deployment defaults to LAN operation and MUST NOT enable public exposure or router port forwarding automatically. Interface and peer connection policy is separate from discovery scope.

User-management credentials are node-local and separate from device credentials. Bearer management tokens MUST be scoped, revocable, protected in transit, and stored as verification hashes where applicable. Peers MUST NOT receive another node's user token.

The platform credential adapter protects private device keys using available platform facilities. Whether TLS keys can remain non-exportable depends on the selected provider and MUST be validated during feasibility work.

Local IPC authorization relies on platform access controls and, where needed, explicit credentials. Any enabled HTTP management API requires authentication and defaults to loopback binding.

## 11. Receiving capabilities

After authentication, a node advertises receiving capabilities authorized for that peer, including:

- Manifest schema version and generation.
- Supported protocol version.
- Supported metadata fields, types, and requirements.
- Transfer size/concurrency limits (`max_transfer_bytes`, defaulting to at least 100 GiB and configurable higher with 64-bit byte counters; multi-gigabyte files MUST stream in resumable chunks without full-file RAM buffering) and resume support.
- Filename/path policies.
- Available publication and durability guarantees.

Private target paths, presets, file-type registries, and routing rules are not exposed. Endpoint handles MAY be used if needed, but do not grant storage access by themselves.

Operational status, such as remaining capacity or temporary background restrictions, is distinct from implemented capability and local authorization.

Source metadata availability is described in the proposal. Receiving capabilities, source proposal, and target configuration are evaluated together; capabilities alone never authorize an upload.

Relevant capability changes increment the manifest generation. Active contracts are revalidated against their particular requirements, not invalidated indiscriminately. Temporary capacity shortages generally pause work. Loss of an agreed guarantee suspends affected transfers without silent downgrade.

## 12. Bilateral contracts

A contract revision contains only shared interoperability and consent terms:

- Stable contract ID, revision number, participating device IDs, and proposal expiry timestamp (`expires_at`, default 7 days).
- Protocol/schema versions and relevant capability requirements.
- Source-owned logical mapping IDs, selection semantics, metadata offer, scheduling constraints, and optional minimum acceptance/durability expectations.
- Target-owned acceptance limits (`max_accepted_file_bytes`, where `null`/omitted means unlimited up to the target's `max_transfer_bytes` capability) and required publication/durability guarantees.
- Canonical document digest and approval records.

Source roots, target destination roots, and target routing rules/presets/file-type mappings are stored as **private local bindings/policies** and MUST NOT be included in the bilateral contract document or `canonical_digest`. The exchanged document describes the agreed selection semantics and logical mappings, not remotely writable or disclosed target paths.

Negotiation:

1. Source persists and submits a proposal with an explicit `expires_at` deadline.
2. Target rejects it, OR configures its private local destination/routing policy, records its acceptance terms (`max_accepted_file_bytes` and guarantees), approves the completed revision, and pushes `TargetApproval` back to the source over mTLS (source also reconciles pending approvals on reconnect/foreground if it was offline).
3. Source automatically validates `TargetApproval`:
   - Verifies `contract_id`, `revision`, device IDs, and `source_mappings` match its stored proposal bit-for-bit.
   - Verifies the proposal is still `proposed` (not cancelled/revoked) and unexpired (`now < expires_at`).
   - Verifies target acceptance limits and durability guarantees satisfy the source's upfront expectations.
   - **Matching terms (default fast path)**: Source automatically persists confirmation, transitions to `Active`, and sends `ActivateAck` to target without requiring a second manual uploader approval.
   - **Downgraded / counter-proposed terms**: If the target narrowed limits or guarantees below source expectations, source enters `NeedsConfirmation` and requires explicit uploader confirmation before sending `ActivateAck`.
4. Target persists `ActivateAck`; transfers reference the resulting active agreement.

Messages are idempotent and retryable. Temporary disagreement about activation is handled by rejection/retry, never by bypassing consent. Both nodes MUST durably record the same document digest before committing transfers under it.

Use a specified canonical JSON encoding, such as RFC 8785 with a constrained schema, for document digests. Do not depend on ordinary serializer field ordering. Version 1/2 MAY exchange approvals only over authenticated mTLS sessions; detached signatures are not required and MUST NOT be improvised as a custom cryptographic scheme.

Revisions are immutable. Changed bilateral terms require a new bilateral revision. Target-local destination/routing updates do NOT require a new bilateral revision and apply only to future deliveries. Local pause and revocation do not require peer approval. Revocation is terminal for that revision; renewed cooperation requires a new revision.

To reduce ambiguity, revision activation SHOULD suspend older revisions for new commits. Existing committed entries remain unchanged. In-flight old-revision work must either commit before the activation boundary or remain staged for explicit reconciliation under the new revision.

## 13. Transfer protocol

Only the source starts ingestion sessions. The target responds to the session but does not browse the source or trigger a source scan.

A logical delivery includes:

- Stable delivery ID and captured version ID.
- Contract ID, revision, and document digest.
- Mapping ID, original relative path, and agreed metadata.
- Byte length and content digest algorithm/value.

Delivery identity MUST be persisted before transmission and reused across retries. Its target uniqueness scope includes the authenticated source and contract/mapping identity. Reusing an ID with different immutable fields is a protocol error.

Session flow:

1. Authenticate peer and identify the active contract.
2. Offer one or more immutable delivery manifests.
3. Target validates manifests and reports committed or resumable state.
4. Source sends requested remaining bytes within that source-initiated session.
5. Target verifies length/digest and publishes content and catalog records.
6. Target sends a durable commit acknowledgement.
7. Source transactionally records completion and advances eligible progress.

A resume response is not remote authority to read arbitrary source files. It refers only to already offered delivery IDs. Resume offsets/chunks MUST be bound to the staging object and validated before final commit.

At session admission, per-entry validation, and publication, check current local authorization and contract status. Revocation and commit decisions MUST be serialized so no later commit is authorized after local revocation has completed; commits already completed cannot be undone by revocation.

The target cannot prove that bytes originated from a source path named in the contract. It can validate identity, declared metadata constraints, authorized mappings, content integrity, and local storage policy.

## 14. Received storage and crash consistency

Logical entries and physical content are separate. A received entry records source identity, original path, captured version, contract revision, metadata, digest, routed path, and receipt information.

Committed content is immutable. Version 1 MUST NOT require a separate deduplicated object repository: collision-safe organized files plus a catalog are sufficient. Any later deduplication MUST preserve entry provenance and independent recovery semantics.

SQLite and the filesystem do not share a transaction. Publication therefore uses a persisted state machine such as receiving -> verified -> publishing -> committed, with idempotent recovery.

Requirements:

- No final path exposes partially received bytes where atomic visibility is promised.
- Content and required recovery metadata reach durable storage before commit acknowledgement.
- Required directory synchronization or platform-equivalent operations are performed where applicable.
- A crash between publication and catalog commit is recoverable without overwriting unrelated files.
- A crash after commit but before acknowledgement returns the prior acknowledgement on retry.
- Stale partial uploads are distinguishable from committed content and can be cleaned up under a bounded policy.

Received storage MUST have a tested catalog recovery strategy. The initial design SHOULD include durable, versioned per-entry recovery records outside SQLite containing the minimum provenance and routing data needed to rebuild the catalog. Recovery records and generated names MUST occupy reserved namespaces that incoming mappings cannot overwrite.

Atomic visibility and power-loss durability are separate capabilities. Adapters unable to honor a required guarantee MUST reject that target configuration.

## 15. SQLite persistence

Suggested entities:

- Node settings, identity references, trusted peers, management-token verifiers.
- Source collections, indexed files, scan runs, metadata records.
- Observation journal, captured versions, spool objects.
- Contract revisions, approvals, local bindings, receiver-local routing policies, local control state.
- Device-local organization presets and file-type (category) mappings.
- Deliveries, session checkpoints, staging/publication records.
- Received entries and recovery-record references.
- Operational and management audit events.

Use foreign keys, uniqueness constraints, explicit schema migrations, and short transactions. WAL mode is appropriate for supported local filesystem deployments; the database MUST NOT be placed on a network share or synchronized as a live file.

A coordinated writer SHOULD serialize state changes. Database operations MUST NOT block async executor threads. Durability settings MUST support the acknowledgement contract: WAL mode with `PRAGMA synchronous = NORMAL` is crash-safe against database corruption and satisfies the acknowledgement contract because received files and v3 recovery sidecars are durably synced on disk before SQLite commit (with startup sidecar recovery) and sender delivery retries are idempotent; clean daemon/FFI shutdown SHOULD run a best-effort `PRAGMA wal_checkpoint(PASSIVE)`.

Migration failure MUST prevent normal startup and preserve recoverable existing data. Release procedures must test upgrades from supported prior schemas.

## 16. Management interface and observability

Expose typed commands and queries for:

- Pairing (`v2` compact QR/invite generation, channel-bound pairing approval/rejection, LAN discovery SAS verification) and peer trust management.
- Source and destination selection through platform adapters.
- Contract proposal (with expiry), approval, automatic/explicit activation, rejection, pause, revocation, and deletion of disabled contracts.
- Local per-contract destination and routing policy updates (without bilateral renegotiation) plus optional opt-in layout preview sharing toggle.
- Device-local organization presets CRUD (create, edit, icon update, delete, restore defaults) and file-type (category) mappings CRUD (extensions & MIME types, restore defaults).
- Scan/capture scheduling and manual execution.
- Routing previews with actual metadata, peer/sync context, file-type resolution, and fallback explanations.
- Queue, spool, received-file catalog, per-sync received destination summaries (destination path, total committed file count, count added in the latest sync session, last sync timestamp), and per-contract progress inspection.
- Retrieval/export, retries, diagnostics, and credential revocation.

Commands require authorization and return structured, stable error codes. Event subscriptions have sequence markers and a query-based recovery path after missed notifications.

Errors distinguish unsupported capability, missing permission, unavailable source, invalid metadata, source changed, insufficient space, contract mismatch, peer unavailable, integrity failure, and internal failure. Retryable errors use bounded backoff with jitter; user-action errors remain visible instead of retrying indefinitely.

Logs MUST omit credentials and avoid disclosing file paths and metadata by default. Management audit records cover approvals, policy changes, trust changes, and revocations; this is application-level auditing, not OS-wide filesystem auditing.

## 17. Validation and delivery milestones

### A. Platform feasibility

Build the shared library on all four platforms. Demonstrate real authorized enumeration, streaming reads, local persistence, metadata extraction, cancellation, and background lifecycle integration. Validate credential and received-storage target guarantees.

### B. Local storage vertical slice

Implement scan -> capture -> metadata -> routing -> staged publication -> catalog. Verify restart recovery and routing previews without networking.

### C. Contracts and authenticated peers

Implement pairing, receiving capabilities, bilateral revisions, local controls, and validation independent of the GUI.

### D. Remote ingestion

Complete Ubuntu-to-Ubuntu ingestion, then Android-source-to-Ubuntu-target ingestion. Verify resumability, durable acknowledgements, spool pressure, and independent contract progress.

### E. Platform parity and release readiness

Add supported Windows/macOS source and target combinations, Android target endpoints where guarantees permit, packaging integration, migrations, and recovery/export tooling.

### Required tests

- Unit tests for routing, timestamp policies, canonical contract encoding, validation, and state transitions.
- Adapter contract tests for enumeration completeness and permission failures.
- SQLite constraint, migration, and restart tests.
- End-to-end tests for duplicate offers, lost acknowledgements, out-of-order completion, and revision changes.
- Fault injection at every publication boundary, including disk-full and process termination.
- Naming tests across case-sensitive/insensitive filesystems, Unicode, reserved names, and long paths.
- Source mutation, missing metadata, revoked access, removed storage, sleep/resume, and Android suspension tests.
- Bounded malformed-input tests for templates, metadata, paths, and protocol payloads.

A release is not ready until committed acknowledgements survive the supported crash model and the catalog can be recovered using the documented procedure.

## 18. Decisions to finalize during implementation

The following are intentionally not promises of version 1:

- Exact metadata field set and supported photo/video containers.
- Default schedule, spool quota, and received-storage capacity limits.
- Whether a rename with unchanged content creates a new entry or only a provenance event.
- Whether a new contract includes all currently accessible source files or starts from activation; this MUST be an explicit contract option before transfer implementation.
- Exact desktop IPC mechanism and installer distribution channels.
- Support matrix for Android receiving providers and macOS sandboxed distribution.
- At-rest content encryption, detached contract signatures, and physical deduplication.

These choices must be made explicitly before their dependent feature is declared complete; none may weaken the behavioral guarantees silently.
