use super::{AuthenticatedManagementEnvelope, ManagementResponse, OrcsyncAgent};
use crate::domain::{CoreError, ErrorCode};
use crate::platform::CancellationFlag;
use crate::protocol::{read_frame, write_frame};
use std::net::SocketAddr;
use std::sync::Arc;
use tokio::net::TcpListener;

pub struct LoopbackManagementServer {
    agent: Arc<OrcsyncAgent>,
}

impl LoopbackManagementServer {
    pub fn new(agent: Arc<OrcsyncAgent>) -> Self {
        Self { agent }
    }

    pub async fn spawn_loopback(
        &self,
        bind_addr: SocketAddr,
        cancel: CancellationFlag,
    ) -> Result<(SocketAddr, tokio::task::JoinHandle<()>), CoreError> {
        if !bind_addr.ip().is_loopback() {
            return Err(CoreError::new(
                ErrorCode::ValidationError,
                "Management IPC server must bind to a loopback address (127.0.0.1 or ::1) by default",
            ));
        }
        let listener = TcpListener::bind(bind_addr).await?;
        let local_addr = listener.local_addr()?;
        let agent = self.agent.clone();

        let handle = tokio::spawn(async move {
            loop {
                let accept_res = tokio::select! {
                    biased;
                    _ = cancel.cancelled() => break,
                    res = listener.accept() => res,
                };
                let Ok((mut stream, _)) = accept_res else {
                    continue;
                };
                let ag = agent.clone();
                let c_flag = cancel.clone();
                tokio::spawn(async move {
                    loop {
                        match read_frame::<_, AuthenticatedManagementEnvelope>(&mut stream).await {
                            Ok(Some(env)) => {
                                let resp = ag.execute_authenticated(env, &c_flag).await;
                                if write_frame(&mut stream, &resp).await.is_err() {
                                    break;
                                }
                            }
                            Ok(None) => break,
                            Err(err) => {
                                ag.record_runtime_log(
                                    "WARN",
                                    "ipc",
                                    format!("IPC request frame error: {}", err.message),
                                );
                                let _ = write_frame(&mut stream, &ManagementResponse::Error(err))
                                    .await;
                                break;
                            }
                        }
                    }
                });
            }
        });

        Ok((local_addr, handle))
    }
}
