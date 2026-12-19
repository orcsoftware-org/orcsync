---
name: hindsight-memory
description: 'Install and run self-hosted Hindsight AI (hindsight.ai) via Docker and use persistent project memory before and after coding tasks. Use BEFORE starting any non-trivial task to recall past decisions, conventions, gotchas, and context from Hindsight; use AFTER finishing work to retain learnings, outcomes, bug root causes, and preferences; and use whenever setting up, starting, configuring, or troubleshooting the Hindsight Docker container, CLI, or REST API.'
---

# Hindsight AI Project Memory (`orcsync`)

This skill governs how agents install, run, query, and update the self-hosted **Hindsight AI** (`hindsight.ai`) memory server for the Orcsync repository.

**Defaults** (override via environment variables):
- `HINDSIGHT_API_URL`: `http://localhost:8888`
- `HINDSIGHT_BANK_ID`: `orcsync`
- Control Plane Web UI: `http://localhost:9999`
- MCP Endpoint (per-bank): `http://localhost:8888/mcp/orcsync/`

> **How Hindsight works**: `retain` does **not** store raw strings verbatim — Hindsight's LLM extracts structured facts, links entities, builds temporal relationships, and consolidates them into `observation`s in the background. `recall` runs 4-way retrieval (semantic, BM25 keyword, entity graph, temporal) with RRF fusion and cross-encoder reranking. `reflect` runs an agentic loop over observations and facts to synthesize a grounded answer. Always pass **rich, full-context descriptions** when retaining.

---

## Mandatory Working Lifecycle

Use Hindsight at **two mandatory checkpoints** for every non-trivial task (feature work, bug fixes, refactors, ADR/spec work, build/CI debugging):

### Checkpoint 0: Check Server Availability
Before recalling or retaining, check whether the local Hindsight server is reachable:

```bash
curl -sf --max-time 2 "${HINDSIGHT_API_URL:-http://localhost:8888}/health"
# Expected: {"status":"healthy","database":"connected"}
```

- If reachable → proceed with Checkpoint 1 / 2.
- If unreachable → check `docker ps -a --filter name=hindsight`:
  - Container exists but stopped → start it (`docker start hindsight`) and wait for `/health`.
  - Container does not exist → follow the **Quick Docker Installation** section below (ask the user which LLM provider/key to use before creating it if not already in env).
  - If Docker is unavailable in the current environment → inform the user briefly and continue without blocking the task.

---

### Checkpoint 1: BEFORE Starting Work (Recall & Prepare Context)

Run this **before** editing code or proposing an implementation plan:

1. **Recall relevant memories** with 1–3 focused queries covering:
   - The subsystem/files you are about to modify (e.g., `orcsync-core` mTLS/SQLite/transfer, `orcsync-app` Flutter UI/AppController, Android SAF/Wi-Fi Direct, contracts codegen, CI/packaging).
   - Past bugs, gotchas, and workarounds in that area.
   - Relevant user or architectural preferences.
2. **Reflect when making design or architectural choices** (optional for small fixes; recommended for ADRs, refactors, or unfamiliar trade-offs).
3. **Verify against ground truth**: Cross-check recalled memories against the current codebase, `AGENTS.md`, and `docs/agent/*.md`. Source code always wins if a memory is outdated — note any stale memory ID so you can invalidate it in Checkpoint 2.
4. **Synthesize working context**: Use the verified memories to avoid repeating past mistakes and align with established patterns.

#### Recall via REST API (`curl` + `jq`)

```bash
HINDSIGHT_URL="${HINDSIGHT_API_URL:-http://localhost:8888}"
BANK_ID="${HINDSIGHT_BANK_ID:-orcsync}"

jq -n \
  --arg q "Android SAF receiver storage gotchas and recent fixes" \
  '{
    query: $q,
    budget: "mid",
    max_tokens: 4096,
    prefer_observations: true
  }' | curl -sf -X POST "$HINDSIGHT_URL/v1/default/banks/$BANK_ID/memories/recall" \
    -H "Content-Type: application/json" \
    -d @- | jq '.results[] | {id, type, context, tags, text}'
```

Optional filters you can add to the JSON body:
- `"budget": "high"` for deep cross-cutting exploration (`"low"` for quick lookups).
- `"tags": ["area:android"]`, `"tags_match": "any"` to prioritize/scope to a subsystem while keeping untagged global facts (`"any_strict"` to exclude untagged).
- `"include": {"chunks": {}}` when you need exact paths, commands, or error strings from the original source chunk.

#### Reflect via REST API (for design/architecture questions)

```bash
jq -n \
  --arg q "Based on past decisions and bugs in Orcsync, what pitfalls should we watch out for when modifying transfer/streaming?" \
  '{
    query: $q,
    budget: "mid",
    include: { facts: {} }
  }' | curl -sf -X POST "$HINDSIGHT_URL/v1/default/banks/$BANK_ID/reflect" \
    -H "Content-Type: application/json" \
    -d @- | jq -r '.text'
```

#### Recall / Reflect via `hindsight` CLI (if installed)

```bash
hindsight memory recall "${HINDSIGHT_BANK_ID:-orcsync}" "Android SAF receiver storage gotchas" --budget mid --prefer-observations
hindsight memory reflect "${HINDSIGHT_BANK_ID:-orcsync}" "What should we keep in mind when updating SQLite migrations?" --budget mid
```

---

### Checkpoint 2: AFTER Finishing Work (Retain Learnings & Outcomes)

Run this **after** tests/checks pass and work is verified, before concluding your turn:

1. **Decide what is worth retaining** (skip trivial typo edits):
   - **Task outcome (`context: "task-summary"`)**: What changed, why, key files/symbols touched, tests run, and any remaining follow-ups.
   - **Decisions & trade-offs (`context: "decisions"`)**: Chosen design, alternatives rejected, and rationale.
   - **Bugs, root causes & gotchas (`context: "learnings"`)**: Exact error/symptom, root cause, affected module, and verified fix.
   - **Build/test/platform procedures (`context: "procedures"`)**: Commands, environment quirks, or platform caveats (Linux, Android NDK/SAF, Windows, macOS, contracts codegen).
   - **User preferences (`context: "preferences"`)**: Explicit workflow, UX, terminology, or review preferences stated by the user.
2. **Write rich, self-contained prose**: Include concrete file paths, symbol names, ADR numbers, and exact causes/outcomes — not vague one-liners.
3. **Make retains idempotent**: Always pass a deterministic `document_id` (e.g. `orcsync-2026-12-19-<short-slug>`) so re-running replaces rather than duplicates. Use `"update_mode": "append"` only when intentionally appending to an existing multi-step log.
4. **Use `"async": true`** at the end of a task so retention runs in the background without blocking your response (omit or set `false` only if you need immediate read-after-write recall).
5. **Invalidate stale memories**: If you confirmed an older recalled memory is now wrong or superseded, invalidate it instead of leaving contradictions behind:
   ```bash
   curl -sf -X PATCH "$HINDSIGHT_URL/v1/default/banks/$BANK_ID/memories/<memory_id>" \
     -H "Content-Type: application/json" \
     -d '{"state": "invalidated", "reason": "Superseded by <new decision/change>"}'
   ```

#### Retain via REST API (`curl` + `jq`)

```bash
HINDSIGHT_URL="${HINDSIGHT_API_URL:-http://localhost:8888}"
BANK_ID="${HINDSIGHT_BANK_ID:-orcsync}"

jq -n \
  --arg content "Completed <feature/fix> in orcsync-core/src/... Root cause was ... Fixed by ... Verified with make check (Rust & Flutter tests green). Key caveat: ..." \
  --arg context "learnings" \
  --arg doc_id "orcsync-$(date -u +%Y-%m-%d)-<short-slug>" \
  --arg branch "$(git rev-parse --abbrev-ref HEAD 2>/dev/null || echo unknown)" \
  '{
    items: [
      {
        content: $content,
        context: $context,
        document_id: $doc_id,
        tags: ["area:core", "type:bugfix"],
        metadata: { project: "orcsync", branch: $branch }
      }
    ],
    async: true
  }' | curl -sf -X POST "$HINDSIGHT_URL/v1/default/banks/$BANK_ID/memories" \
    -H "Content-Type: application/json" \
    -d @- | jq .
```

#### Retain via `hindsight` CLI (if installed)

```bash
hindsight memory retain "${HINDSIGHT_BANK_ID:-orcsync}" \
  "Full-context description of what happened, why, files changed, and verification results." \
  --context learnings \
  --doc-id "orcsync-$(date -u +%Y-%m-%d)-<short-slug>" \
  --async
```

---

## Orcsync Tagging & Safety Conventions

Use consistent tags so scoped recalls stay clean:
- **Area tags**: `area:core`, `area:app`, `area:android`, `area:contracts`, `area:ci`, `area:specs`, `area:build`
- **Type tags**: `type:decision`, `type:bugfix`, `type:procedure`, `type:preference`, `type:task`, `type:gotcha`
- **Context labels**: `decisions`, `learnings`, `procedures`, `preferences`, `task-summary`

**Safety rules**:
- **Never store secrets** in Hindsight: no API keys, `management.token`, `X-Orcsync-Saf-Token`, mTLS private keys, passwords, or private user data.
- **Do not dump entire source files**: reference paths, symbols, ADRs, and concise technical summaries instead.
- **Respect product terminology** when recording UI decisions (never use `"Archive"` in user-facing copy per ADR-0001 D1).

---

## Quick Docker Installation

Hindsight's standalone Docker image bundles the REST/MCP API (`:8888`), Control Plane Web UI (`:9999`), embedded PostgreSQL (`pg0`), and local BGE embedding + MiniLM reranker models (~4.5 GB image, ~1.5–2 GB RAM). An external LLM provider with structured output support is required for fact extraction, consolidation, and `reflect`.

### 1. Start Hindsight with Docker

```bash
# Default provider is OpenAI. For Groq, Anthropic, Gemini, OpenRouter, Ollama, or no-LLM mode,
# see ./references/docker-and-api.md
export HINDSIGHT_API_LLM_API_KEY="sk-..."

docker run -d --pull always \
  --name hindsight \
  --restart unless-stopped \
  --shm-size=1g \
  --stop-timeout 75 \
  -p 8888:8888 \
  -p 9999:9999 \
  -e HINDSIGHT_API_WORKER_ID=hindsight-orcsync \
  -e HINDSIGHT_API_LLM_PROVIDER="${HINDSIGHT_API_LLM_PROVIDER:-openai}" \
  -e HINDSIGHT_API_LLM_API_KEY="$HINDSIGHT_API_LLM_API_KEY" \
  -v hindsight-data:/home/hindsight/.pg0 \
  images.hindsight.ai/hindsight:latest
```

> **Important Docker notes**:
> - Use the named volume `hindsight-data:/home/hindsight/.pg0` so ownership matches the container's UID `1000` (`hindsight`) user. Never override `--user` with another UID.
> - Keep `HINDSIGHT_API_WORKER_ID` stable and `--stop-timeout 75` so background worker tasks are never orphaned across restarts.

### 2. Verify Health

```bash
curl -sf http://localhost:8888/health
# {"status":"healthy","database":"connected"}
```

Web UI: `http://localhost:9999` · OpenAPI docs: `http://localhost:8888/docs`

### 3. Initialize the `orcsync` Memory Bank (First-Time Only)

```bash
curl -sf -X PUT http://localhost:8888/v1/default/banks/orcsync \
  -H "Content-Type: application/json" \
  -d '{}'

curl -sf -X PATCH http://localhost:8888/v1/default/banks/orcsync/config \
  -H "Content-Type: application/json" \
  -d '{
    "updates": {
      "retain_mission": "Extract concrete Orcsync engineering facts: Rust core (orcsync-core), Flutter UI (orcsync-app), Android Kotlin/SAF/Wi-Fi Direct, SQLite migrations, mTLS/IPC/FFI contracts, architectural decisions, bug root causes, build/test procedures, and user preferences. Ignore transient chatter.",
      "observations_mission": "Consolidate durable patterns, recurring platform gotchas, verified conventions, and user preferences for the Orcsync project. Refine beliefs when newer changes supersede older behavior.",
      "reflect_mission": "You are the long-term engineering memory for the Orcsync project. Provide concise, evidence-grounded guidance citing specific modules, ADRs, gotchas, and past decisions.",
      "disposition_skepticism": 4,
      "disposition_literalism": 4,
      "disposition_empathy": 2
    }
  }'
```

For multi-provider configs (Groq, Anthropic, Gemini, OpenRouter, Ollama, `none`), Docker Compose, host bind-mount permissions, CLI/MCP setup, auth, and troubleshooting, read [Docker & API Reference](./references/docker-and-api.md).
