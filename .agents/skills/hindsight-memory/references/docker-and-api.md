# Hindsight AI — Docker Setup, Configuration & API Reference

Detailed reference for running self-hosted [Hindsight AI](https://hindsight.ai/oss/) with Docker for Orcsync.

---

## 1. Docker Image Variants & Hardware

| Image | Disk Size | RAM (min / rec) | Notes |
| --- | --- | --- | --- |
| `images.hindsight.ai/hindsight:latest` | ~4.5 GB | 1.5 GB / 2 GB | **Recommended.** Full standalone: API (`:8888`), Control Plane UI (`:9999`), embedded PostgreSQL (`pg0`), bundled local BGE embedder + MiniLM reranker. |
| `images.hindsight.ai/hindsight:latest-slim` | ~1.4 GB | 512 MB / 1 GB | No local ML models; requires external embeddings & reranker providers (OpenAI, Cohere, TEI). |
| `images.hindsight.ai/hindsight-api:latest` | Full API only | 1.5 GB / 2 GB | API + MCP + `pg0` without the Next.js Control Plane UI. |

`images.hindsight.ai` mirrors `ghcr.io/vectorize-io/<name>` (identical digest).

### Persistence: Named Volume vs. Host Bind Mount
- **Named volume (recommended)**: `-v hindsight-data:/home/hindsight/.pg0` — Docker automatically initializes ownership for the container's `hindsight` user (UID `1000`).
- **Host bind mount**: If you prefer a host directory (e.g. `-v "$HOME/.hindsight-docker:/home/hindsight/.pg0"`), it **must** be owned by UID `1000`:
  ```bash
  mkdir -p "$HOME/.hindsight-docker"
  sudo chown -R 1000:1000 "$HOME/.hindsight-docker"
  ```
- **Do not pass `--user` with another UID**: The image only defines UID `1000` in `/etc/passwd`; other UIDs crash on startup with `KeyError: 'getpwuid(): uid not found'`.

### Worker Reliability
- Set `-e HINDSIGHT_API_WORKER_ID=hindsight-orcsync` (by default Docker uses the ephemeral container hostname, which changes on recreate and strands in-flight tasks).
- Set `--stop-timeout 75` (in Compose: `stop_grace_period: 75s`) because the worker needs up to 60s on shutdown to release claimed tasks cleanly.
- Set `--shm-size=1g` for embedded PostgreSQL and local ML runtimes.

---

## 2. LLM Provider Options

Hindsight's Docker images bundle local embeddings and reranking, while the LLM (used for fact extraction, consolidation, and `reflect`) is external. Set `HINDSIGHT_API_LLM_PROVIDER`, `HINDSIGHT_API_LLM_API_KEY`, and optionally `HINDSIGHT_API_LLM_MODEL`:

| Provider | Environment Variables |
| --- | --- |
| **OpenAI** (default) | `HINDSIGHT_API_LLM_PROVIDER=openai`<br>`HINDSIGHT_API_LLM_API_KEY=sk-...`<br>`HINDSIGHT_API_LLM_MODEL=gpt-6-luna` (optional) |
| **Groq** (fast, low cost) | `HINDSIGHT_API_LLM_PROVIDER=groq`<br>`HINDSIGHT_API_LLM_API_KEY=gsk_...`<br>`HINDSIGHT_API_LLM_MODEL=gpt-oss-20b` (or `llama-3.3-70b-versatile`) |
| **Anthropic** | `HINDSIGHT_API_LLM_PROVIDER=anthropic`<br>`HINDSIGHT_API_LLM_API_KEY=sk-ant-...`<br>`HINDSIGHT_API_LLM_MODEL=claude-sonnet-4-20250514` |
| **Gemini** | `HINDSIGHT_API_LLM_PROVIDER=gemini`<br>`HINDSIGHT_API_LLM_API_KEY=...` |
| **OpenRouter** | `HINDSIGHT_API_LLM_PROVIDER=openrouter`<br>`HINDSIGHT_API_LLM_API_KEY=sk-or-...`<br>`HINDSIGHT_API_LLM_MODEL=qwen/qwen3.5-9b` |
| **Ollama (local on host)** | Add `--add-host=host.docker.internal:host-gateway` to `docker run` and set:<br>`HINDSIGHT_API_LLM_PROVIDER=ollama`<br>`HINDSIGHT_API_LLM_BASE_URL=http://host.docker.internal:11434/v1`<br>`HINDSIGHT_API_LLM_MODEL=gpt-oss:20b`<br>`HINDSIGHT_API_LLM_MAX_CONCURRENT=1` |
| **No LLM (search-only)** | `HINDSIGHT_API_LLM_PROVIDER=none`<br>Stores raw chunks with semantic + BM25 recall; no API key required, but disables fact extraction, observations, and `reflect` (returns HTTP 400). |

> **Cost tip**: For OpenAI, Groq, or Gemini with `async: true` retains, setting `HINDSIGHT_API_RETAIN_BATCH_ENABLED=true` uses provider Batch APIs (~50% cheaper, higher async latency).

---

## 3. Docker Compose Template (Optional)

Keep personal compose files outside git (e.g. `~/.hindsight/docker-compose.yaml`) so secrets never enter the repository:

```yaml
services:
  hindsight:
    image: images.hindsight.ai/hindsight:latest
    container_name: hindsight
    restart: unless-stopped
    shm_size: 1g
    stop_grace_period: 75s
    ports:
      - "127.0.0.1:8888:8888"
      - "127.0.0.1:9999:9999"
    environment:
      HINDSIGHT_API_WORKER_ID: hindsight-orcsync
      HINDSIGHT_API_LLM_PROVIDER: ${HINDSIGHT_API_LLM_PROVIDER:-openai}
      HINDSIGHT_API_LLM_API_KEY: ${HINDSIGHT_API_LLM_API_KEY}
      HINDSIGHT_API_LLM_MODEL: ${HINDSIGHT_API_LLM_MODEL:-}
      # Optional: bind host Ollama instead of cloud LLM
      # HINDSIGHT_API_LLM_BASE_URL: http://host.docker.internal:11434/v1
      # HINDSIGHT_API_LLM_MAX_CONCURRENT: "1"
    # extra_hosts:
    #   - "host.docker.internal:host-gateway"
    volumes:
      - hindsight-data:/home/hindsight/.pg0

volumes:
  hindsight-data:
```

Binding ports to `127.0.0.1` keeps the server strictly loopback-only on dev workstations. If you expose Hindsight beyond localhost, enable API key authentication:

```bash
-e HINDSIGHT_API_TENANT_EXTENSION=hindsight_api.extensions.builtin.tenant:ApiKeyTenantExtension \
-e HINDSIGHT_API_TENANT_API_KEY="your-secret-key"
```

When auth is enabled, pass `-H "Authorization: Bearer $HINDSIGHT_API_KEY"` on every `curl` call (or set `api_key` in `~/.hindsight/config`).

### Container Operations

```bash
docker logs -f hindsight                 # Stream API + worker logs
docker stop hindsight                    # Graceful shutdown (respects --stop-timeout 75)
docker start hindsight                   # Resume stopped container
docker pull images.hindsight.ai/hindsight:latest  # Upgrade image (recreate container, volume persists)
```

---

## 4. Optional Clients: CLI & MCP Server

### Hindsight CLI (`hindsight`)
```bash
# Install on Linux/macOS
curl -fsSL https://hindsight.ai/get-cli | bash

# Configure default endpoint (writes ~/.hindsight/config with 0600 permissions)
hindsight configure --api-url http://localhost:8888

# Optional: raise timeout for slow local LLMs
export HINDSIGHT_TIMEOUT=300
```

Useful CLI commands:
```bash
hindsight bank list
hindsight bank stats orcsync
hindsight bank config orcsync
hindsight memory list orcsync
hindsight memory recall orcsync "<query>" --budget mid --prefer-observations -o json
hindsight memory reflect orcsync "<query>" --budget mid
hindsight memory retain orcsync "<content>" --context learnings --doc-id "orcsync-..." --async
hindsight operation list orcsync
hindsight explore                        # Interactive TUI browser
```

### Built-In MCP Server
Hindsight serves an MCP endpoint automatically on the API port (disable with `HINDSIGHT_API_MCP_ENABLED=false`):
- **Single-bank (recommended)**: `http://localhost:8888/mcp/orcsync/` (scopes all tools implicitly to `orcsync`).
- **Multi-bank**: `http://localhost:8888/mcp/` (adds `list_banks`, `create_bank`, `get_bank_stats`, explicit `bank_id`).

---

## 5. REST API Quick Reference

Base URL: `http://localhost:8888` (default tenant `/v1/default`).
> **Note**: Legacy `/profile` and `/background` endpoints are retired and return HTTP `410 Gone`. Always use `/config`.

| Operation | Method & Path | Notes |
| --- | --- | --- |
| Health check | `GET /health` | Returns `{"status":"healthy","database":"connected"}` |
| Create/ensure bank | `PUT /v1/default/banks/{bank_id}` | Body `{}` |
| Read bank config | `GET /v1/default/banks/{bank_id}/config` | Returns resolved `config` + `overrides` |
| Update bank config | `PATCH /v1/default/banks/{bank_id}/config` | Body `{"updates": {"retain_mission": "...", ...}}` |
| Bank stats | `GET /v1/default/banks/{bank_id}/stats` | Node/link/model counts |
| **Retain memories** | `POST /v1/default/banks/{bank_id}/memories` | Body `{"items": [{"content", "context", "document_id", "tags", "metadata", "timestamp", "update_mode"}], "async": true}` |
| **Recall memories** | `POST /v1/default/banks/{bank_id}/memories/recall` | Body `{"query", "budget", "max_tokens", "types", "prefer_observations", "tags", "tags_match", "include"}` |
| **Reflect** | `POST /v1/default/banks/{bank_id}/reflect` | Body `{"query", "budget", "max_tokens", "tags", "tags_match", "include": {"facts": {}}}` |
| List memories | `GET /v1/default/banks/{bank_id}/memories/list` | Supports `?type=`, `?q=`, `?state=invalidated` |
| Curate / invalidate | `PATCH /v1/default/banks/{bank_id}/memories/{memory_id}` | Edit `text` or set `{"state": "invalidated", "reason": "..."}` (reversible) |
| List async ops | `GET /v1/default/banks/{bank_id}/operations` | Track `retain` / `consolidation` status |
| Trigger consolidation | `POST /v1/default/banks/{bank_id}/consolidate` | Manually run observation consolidation |
| Recover consolidation | `POST /v1/default/banks/{bank_id}/consolidation/recover` | Reset failed consolidation items |
| Export bank backup | `POST /v1/default/banks/{bank_id}/transfer/export` | Async ZIP export for backup/migration |

---

## 6. Troubleshooting

- **`Permission denied` on `/home/hindsight/.pg0`**: Switch to named volume `-v hindsight-data:/home/hindsight/.pg0`, or run `sudo chown -R 1000:1000 <host-dir>`.
- **`retain` succeeds but `recall` returns empty immediately**: Async retains (`"async": true`) process in the background; check `GET /v1/default/banks/orcsync/operations` or send synchronous retain (`"async": false`) when you need immediate read-after-write.
- **`reflect` returns HTTP 400**: Happens if `HINDSIGHT_API_LLM_PROVIDER=none` is set (reflect requires an LLM).
- **Stuck operations after unclean container kill**: Ensure `HINDSIGHT_API_WORKER_ID` is fixed and `--stop-timeout 75` is set; run `POST /v1/default/banks/orcsync/consolidation/recover` or `hindsight bank consolidation-recover orcsync`.
- **Contradictory / outdated recalled facts**: Fetch the memory `id` from recall output and invalidate it via `PATCH /v1/default/banks/orcsync/memories/{id}` with `{"state": "invalidated", "reason": "..."}`.
