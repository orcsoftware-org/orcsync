mod admission;
mod collision;
mod publish;
mod recovery;
mod types;

pub use types::{
    CommitAcknowledgement, DeliveryManifestOffer, ManifestAdmissionOutcome,
    RECOVERY_RECORD_SCHEMA_VERSION,
};

use crate::domain::{ContractId, CoreError, DeviceId, ErrorCode, MappingId};
use crate::migration::MigrationCoordinator;
use crate::persistence::PersistenceStore;
use crate::platform::{AndroidSafTargetAdapter, LocalFilesystemTargetAdapter, TargetAdapter};
use crate::saf_bridge::AndroidSafTargetBridge;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock as StdRwLock};
use tokio::sync::Mutex;

/// Manages target staging, crash-consistent publication, catalog queries, export, and recovery (Section 14).
#[derive(Clone)]
pub struct ArchiveManager {
    pub(super) store: PersistenceStore,
    target_adapter: Arc<StdRwLock<Arc<dyn TargetAdapter>>>,
    saf_target_bridge: Arc<StdRwLock<Option<Arc<dyn AndroidSafTargetBridge>>>>,
    local_staging_root: Arc<StdRwLock<PathBuf>>,
    local_recovery_root: Arc<StdRwLock<PathBuf>>,
    /// Serializes commit and revocation decisions so no commit is authorized after revocation completes (Section 13).
    pub(super) commit_revocation_gate: Arc<Mutex<()>>,
    /// Per-contract migration gate so incoming transfers never race with local destination migration (ADR-0002 D3.1).
    pub(super) migration_coordinator: MigrationCoordinator,
}

impl ArchiveManager {
    pub fn new(store: PersistenceStore, target_adapter: Arc<dyn TargetAdapter>) -> Self {
        Self::with_migration_coordinator(store, target_adapter, MigrationCoordinator::new())
    }

    pub fn with_migration_coordinator(
        store: PersistenceStore,
        target_adapter: Arc<dyn TargetAdapter>,
        migration_coordinator: MigrationCoordinator,
    ) -> Self {
        let base_dir = target_adapter
            .root_path()
            .and_then(|p| p.parent().map(Path::to_path_buf))
            .unwrap_or_else(std::env::temp_dir);
        Self {
            store,
            target_adapter: Arc::new(StdRwLock::new(target_adapter)),
            saf_target_bridge: Arc::new(StdRwLock::new(None)),
            local_staging_root: Arc::new(StdRwLock::new(base_dir.join("staging_saf"))),
            local_recovery_root: Arc::new(StdRwLock::new(base_dir.join("recovery_saf"))),
            commit_revocation_gate: Arc::new(Mutex::new(())),
            migration_coordinator,
        }
    }

    /// Configures the Android SAF receiver target bridge and local POSIX staging/recovery directories (ADR-0003 D2).
    pub fn configure_saf_target(
        &self,
        bridge: Arc<dyn AndroidSafTargetBridge>,
        local_staging_root: PathBuf,
        local_recovery_root: PathBuf,
    ) {
        if let Ok(mut g) = self.saf_target_bridge.write() {
            *g = Some(bridge);
        }
        if let Ok(mut g) = self.local_staging_root.write() {
            *g = local_staging_root;
        }
        if let Ok(mut g) = self.local_recovery_root.write() {
            *g = local_recovery_root;
        }
    }

    pub fn saf_target_bridge(&self) -> Option<Arc<dyn AndroidSafTargetBridge>> {
        self.saf_target_bridge
            .read()
            .ok()
            .and_then(|g| g.clone())
    }

    pub async fn resolve_saf_subfolder(
        &self,
        root_uri: &str,
        subfolder_name: &str,
    ) -> Result<String, CoreError> {
        let bridge = self.saf_target_bridge().ok_or_else(|| {
            CoreError::new(
                ErrorCode::UnsupportedCapability,
                "Android SAF target bridge is not available on this platform",
            )
        })?;
        bridge.target_resolve_subfolder(root_uri, subfolder_name).await
    }

    pub fn migration_coordinator(&self) -> &MigrationCoordinator {
        &self.migration_coordinator
    }

    pub fn target_adapter(&self) -> Arc<dyn TargetAdapter> {
        self.target_adapter
            .read()
            .expect("target_adapter lock poisoned")
            .clone()
    }

    pub fn set_default_target_adapter(&self, adapter: Arc<dyn TargetAdapter>) {
        if let Ok(mut guard) = self.target_adapter.write() {
            *guard = adapter;
        }
    }

    pub fn default_root_identifier(&self) -> String {
        let id = self.target_adapter().root_identifier();
        if id.trim().is_empty() {
            "default_archive".to_string()
        } else {
            id
        }
    }

    /// Centralized root-to-adapter factory (ADR-0003 D2.1).
    /// Resolves `"default_archive"` / empty string to the current default target adapter,
    /// `content://` URIs to `AndroidSafTargetAdapter`, and POSIX absolute paths to `LocalFilesystemTargetAdapter`.
    pub async fn adapter_for_root(&self, root: &str) -> Result<Arc<dyn TargetAdapter>, CoreError> {
        let trimmed = root.trim();
        if trimmed.is_empty() || trimmed == "default_archive" {
            return Ok(self.target_adapter());
        }
        let default = self.target_adapter();
        if default.root_identifier() == trimmed {
            return Ok(default);
        }
        if trimmed.starts_with("content://") {
            let bridge = self.saf_target_bridge().ok_or_else(|| {
                CoreError::new(
                    ErrorCode::UnsupportedCapability,
                    "Android SAF receiver storage bridge is not initialized on this device",
                )
            })?;
            let check = bridge.target_check(trimmed).await?;
            if check.state == crate::domain::AvailabilityState::PermissionDenied || !check.writable
            {
                return Err(CoreError::new(
                    ErrorCode::MissingPermission,
                    check.detail.unwrap_or_else(|| {
                        "Selected Android folder does not have persisted read/write permission"
                            .to_string()
                    }),
                ));
            }
            if check.state != crate::domain::AvailabilityState::Available {
                return Err(CoreError::new(
                    ErrorCode::UnavailableSource,
                    check.detail.unwrap_or_else(|| {
                        "Selected Android folder is currently unavailable".to_string()
                    }),
                ));
            }
            let staging_root = self
                .local_staging_root
                .read()
                .expect("local_staging_root lock poisoned")
                .clone();
            let recovery_root = self
                .local_recovery_root
                .read()
                .expect("local_recovery_root lock poisoned")
                .clone();
            return Ok(Arc::new(AndroidSafTargetAdapter::new(
                trimmed,
                bridge,
                staging_root,
                recovery_root,
                &check,
            )));
        }
        let path = Path::new(trimmed);
        if !path.is_absolute() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                format!("Destination folder must be an absolute path: '{trimmed}'"),
            ));
        }
        match tokio::fs::metadata(path).await {
            Ok(m) if m.is_dir() => {}
            Ok(_) => {
                return Err(CoreError::new(
                    ErrorCode::ValidationError,
                    format!("Destination path '{trimmed}' is a file, not a directory"),
                ));
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                tokio::fs::create_dir_all(path).await?;
            }
            Err(e) => return Err(CoreError::from(e)),
        }
        Ok(Arc::new(
            LocalFilesystemTargetAdapter::with_default_desktop_capabilities(path),
        ))
    }

    pub fn commit_revocation_gate(&self) -> &Arc<Mutex<()>> {
        &self.commit_revocation_gate
    }

    /// Resolves the target adapter for a contract mapping's private local destination binding.
    /// Falls back to the default `target_adapter` when unset or `"default_archive"`.
    pub(super) async fn resolve_target_adapter_for_mapping(
        &self,
        contract_id: &ContractId,
        mapping_id: &MappingId,
    ) -> Result<Arc<dyn TargetAdapter>, CoreError> {
        if let Some((_, Some(endpoint))) = self
            .store
            .get_contract_mapping_binding(contract_id, mapping_id)
            .await?
        {
            let trimmed = endpoint.trim();
            if !trimmed.is_empty()
                && trimmed != "default_archive"
                && (trimmed.starts_with("content://") || Path::new(trimmed).is_absolute())
            {
                return self.adapter_for_root(trimmed).await;
            }
        }
        Ok(self.target_adapter())
    }
}

/// Deduplicates and appends `source_device_id` to `prior_hops`, capped at 16 hops (ADR-0006 D4).
pub(crate) fn merge_provenance_hops(
    prior_hops: &[DeviceId],
    source_device_id: &DeviceId,
) -> Vec<DeviceId> {
    const MAX_PROVENANCE_HOPS: usize = 16;
    let mut out = Vec::with_capacity((prior_hops.len() + 1).min(MAX_PROVENANCE_HOPS));
    for hop in prior_hops {
        if !out.contains(hop) && out.len() < MAX_PROVENANCE_HOPS {
            out.push(hop.clone());
        }
    }
    if !out.contains(source_device_id) && out.len() < MAX_PROVENANCE_HOPS {
        out.push(source_device_id.clone());
    }
    out
}
