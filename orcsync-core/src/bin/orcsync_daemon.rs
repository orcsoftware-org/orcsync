use orcsync_core::discovery::{
    spawn_lan_discovery_responder_verified, ORCSYNC_DISCOVERY_PORT,
};
use orcsync_core::logging::{LogBufferLayer, RuntimeLogBuffer};
use orcsync_core::management::{LoopbackManagementServer, OrcsyncAgent};
use orcsync_core::persistence::PersistenceStore;
use orcsync_core::platform::{
    resolve_advertised_peer_addr, CancellationFlag, FileCredentialStore,
    LocalFilesystemTargetAdapter,
};
use orcsync_core::transfer::PeerTargetServer;
use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;
use uuid::Uuid;

fn parse_arg(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|w| w[0] == flag)
        .map(|w| w[1].clone())
}

fn resolve_user_home_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        if let Some(p) = std::env::var_os("USERPROFILE").filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(p));
        }
        if let (Some(drive), Some(path)) = (
            std::env::var_os("HOMEDRIVE").filter(|v| !v.is_empty()),
            std::env::var_os("HOMEPATH").filter(|v| !v.is_empty()),
        ) {
            let mut combined = PathBuf::from(drive);
            combined.push(path);
            return Some(combined);
        }
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }
    #[cfg(not(windows))]
    {
        std::env::var_os("HOME")
            .filter(|v| !v.is_empty())
            .map(PathBuf::from)
    }
}

fn resolve_default_data_dir() -> Result<PathBuf, Box<dyn std::error::Error>> {
    #[cfg(windows)]
    {
        for key in ["LOCALAPPDATA", "APPDATA", "USERPROFILE"] {
            if let Some(base) = std::env::var_os(key).filter(|v| !v.is_empty()) {
                return Ok(PathBuf::from(base).join("orcsync"));
            }
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(home) = resolve_user_home_dir() {
            return Ok(home
                .join("Library")
                .join("Application Support")
                .join("orcsync"));
        }
    }
    #[cfg(all(unix, not(target_os = "macos")))]
    {
        if let Some(xdg) = std::env::var_os("XDG_DATA_HOME").filter(|v| !v.is_empty()) {
            return Ok(PathBuf::from(xdg).join("orcsync"));
        }
        if let Some(home) = resolve_user_home_dir() {
            return Ok(home.join(".local").join("share").join("orcsync"));
        }
    }
    Err("Unable to determine private user data directory; specify --data-dir or ORCSYNC_DATA_DIR".into())
}

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--version" || a == "-V") {
        println!("orcsync-daemon {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }

    let data_dir = match parse_arg(&args, "--data-dir")
        .or_else(|| std::env::var("ORCSYNC_DATA_DIR").ok())
        .filter(|s| !s.trim().is_empty())
    {
        Some(p) => PathBuf::from(p),
        None => resolve_default_data_dir()?,
    };
    let display_name = parse_arg(&args, "--display-name")
        .or_else(|| std::env::var("ORCSYNC_DISPLAY_NAME").ok())
        .unwrap_or_else(|| "orcsync-desktop-node".to_string());
    let ipc_bind: SocketAddr = parse_arg(&args, "--ipc-addr")
        .or_else(|| std::env::var("ORCSYNC_IPC_ADDR").ok())
        .unwrap_or_else(|| "127.0.0.1:0".to_string())
        .parse()?;
    let peer_bind: SocketAddr = parse_arg(&args, "--peer-addr")
        .or_else(|| std::env::var("ORCSYNC_PEER_ADDR").ok())
        .unwrap_or_else(|| "0.0.0.0:49210".to_string())
        .parse()?;

    tokio::fs::create_dir_all(&data_dir).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(&data_dir, std::fs::Permissions::from_mode(0o700));
    }
    let db_path = data_dir.join("orcsync.db");
    let spool_dir = data_dir.join("spool");
    let archive_dir = parse_arg(&args, "--archive-dir")
        .or_else(|| std::env::var("ORCSYNC_ARCHIVE_DIR").ok())
        .filter(|s| !s.trim().is_empty())
        .map(PathBuf::from)
        .or_else(|| resolve_user_home_dir().map(|h| h.join("ORCSync")))
        .unwrap_or_else(|| data_dir.join("ORCSync"));
    let log_file_path = data_dir.join("logs").join("orcsync.log");
    tokio::fs::create_dir_all(&archive_dir).await?;

    let store = PersistenceStore::open(&db_path).await?;
    let creds = Arc::new(FileCredentialStore::new(data_dir.join("credentials")));
    let target_adapter = Arc::new(LocalFilesystemTargetAdapter::with_default_desktop_capabilities(
        &archive_dir,
    ));

    let agent = OrcsyncAgent::initialize(
        store.clone(),
        creds,
        target_adapter,
        spool_dir.clone(),
        None,
        &display_name,
    )
    .await?;

    agent.log_buffer().set_log_file(&log_file_path);

    // Initialize structured logging that omits credentials and file paths by default (Section 16)
    // and mirrors events into the agent's in-memory + rolling file log buffer.
    let shared_log_buf: Arc<RuntimeLogBuffer> = agent.log_buffer().clone();
    let _ = tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with(tracing_subscriber::fmt::layer().with_target(false))
        .with(LogBufferLayer::new(shared_log_buf))
        .try_init();

    // Provision or reuse node-local management token for local GUI IPC (Section 10)
    let token_path = data_dir.join("management.token");
    let raw_token = if let Ok(existing) = tokio::fs::read_to_string(&token_path).await {
        let trimmed = existing.trim().to_string();
        if store.verify_management_token(&trimmed, "admin").await.is_ok() {
            trimmed
        } else {
            let fresh = format!("orc_mgmt_{}", Uuid::new_v4().simple());
            let _ = agent
                .create_management_token("local-desktop-gui", &fresh, &["*".to_string()])
                .await?;
            write_private_file_atomic(&token_path, fresh.as_bytes()).await?;
            fresh
        }
    } else {
        let fresh = format!("orc_mgmt_{}", Uuid::new_v4().simple());
        let _ = agent
            .create_management_token("local-desktop-gui", &fresh, &["*".to_string()])
            .await?;
        write_private_file_atomic(&token_path, fresh.as_bytes()).await?;
        fresh
    };
    let _ = raw_token;

    let cancel = CancellationFlag::new();
    agent.set_shutdown_flag(cancel.clone()).await;
    let ipc_server = LoopbackManagementServer::new(agent.clone());
    let (bound_ipc, _ipc_handle) = ipc_server.spawn_loopback(ipc_bind, cancel.clone()).await?;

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
                .await?
        }
        Err(e) => return Err(e.into()),
    };
    let advertised_peer = resolve_advertised_peer_addr(bound_peer);

    agent.set_peer_bound_addr(bound_peer).await;

    // Start core-owned autonomous sync scheduler (ADR-0008 Phase 3): runs asynchronously
    // after startup so desktop headless daemon syncs even when the GUI window is closed.
    let _scheduler_handle = agent.start_scheduler(cancel.clone());

    // Start passive UDP 42024 LAN discovery responder on desktop (responds immediately to probes from phones/PCs)
    let discovery_port: u16 = parse_arg(&args, "--discovery-port")
        .or_else(|| std::env::var("ORCSYNC_DISCOVERY_PORT").ok())
        .and_then(|s| s.parse().ok())
        .unwrap_or(ORCSYNC_DISCOVERY_PORT);
    let agent_for_disc = agent.clone();
    if let Err(err) = spawn_lan_discovery_responder_verified(
        discovery_port,
        agent.store().clone(),
        agent.discovery().clone(),
        agent.log_buffer().clone(),
        Some(agent.ephemeral_peer_endpoints().clone()),
        Some(agent.endpoint_verifier()),
        move || {
            let ag = agent_for_disc.clone();
            async move { ag.local_discovery_info().await }
        },
        cancel.clone(),
    )
    .await
    {
        tracing::warn!(
            discovery_port,
            error = %err.message,
            "Failed to start UDP LAN discovery responder; manual addresses still work"
        );
    }

    let binary_mtime_ms = std::env::current_exe()
        .ok()
        .and_then(|p| std::fs::metadata(p).ok())
        .and_then(|m| m.modified().ok())
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0);

    let daemon_info = serde_json::json!({
        "pid": std::process::id(),
        "core_version": orcsync_core::CORE_VERSION,
        "binary_mtime_ms": binary_mtime_ms,
        "device_id": identity.metadata.device_id.as_str(),
        "display_name": identity.metadata.display_name,
        "cert_fingerprint_blake3": identity.metadata.cert_fingerprint_blake3,
        "ipc_addr": bound_ipc.to_string(),
        "peer_addr": advertised_peer,
        "peer_bind_addr": bound_peer.to_string(),
        "data_dir": data_dir.to_string_lossy(),
        "archive_dir": archive_dir.to_string_lossy(),
        "spool_dir": spool_dir.to_string_lossy(),
        "log_file": log_file_path.to_string_lossy(),
    });
    write_private_file_atomic(
        &data_dir.join("daemon_info.json"),
        &serde_json::to_vec_pretty(&daemon_info)?,
    )
    .await?;

    tracing::info!(
        device_id = %identity.metadata.device_id,
        ipc_addr = %bound_ipc,
        peer_addr = %advertised_peer,
        peer_bind_addr = %bound_peer,
        "orcsync-daemon started"
    );

    if args.iter().any(|a| a == "--smoke-check") {
        cancel.cancel();
        let _ = tokio::fs::remove_file(data_dir.join("daemon_info.json")).await;
        return Ok(());
    }

    wait_for_shutdown_signal(&cancel).await;
    cancel.cancel();
    agent.cancel_active_transfers();
    let _ = tokio::time::timeout(
        std::time::Duration::from_secs(2),
        agent.store().checkpoint_wal_passive(),
    )
    .await;
    agent.log_buffer().flush();
    let _ = tokio::fs::remove_file(data_dir.join("daemon_info.json")).await;
    Ok(())
}

async fn wait_for_shutdown_signal(cancel: &CancellationFlag) {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{signal, SignalKind};
        let mut sigterm = signal(SignalKind::terminate()).ok();
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = cancel.cancelled() => {}
            _ = async {
                if let Some(ref mut s) = sigterm {
                    let _ = s.recv().await;
                } else {
                    std::future::pending::<()>().await;
                }
            } => {}
        }
    }
    #[cfg(not(unix))]
    {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            _ = cancel.cancelled() => {}
        }
    }
}

/// Atomically writes a private file (mode `0600` on Unix BEFORE writing bytes) via temp file + rename (ADR-0010 D8).
async fn write_private_file_atomic(
    path: &std::path::Path,
    bytes: &[u8],
) -> Result<(), std::io::Error> {
    use tokio::io::AsyncWriteExt;

    let tmp = path.with_extension(format!("tmp.{}", Uuid::new_v4().simple()));
    {
        let mut opts = tokio::fs::OpenOptions::new();
        opts.create_new(true).write(true);
        #[cfg(unix)]
        {
            opts.mode(0o600);
        }
        let mut f = opts.open(&tmp).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&tmp, std::fs::Permissions::from_mode(0o600));
        }
        f.write_all(bytes).await?;
        f.flush().await?;
        f.sync_all().await?;
    }
    tokio::fs::rename(&tmp, path).await?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

