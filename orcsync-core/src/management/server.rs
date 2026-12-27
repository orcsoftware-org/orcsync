use super::{
    AuthenticatedManagementEnvelope, EventReplayResult, ManagementRequest, ManagementResponse,
    OrcsyncAgent,
};
use crate::domain::{CoreError, ErrorCode};
use crate::platform::CancellationFlag;
use crate::protocol::{read_frame_with_timeout, write_frame};
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;
use tokio::io::AsyncReadExt;
use tokio::net::TcpListener;
use tokio::sync::broadcast::error::RecvError;
use tokio::sync::Semaphore;

/// Maximum concurrent local management IPC connections (ADR-0010 D8).
const MAX_MGMT_CONNECTIONS: usize = 32;
/// Maximum concurrent long-lived event subscriptions (ADR-0010 D8).
const MAX_EVENT_SUBSCRIPTIONS: usize = 8;
/// Idle read timeout for individual management command frames (ADR-0010 D8).
const MGMT_FRAME_READ_TIMEOUT: Duration = Duration::from_secs(30);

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
        let conn_sem = Arc::new(Semaphore::new(MAX_MGMT_CONNECTIONS));
        let sub_sem = Arc::new(Semaphore::new(MAX_EVENT_SUBSCRIPTIONS));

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
                let Ok(conn_permit) = conn_sem.clone().try_acquire_owned() else {
                    let _ = write_frame(
                        &mut stream,
                        &ManagementResponse::Error(CoreError::new(
                            ErrorCode::InternalFailure,
                            "Management IPC connection limit reached",
                        )),
                    )
                    .await;
                    continue;
                };
                let ag = agent.clone();
                let c_flag = cancel.clone();
                let ev_sem = sub_sem.clone();
                tokio::spawn(async move {
                    let _conn_permit = conn_permit;
                    loop {
                        match read_frame_with_timeout::<_, AuthenticatedManagementEnvelope>(
                            &mut stream,
                            MGMT_FRAME_READ_TIMEOUT,
                        )
                        .await
                        {
                            Ok(Some(env)) => {
                                if let ManagementRequest::SubscribeEvents { after_seq } =
                                    env.request
                                {
                                    let Ok(sub_permit) = ev_sem.clone().try_acquire_owned() else {
                                        let _ = write_frame(
                                            &mut stream,
                                            &ManagementResponse::Error(CoreError::new(
                                                ErrorCode::InternalFailure,
                                                "Too many active event subscriptions",
                                            )),
                                        )
                                        .await;
                                        break;
                                    };
                                    let _sub_permit = sub_permit;
                                    Self::handle_event_subscription(
                                        &ag,
                                        &mut stream,
                                        &env.auth_token,
                                        after_seq,
                                        &c_flag,
                                    )
                                    .await;
                                    break;
                                }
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

    async fn handle_event_subscription(
        agent: &OrcsyncAgent,
        stream: &mut tokio::net::TcpStream,
        auth_token: &str,
        after_seq: Option<i64>,
        cancel: &CancellationFlag,
    ) {
        if let Err(err) = agent
            .verify_management_token_cached(auth_token, "read")
            .await
        {
            let _ = write_frame(stream, &ManagementResponse::Error(err)).await;
            return;
        }

        // Subscribe BEFORE inspecting current_seq / replay buffer so zero events can slip between replay and live delivery.
        let mut rx = agent.event_hub().subscribe();
        let current_seq = agent.event_hub().current_seq();

        if write_frame(
            stream,
            &ManagementResponse::EventSubscriptionStarted { current_seq },
        )
        .await
        .is_err()
        {
            return;
        }

        let mut last_sent_seq = after_seq.unwrap_or(current_seq);
        if let Some(since) = after_seq {
            match agent.event_hub().replay_after(since) {
                EventReplayResult::Events(missed) => {
                    for ev in missed {
                        if ev.seq_no <= last_sent_seq {
                            continue;
                        }
                        last_sent_seq = ev.seq_no;
                        if write_frame(stream, &ev).await.is_err() {
                            return;
                        }
                    }
                }
                EventReplayResult::Lagged {
                    current_seq: lag_seq,
                    ..
                } => {
                    let resync = agent.event_hub().make_resync_event("event_buffer_lagged");
                    last_sent_seq = lag_seq.max(resync.seq_no);
                    if write_frame(stream, &resync).await.is_err() {
                        return;
                    }
                }
            }
        }

        let mut eof_probe = [0u8; 1];
        loop {
            tokio::select! {
                biased;
                _ = cancel.cancelled() => break,
                read_res = stream.read(&mut eof_probe) => {
                    match read_res {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                }
                recv_res = rx.recv() => {
                    match recv_res {
                        Ok(ev) => {
                            if ev.seq_no <= last_sent_seq {
                                continue;
                            }
                            last_sent_seq = ev.seq_no;
                            if write_frame(stream, &ev).await.is_err() {
                                break;
                            }
                        }
                        Err(RecvError::Lagged(skipped)) => {
                            let resync = agent
                                .event_hub()
                                .make_resync_event(format!("event_stream_lagged:{skipped}"));
                            last_sent_seq = resync.seq_no;
                            if write_frame(stream, &resync).await.is_err() {
                                break;
                            }
                        }
                        Err(RecvError::Closed) => break,
                    }
                }
            }
        }
    }
}
