//! C-ABI entrypoints for embedding `orcsync-core` directly on Android (via Dart FFI or JNI).

use crate::bridge_execute_management_json;
use crate::management::{AgentInitOptions, EventReplayResult, OrcsyncAgent};
use crate::persistence::PersistenceStore;
use crate::platform::{
    resolve_advertised_peer_addr, CancellationFlag, FileCredentialStore,
    LocalFilesystemTargetAdapter,
};
use crate::saf_bridge::LoopbackSafBridge;
use crate::transfer::PeerTargetServer;
use std::ffi::{CStr, CString};
use std::net::SocketAddr;
use std::os::raw::c_char;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tokio::runtime::{Builder, Runtime};
use uuid::Uuid;

struct EmbeddedNodeState {
    canonical_data_dir: PathBuf,
    archive_dir: PathBuf,
    spool_dir: PathBuf,
    auth_token: String,
    runtime: Arc<Runtime>,
    agent: Arc<OrcsyncAgent>,
    cancel: CancellationFlag,
}

static EMBEDDED_STATE: OnceLock<Mutex<Option<EmbeddedNodeState>>> = OnceLock::new();

fn state_slot() -> &'static Mutex<Option<EmbeddedNodeState>> {
    EMBEDDED_STATE.get_or_init(|| Mutex::new(None))
}

fn shutdown_embedded_state(prev: EmbeddedNodeState) {
    prev.cancel.cancel();
    prev.agent.cancel_active_transfers();
    let store = prev.agent.store().clone();
    if tokio::runtime::Handle::try_current().is_err() {
        let _ = prev.runtime.block_on(async {
            let _ = tokio::time::timeout(
                Duration::from_millis(1500),
                store.checkpoint_wal_passive(),
            )
            .await;
        });
    }
    prev.agent.log_buffer().flush();
    let EmbeddedNodeState {
        runtime,
        agent,
        cancel,
        ..
    } = prev;
    drop(agent);
    drop(cancel);
    if let Ok(rt) = Arc::try_unwrap(runtime) {
        if tokio::runtime::Handle::try_current().is_ok() {
            let _ = std::thread::spawn(move || {
                rt.shutdown_timeout(Duration::from_secs(2));
            })
            .join();
        } else {
            rt.shutdown_timeout(Duration::from_secs(2));
        }
    }
}

fn to_c_string(s: String) -> *mut c_char {
    CString::new(s)
        .unwrap_or_else(|_| CString::new(r#"{"ok":false,"error":"NUL byte in response"}"#).unwrap())
        .into_raw()
}

unsafe fn read_c_str(ptr: *const c_char) -> Option<String> {
    if ptr.is_null() {
        return None;
    }
    unsafe { CStr::from_ptr(ptr) }
        .to_str()
        .ok()
        .map(|s| s.to_string())
}

/// Initializes an embedded `OrcsyncAgent` and LAN mTLS `PeerTargetServer` inside the host process.
/// Returns a JSON string containing `ok`, `auth_token`, `device_id`, `display_name`, `peer_addr`,
/// `archive_dir`, and `spool_dir` (or `ok: false, error: ...`). Caller MUST free via `orcsync_core_free_string`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn orcsync_core_init(
    data_dir_ptr: *const c_char,
    display_name_ptr: *const c_char,
    peer_bind_ptr: *const c_char,
) -> *mut c_char {
    unsafe {
        orcsync_core_init_android(
            data_dir_ptr,
            display_name_ptr,
            peer_bind_ptr,
            std::ptr::null(),
            std::ptr::null(),
        )
    }
}

/// Android-aware embedded initializer that optionally configures the Kotlin loopback SAF content bridge
/// (`saf_addr` = `"127.0.0.1:<port>"`, `saf_token` = per-process secret) before activating persisted
/// `content://` source collections. Caller MUST free returned string via `orcsync_core_free_string`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn orcsync_core_init_android(
    data_dir_ptr: *const c_char,
    display_name_ptr: *const c_char,
    peer_bind_ptr: *const c_char,
    saf_addr_ptr: *const c_char,
    saf_token_ptr: *const c_char,
) -> *mut c_char {
    let Some(data_dir_str) = (unsafe { read_c_str(data_dir_ptr) }) else {
        return to_c_string(r#"{"ok":false,"error":"data_dir is null or invalid UTF-8"}"#.to_string());
    };
    let display_name = unsafe { read_c_str(display_name_ptr) }
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Android Device".to_string());
    let peer_bind_str = unsafe { read_c_str(peer_bind_ptr) }
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "0.0.0.0:0".to_string());
    let saf_addr = unsafe { read_c_str(saf_addr_ptr) }.filter(|s| !s.trim().is_empty());
    let saf_token = unsafe { read_c_str(saf_token_ptr) }.filter(|s| !s.trim().is_empty());

    let peer_bind: SocketAddr = match peer_bind_str.parse() {
        Ok(addr) => addr,
        Err(e) => {
            return to_c_string(
                serde_json::json!({ "ok": false, "error": format!("Invalid peer_bind_addr: {e}") })
                    .to_string(),
            );
        }
    };

    let data_dir = PathBuf::from(&data_dir_str);
    let lookup_canonical = std::fs::canonicalize(&data_dir).unwrap_or_else(|_| data_dir.clone());

    // Idempotent reuse: if an active embedded node is already initialized for the same canonical
    // data_dir, reuse it instead of tearing down and spawning a duplicate Tokio runtime.
    let existing = {
        state_slot().lock().ok().and_then(|guard| {
            guard.as_ref().and_then(|st| {
                if st.canonical_data_dir == lookup_canonical && !st.cancel.is_cancelled() {
                    Some((
                        st.runtime.clone(),
                        st.agent.clone(),
                        st.auth_token.clone(),
                        st.archive_dir.clone(),
                        st.spool_dir.clone(),
                    ))
                } else {
                    None
                }
            })
        })
    };

    if let Some((runtime, agent, auth_token, archive_dir, spool_dir)) = existing {
        let info_json = runtime.block_on(async {
            if let (Some(addr), Some(tok)) = (saf_addr, saf_token) {
                let bridge = Arc::new(LoopbackSafBridge::with_logger(
                    addr.clone(),
                    tok,
                    agent.log_buffer().clone(),
                ));
                agent.set_android_saf_bridge(bridge.clone()).await;
                agent
                    .set_android_saf_target_bridge(
                        bridge,
                        data_dir.join("staging_saf"),
                        data_dir.join("recovery_saf"),
                    )
                    .await;
                agent.record_runtime_log(
                    "INFO",
                    "saf",
                    format!("Android SAF bridge refreshed at {addr}"),
                );
            }
            let identity = agent.current_identity().await;
            let advertised_peer = agent
                .current_peer_listen_addr()
                .await
                .unwrap_or_else(|| "127.0.0.1:0".to_string());
            serde_json::json!({
                "ok": true,
                "auth_token": auth_token,
                "device_id": identity.metadata.device_id.as_str(),
                "display_name": identity.metadata.display_name,
                "cert_fingerprint_blake3": identity.metadata.cert_fingerprint_blake3,
                "peer_addr": advertised_peer,
                "data_dir": data_dir.to_string_lossy(),
                "archive_dir": archive_dir.to_string_lossy(),
                "spool_dir": spool_dir.to_string_lossy(),
            })
            .to_string()
        });
        return to_c_string(info_json);
    }

    let runtime = match Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
    {
        Ok(rt) => Arc::new(rt),
        Err(e) => {
            return to_c_string(
                serde_json::json!({ "ok": false, "error": format!("Tokio runtime error: {e}") })
                    .to_string(),
            );
        }
    };

    let init_res: Result<(Arc<OrcsyncAgent>, CancellationFlag, String, String, PathBuf, PathBuf, PathBuf), String> = runtime.block_on(async {
        tokio::fs::create_dir_all(&data_dir)
            .await
            .map_err(|e| e.to_string())?;
        let canonical_data_dir =
            std::fs::canonicalize(&data_dir).unwrap_or_else(|_| data_dir.clone());
        let db_path = data_dir.join("orcsync.db");
        let spool_dir = data_dir.join("spool");
        let archive_dir = data_dir.join("archive");
        tokio::fs::create_dir_all(&archive_dir)
            .await
            .map_err(|e| e.to_string())?;

        let store = PersistenceStore::open(&db_path)
            .await
            .map_err(|e| e.to_string())?;
        let creds = Arc::new(FileCredentialStore::new(data_dir.join("credentials")));
        let target_adapter = Arc::new(
            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(&archive_dir),
        );

        let agent = OrcsyncAgent::initialize_with_options(
            store.clone(),
            creds,
            target_adapter,
            spool_dir.clone(),
            None,
            &display_name,
            AgentInitOptions {
                auto_resume_migrations: false,
                require_saf_targets_only: true,
            },
        )
        .await
        .map_err(|e| e.to_string())?;

        agent
            .log_buffer()
            .set_log_file(data_dir.join("logs").join("orcsync.log"));

        if let (Some(addr), Some(tok)) = (saf_addr, saf_token) {
            let bridge = Arc::new(LoopbackSafBridge::with_logger(
                addr.clone(),
                tok,
                agent.log_buffer().clone(),
            ));
            agent.set_android_saf_bridge(bridge.clone()).await;
            agent
                .set_android_saf_target_bridge(
                    bridge,
                    data_dir.join("staging_saf"),
                    data_dir.join("recovery_saf"),
                )
                .await;
            agent.record_runtime_log("INFO", "saf", format!("Android SAF bridge attached at {addr}"));
        }

        // Resume interrupted/pending migrations only AFTER the Android SAF target bridge is ready.
        // Spawns background Tokio tasks and never blocks `orcsync_core_init_android`.
        let _ = agent.resume_pending_migrations().await;

        let token = format!("orc_mgmt_{}", Uuid::new_v4().simple());
        let _ = agent
            .create_management_token("embedded-mobile-ui", &token, &["*".to_string()])
            .await
            .map_err(|e| e.to_string())?;

        let cancel = CancellationFlag::new();
        let identity = agent.current_identity().await;
        let peer_server = PeerTargetServer::new(
            identity.metadata.device_id.clone(),
            store,
            agent.identity_manager().clone(),
            agent.archive_manager().clone(),
            64 * 1024 * 1024,
        )
        .with_active_transfers(agent.active_transfers().clone())
        .with_pairing_sessions(agent.pairing_sessions().clone())
        .with_migration_coordinator(agent.migration_coordinator().clone())
        .with_transfer_engine(agent.transfer_engine().clone())
        .with_ephemeral_peer_endpoints(agent.ephemeral_peer_endpoints().clone())
        .with_shared_identity(agent.shared_identity())
        .with_event_hub(agent.event_hub().clone())
        .with_reachability_tracker(agent.scheduler_state().reachability().clone())
        .with_scheduler_state(agent.scheduler_state().clone());
        let (bound_peer, _peer_handle) = match peer_server
            .spawn_listener(&identity, peer_bind, cancel.clone())
            .await
        {
            Ok(res) => res,
            Err(_) if peer_bind.port() != 0 => {
                let fallback = SocketAddr::new(peer_bind.ip(), 0);
                peer_server
                    .spawn_listener(&identity, fallback, cancel.clone())
                    .await
                    .map_err(|e| e.to_string())?
            }
            Err(e) => return Err(e.to_string()),
        };
        let advertised_peer = resolve_advertised_peer_addr(bound_peer);
        agent.set_peer_bound_addr(bound_peer).await;
        // Start core-owned background sync scheduler AFTER SAF bridge and peer listener are ready.
        let _scheduler_handle = agent.start_scheduler(cancel.clone());
        agent.record_runtime_log(
            "INFO",
            "embedded",
            format!("Embedded node started on {advertised_peer} (bound {bound_peer})"),
        );

        let info_json = serde_json::json!({
            "ok": true,
            "auth_token": token,
            "device_id": identity.metadata.device_id.as_str(),
            "display_name": identity.metadata.display_name,
            "cert_fingerprint_blake3": identity.metadata.cert_fingerprint_blake3,
            "peer_addr": advertised_peer,
            "data_dir": data_dir.to_string_lossy(),
            "archive_dir": archive_dir.to_string_lossy(),
            "spool_dir": spool_dir.to_string_lossy(),
        })
        .to_string();

        Ok((
            agent,
            cancel,
            token,
            info_json,
            canonical_data_dir,
            archive_dir,
            spool_dir,
        ))
    });

    match init_res {
        Ok((agent, cancel, auth_token, info_json, canonical_data_dir, archive_dir, spool_dir)) => {
            let prev = state_slot().lock().ok().and_then(|mut guard| {
                let old = guard.take();
                *guard = Some(EmbeddedNodeState {
                    canonical_data_dir,
                    archive_dir,
                    spool_dir,
                    auth_token,
                    runtime,
                    agent,
                    cancel,
                });
                old
            });
            // Drop/shutdown any previous state OUTSIDE EMBEDDED_STATE Mutex to prevent deadlocks.
            if let Some(prev) = prev {
                shutdown_embedded_state(prev);
            }
            to_c_string(info_json)
        }
        Err(err) => {
            if let Ok(rt) = Arc::try_unwrap(runtime) {
                rt.shutdown_timeout(Duration::from_secs(1));
            }
            to_c_string(serde_json::json!({ "ok": false, "error": err }).to_string())
        }
    }
}

/// Executes an authenticated management JSON envelope against the embedded node.
/// Caller MUST free the returned string via `orcsync_core_free_string`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn orcsync_core_execute_json(envelope_ptr: *const c_char) -> *mut c_char {
    let Some(envelope_json) = (unsafe { read_c_str(envelope_ptr) }) else {
        return to_c_string(
            r#"{"status":"error","code":"validation_error","disposition":"terminal","message":"Envelope pointer is null"}"#
                .to_string(),
        );
    };

    let (runtime, agent, cancel) = {
        let guard = match state_slot().lock() {
            Ok(g) => g,
            Err(_) => {
                return to_c_string(
                    r#"{"status":"error","code":"internal_failure","disposition":"terminal","message":"Embedded state lock poisoned"}"#
                        .to_string(),
                );
            }
        };

        let Some(ref state) = *guard else {
            return to_c_string(
                r#"{"status":"error","code":"internal_failure","disposition":"terminal","message":"Embedded ORCSync node is not initialized"}"#
                    .to_string(),
            );
        };
        (state.runtime.clone(), state.agent.clone(), state.cancel.clone())
    };

    let response = runtime.block_on(bridge_execute_management_json(
        &agent,
        &envelope_json,
        &cancel,
    ));
    to_c_string(response)
}

/// Long-polls the embedded node's typed `EventHub` for up to `timeout_ms` milliseconds, returning
/// a JSON envelope `{"ok":bool,"events":[...],"last_seq":i64,"closed":bool,"error"?:string}`.
///
/// Pass `after_seq < 0` on the first call to start streaming from the current head sequence without
/// replaying historical startup events. Immediately returns `closed: true` when `orcsync_core_shutdown()`
/// cancels the embedded node, preventing any shutdown deadlock.
/// Caller MUST free the returned string via `orcsync_core_free_string`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn orcsync_core_poll_events(
    auth_token_ptr: *const c_char,
    after_seq: i64,
    timeout_ms: u64,
    max_events: u32,
) -> *mut c_char {
    let Some(auth_token) = (unsafe { read_c_str(auth_token_ptr) }).filter(|s| !s.is_empty()) else {
        return to_c_string(
            serde_json::json!({
                "ok": false,
                "error": "auth_token is null or empty",
                "events": [],
                "last_seq": after_seq,
                "closed": true,
            })
            .to_string(),
        );
    };

    let (runtime, agent, cancel) = {
        let guard = match state_slot().lock() {
            Ok(g) => g,
            Err(_) => {
                return to_c_string(
                    serde_json::json!({
                        "ok": false,
                        "error": "Embedded state lock poisoned",
                        "events": [],
                        "last_seq": after_seq,
                        "closed": true,
                    })
                    .to_string(),
                );
            }
        };

        let Some(ref state) = *guard else {
            return to_c_string(
                serde_json::json!({
                    "ok": true,
                    "events": [],
                    "last_seq": after_seq,
                    "closed": true,
                })
                .to_string(),
            );
        };
        (state.runtime.clone(), state.agent.clone(), state.cancel.clone())
    };

    let response = runtime.block_on(async move {
        if cancel.is_cancelled() {
            return serde_json::json!({
                "ok": true,
                "events": [],
                "last_seq": after_seq,
                "closed": true,
            })
            .to_string();
        }

        if let Err(err) = agent
            .verify_management_token_cached(&auth_token, "read")
            .await
        {
            return serde_json::json!({
                "ok": false,
                "error": err.message,
                "events": [],
                "last_seq": after_seq,
                "closed": true,
            })
            .to_string();
        }

        let bounded_timeout = Duration::from_millis(timeout_ms.clamp(50, 30_000));
        let limit = (max_events as usize).clamp(1, 64);

        // Subscribe BEFORE reading current_seq or replaying missed events so none are skipped.
        let mut rx = agent.event_hub().subscribe();
        let mut last_seq = if after_seq < 0 {
            agent.event_hub().current_seq()
        } else {
            match agent.event_hub().replay_after(after_seq) {
                EventReplayResult::Lagged { current_seq, .. } => {
                    let resync = agent.event_hub().make_resync_event("event_buffer_lagged");
                    let next_seq = current_seq.max(resync.seq_no);
                    return serde_json::json!({
                        "ok": true,
                        "events": [resync],
                        "last_seq": next_seq,
                        "closed": false,
                    })
                    .to_string();
                }
                EventReplayResult::Events(mut missed) if !missed.is_empty() => {
                    if missed.len() > limit {
                        missed.truncate(limit);
                    }
                    let next_seq = missed.last().map(|e| e.seq_no).unwrap_or(after_seq);
                    return serde_json::json!({
                        "ok": true,
                        "events": missed,
                        "last_seq": next_seq,
                        "closed": false,
                    })
                    .to_string();
                }
                EventReplayResult::Events(_) => after_seq,
            }
        };

        let mut batch = Vec::new();
        let mut closed = false;
        let timer = tokio::time::sleep(bounded_timeout);
        tokio::pin!(timer);

        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => {
                    closed = true;
                    break;
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Ok(ev) => {
                            if ev.seq_no <= last_seq {
                                continue;
                            }
                            last_seq = ev.seq_no;
                            batch.push(ev);
                            while batch.len() < limit {
                                match rx.try_recv() {
                                    Ok(next_ev) => {
                                        if next_ev.seq_no > last_seq {
                                            last_seq = next_ev.seq_no;
                                            batch.push(next_ev);
                                        }
                                    }
                                    Err(tokio::sync::broadcast::error::TryRecvError::Lagged(skipped)) => {
                                        let resync = agent
                                            .event_hub()
                                            .make_resync_event(format!("event_stream_lagged:{skipped}"));
                                        last_seq = resync.seq_no;
                                        batch.push(resync);
                                        break;
                                    }
                                    Err(_) => break,
                                }
                            }
                            break;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(skipped)) => {
                            let resync = agent
                                .event_hub()
                                .make_resync_event(format!("event_stream_lagged:{skipped}"));
                            last_seq = resync.seq_no;
                            batch.push(resync);
                            break;
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Closed) => {
                            closed = true;
                            break;
                        }
                    }
                }
                _ = &mut timer => {
                    break;
                }
            }
        }

        serde_json::json!({
            "ok": true,
            "events": batch,
            "last_seq": last_seq,
            "closed": closed,
        })
        .to_string()
    });

    to_c_string(response)
}

/// Gracefully shuts down the embedded node and cancels background listeners.
#[unsafe(no_mangle)]
pub extern "C" fn orcsync_core_shutdown() {
    let prev = state_slot()
        .lock()
        .ok()
        .and_then(|mut guard| guard.take());
    if let Some(prev) = prev {
        shutdown_embedded_state(prev);
    }
}

/// Frees a C string previously returned by `orcsync_core_init` or `orcsync_core_execute_json`.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn orcsync_core_free_string(ptr: *mut c_char) {
    if !ptr.is_null() {
        unsafe {
            let _ = CString::from_raw(ptr);
        }
    }
}
