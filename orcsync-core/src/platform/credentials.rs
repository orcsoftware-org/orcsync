use crate::domain::{CoreError, ErrorCode};
use async_trait::async_trait;
use base64::Engine as _;
use std::collections::BTreeMap;
use std::path::PathBuf;
use tokio::io::AsyncWriteExt;
use tokio::sync::RwLock;

/// Platform credential store interface (Section 10: OS Keychain / Keystore / DPAPI / SecretService).
#[async_trait]
pub trait CredentialStore: Send + Sync {
    async fn put_secret(&self, key: &str, secret: &[u8]) -> Result<(), CoreError>;
    async fn get_secret(&self, key: &str) -> Result<Option<Vec<u8>>, CoreError>;
    async fn delete_secret(&self, key: &str) -> Result<(), CoreError>;
}

#[derive(Default)]
pub struct MemoryCredentialStore {
    secrets: RwLock<BTreeMap<String, Vec<u8>>>,
}

impl MemoryCredentialStore {
    pub fn new() -> Self {
        Self::default()
    }
}

#[async_trait]
impl CredentialStore for MemoryCredentialStore {
    async fn put_secret(&self, key: &str, secret: &[u8]) -> Result<(), CoreError> {
        self.secrets
            .write()
            .await
            .insert(key.to_string(), secret.to_vec());
        Ok(())
    }

    async fn get_secret(&self, key: &str) -> Result<Option<Vec<u8>>, CoreError> {
        Ok(self.secrets.read().await.get(key).cloned())
    }

    async fn delete_secret(&self, key: &str) -> Result<(), CoreError> {
        self.secrets.write().await.remove(key);
        Ok(())
    }
}

/// Durable file-backed credential store for desktop daemons and embedded mobile nodes (Section 10).
/// Persists secrets in a mode-`0600` JSON file using atomic temp-file replacement so device TLS
/// identities survive restarts without invalidating paired peers.
pub struct FileCredentialStore {
    file_path: PathBuf,
    lock: RwLock<()>,
}

impl FileCredentialStore {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self {
            file_path: dir.into().join("credentials.json"),
            lock: RwLock::new(()),
        }
    }

    async fn read_map(&self) -> Result<BTreeMap<String, String>, CoreError> {
        match tokio::fs::read(&self.file_path).await {
            Ok(bytes) => serde_json::from_slice(&bytes).map_err(|e| {
                CoreError::new(
                    ErrorCode::InternalFailure,
                    format!("Corrupt credential store file: {e}"),
                )
            }),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(BTreeMap::new()),
            Err(e) => Err(CoreError::from(e)),
        }
    }

    async fn write_map(&self, map: &BTreeMap<String, String>) -> Result<(), CoreError> {
        if let Some(parent) = self.file_path.parent() {
            tokio::fs::create_dir_all(parent).await?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(parent, std::fs::Permissions::from_mode(0o700));
            }
        }
        let encoded = serde_json::to_vec_pretty(map).map_err(|e| {
            CoreError::new(
                ErrorCode::InternalFailure,
                format!("Failed to serialize credential store: {e}"),
            )
        })?;
        let tmp_path = self.file_path.with_extension("json.tmp");
        {
            let mut opts = tokio::fs::OpenOptions::new();
            opts.create(true).write(true).truncate(true);
            #[cfg(unix)]
            {
                opts.mode(0o600);
            }
            let mut f = opts.open(&tmp_path).await?;
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                let _ = std::fs::set_permissions(&tmp_path, std::fs::Permissions::from_mode(0o600));
            }
            f.write_all(&encoded).await?;
            f.flush().await?;
            f.sync_all().await?;
        }
        tokio::fs::rename(&tmp_path, &self.file_path).await?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let _ = std::fs::set_permissions(&self.file_path, std::fs::Permissions::from_mode(0o600));
        }
        Ok(())
    }
}

#[async_trait]
impl CredentialStore for FileCredentialStore {
    async fn put_secret(&self, key: &str, secret: &[u8]) -> Result<(), CoreError> {
        let _guard = self.lock.write().await;
        let mut map = self.read_map().await?;
        map.insert(
            key.to_string(),
            base64::engine::general_purpose::STANDARD.encode(secret),
        );
        self.write_map(&map).await
    }

    async fn get_secret(&self, key: &str) -> Result<Option<Vec<u8>>, CoreError> {
        let _guard = self.lock.read().await;
        let map = self.read_map().await?;
        match map.get(key) {
            Some(b64) => {
                let decoded = base64::engine::general_purpose::STANDARD
                    .decode(b64)
                    .map_err(|e| {
                        CoreError::new(
                            ErrorCode::InternalFailure,
                            format!("Corrupt credential encoding: {e}"),
                        )
                    })?;
                Ok(Some(decoded))
            }
            None => Ok(None),
        }
    }

    async fn delete_secret(&self, key: &str) -> Result<(), CoreError> {
        let _guard = self.lock.write().await;
        let mut map = self.read_map().await?;
        if map.remove(key).is_some() {
            self.write_map(&map).await?;
        }
        Ok(())
    }
}
