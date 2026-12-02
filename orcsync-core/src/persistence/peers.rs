use super::{parse_dt, PersistenceStore, TrustedPeerRecord};
use crate::domain::{CoreError, DeviceId, ErrorCode};
use sqlx::Row;

impl PersistenceStore {
    pub async fn upsert_trusted_peer(&self, peer: &TrustedPeerRecord) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query(
            "INSERT INTO trusted_peers (device_id, display_name, local_alias, cert_pem, cert_fingerprint_blake3, endpoint_addr, paired_at, revoked, capabilities_json, capabilities_generation)
             VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?, ?)
             ON CONFLICT(device_id) DO UPDATE SET
                display_name = excluded.display_name,
                local_alias = COALESCE(excluded.local_alias, trusted_peers.local_alias),
                cert_pem = excluded.cert_pem,
                cert_fingerprint_blake3 = excluded.cert_fingerprint_blake3,
                endpoint_addr = excluded.endpoint_addr,
                revoked = excluded.revoked,
                capabilities_json = excluded.capabilities_json,
                capabilities_generation = excluded.capabilities_generation",
        )
        .bind(peer.device_id.as_str())
        .bind(&peer.display_name)
        .bind(&peer.local_alias)
        .bind(&peer.cert_pem)
        .bind(&peer.cert_fingerprint_blake3)
        .bind(&peer.endpoint_addr)
        .bind(peer.paired_at.to_rfc3339())
        .bind(if peer.revoked { 1i64 } else { 0i64 })
        .bind(&peer.capabilities_json)
        .bind(peer.capabilities_generation as i64)
        .execute(&self.pool)
        .await?;
        Ok(())
    }

    /// Sets or clears (`None`) the receiver-local alias for a trusted peer (ADR-0006 D3).
    pub async fn set_peer_local_alias(
        &self,
        device_id: &DeviceId,
        local_alias: Option<&str>,
    ) -> Result<TrustedPeerRecord, CoreError> {
        let _guard = self.writer_lock.lock().await;
        let res = sqlx::query("UPDATE trusted_peers SET local_alias = ? WHERE device_id = ?")
            .bind(local_alias)
            .bind(device_id.as_str())
            .execute(&self.pool)
            .await?;
        if res.rows_affected() == 0 {
            return Err(CoreError::new(
                ErrorCode::NotFound,
                format!("Trusted peer {} not found", device_id.as_str()),
            ));
        }
        let row = sqlx::query("SELECT * FROM trusted_peers WHERE device_id = ?")
            .bind(device_id.as_str())
            .fetch_one(&self.pool)
            .await?;
        parse_trusted_peer_row(&row)
    }

    pub async fn get_trusted_peer(
        &self,
        device_id: &DeviceId,
    ) -> Result<Option<TrustedPeerRecord>, CoreError> {
        let row = sqlx::query("SELECT * FROM trusted_peers WHERE device_id = ?")
            .bind(device_id.as_str())
            .fetch_optional(&self.pool)
            .await?;
        match row {
            Some(r) => Ok(Some(parse_trusted_peer_row(&r)?)),
            None => Ok(None),
        }
    }

    pub async fn list_trusted_peers(&self) -> Result<Vec<TrustedPeerRecord>, CoreError> {
        let rows = sqlx::query("SELECT * FROM trusted_peers ORDER BY device_id ASC")
            .fetch_all(&self.pool)
            .await?;
        rows.iter().map(parse_trusted_peer_row).collect()
    }

    pub async fn delete_trusted_peer(&self, device_id: &DeviceId) -> Result<(), CoreError> {
        let _guard = self.writer_lock.lock().await;
        sqlx::query("DELETE FROM trusted_peers WHERE device_id = ?")
            .bind(device_id.as_str())
            .execute(&self.pool)
            .await?;
        Ok(())
    }
}

fn parse_trusted_peer_row(r: &sqlx::sqlite::SqliteRow) -> Result<TrustedPeerRecord, CoreError> {
    Ok(TrustedPeerRecord {
        device_id: DeviceId::new(r.get::<String, _>("device_id"))?,
        display_name: r.get("display_name"),
        local_alias: r.try_get::<Option<String>, _>("local_alias").unwrap_or(None),
        cert_pem: r.get("cert_pem"),
        cert_fingerprint_blake3: r.get("cert_fingerprint_blake3"),
        endpoint_addr: r.get("endpoint_addr"),
        paired_at: parse_dt(&r.get::<String, _>("paired_at"))?,
        revoked: r.get::<i64, _>("revoked") != 0,
        capabilities_json: r.get("capabilities_json"),
        capabilities_generation: r.get::<i64, _>("capabilities_generation") as u64,
    })
}
