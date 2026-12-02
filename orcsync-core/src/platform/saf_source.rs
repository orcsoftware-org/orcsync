use super::traits::{
    AndroidStorageProviderBridge, EnumerationResult, ProviderEntryRef, SourceAdapter,
    SourceCapabilities, SourceEntryDescriptor,
};
use super::CancellationFlag;
use crate::domain::{AvailabilityState, CoreError, TargetPlatform};
use async_trait::async_trait;
use std::sync::Arc;
use tokio::io::AsyncRead;

pub struct AndroidSafSourceAdapter {
    tree_uri: String,
    bridge: Arc<dyn AndroidStorageProviderBridge>,
}

impl AndroidSafSourceAdapter {
    pub fn new(tree_uri: impl Into<String>, bridge: Arc<dyn AndroidStorageProviderBridge>) -> Self {
        Self {
            tree_uri: tree_uri.into(),
            bridge,
        }
    }
}

#[async_trait]
impl SourceAdapter for AndroidSafSourceAdapter {
    fn adapter_kind(&self) -> &'static str {
        "android_saf_source"
    }

    fn root_identifier(&self) -> Option<String> {
        Some(self.tree_uri.clone())
    }

    fn capabilities(&self) -> SourceCapabilities {
        SourceCapabilities {
            supports_seek_reopen: true,
            reliable_change_detection: self.bridge.supports_reliable_change_generation(),
            supports_change_notifications: false,
            platform: TargetPlatform::Android,
        }
    }

    async fn check_availability(&self) -> AvailabilityState {
        self.bridge.check_uri_permission(&self.tree_uri).await
    }

    async fn enumerate(
        &self,
        cancel: &CancellationFlag,
    ) -> Result<EnumerationResult, CoreError> {
        self.bridge.query_children(&self.tree_uri, cancel).await
    }

    async fn stat_entry(
        &self,
        entry_ref: &ProviderEntryRef,
    ) -> Result<SourceEntryDescriptor, CoreError> {
        self.bridge.stat_document(&entry_ref.0).await
    }

    async fn open_read_stream(
        &self,
        entry_ref: &ProviderEntryRef,
        offset: u64,
    ) -> Result<Box<dyn AsyncRead + Unpin + Send>, CoreError> {
        self.bridge.open_document_stream(&entry_ref.0, offset).await
    }
}
