use crate::protocol::{IceServer, MAX_MESSAGE};
use anyhow::{Context, Result, ensure};
use async_channel::{Receiver, Sender};
use bytes::BytesMut;
use serde::{Deserialize, Serialize};
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use webrtc::{
    data_channel::{DataChannel, DataChannelEvent},
    peer_connection::{
        PeerConnection, PeerConnectionBuilder, PeerConnectionEventHandler, RTCConfigurationBuilder,
        RTCIceGatheringState, RTCIceServer, RTCIceTransportPolicy, RTCSdpType,
        RTCSessionDescription,
    },
};

const GATHER_TIMEOUT: Duration = Duration::from_secs(3);
const NEGOTIATION_TIMEOUT: Duration = Duration::from_secs(2 * GATHER_TIMEOUT.as_secs() + 8);

pub enum PeerEvent {
    Description {
        id: String,
        generation: String,
        data: String,
    },
    Open {
        id: String,
        generation: String,
        channel: Arc<dyn DataChannel>,
    },
    Frame {
        id: String,
        generation: String,
        bytes: Vec<u8>,
    },
    Closed {
        id: String,
        generation: String,
    },
}
#[derive(Serialize, Deserialize)]
pub struct Description {
    pub generation: String,
    pub description: RTCSessionDescription,
}
pub struct PeerConnectionState {
    pub id: String,
    pub generation: String,
    pub connection: Arc<dyn PeerConnection>,
    pub channel: Option<Arc<dyn DataChannel>>,
    gather: Receiver<()>,
    events: Sender<PeerEvent>,
    created: Instant,
}
struct Handler {
    id: String,
    generation: String,
    gather: Sender<()>,
    events: Sender<PeerEvent>,
}
#[async_trait::async_trait]
impl PeerConnectionEventHandler for Handler {
    async fn on_ice_gathering_state_change(&self, state: RTCIceGatheringState) {
        if state == RTCIceGatheringState::Complete {
            let _ = self.gather.try_send(());
        }
    }
    async fn on_data_channel(&self, channel: Arc<dyn DataChannel>) {
        watch(
            self.id.clone(),
            self.generation.clone(),
            channel,
            self.events.clone(),
        );
    }
}
fn watch(id: String, generation: String, channel: Arc<dyn DataChannel>, events: Sender<PeerEvent>) {
    tokio::spawn(async move {
        if channel.label().await.ok().as_deref() != Some("gam-mls-pq") {
            let _ = channel.close().await;
            return;
        }
        let mut buffer = Vec::new();
        let mut expected = 0;
        while let Some(event) = channel.poll().await {
            match event {
                DataChannelEvent::OnOpen => {
                    let _ = events
                        .send(PeerEvent::Open {
                            id: id.clone(),
                            generation: generation.clone(),
                            channel: channel.clone(),
                        })
                        .await;
                }
                DataChannelEvent::OnMessage(message) => {
                    let bytes = &message.data;
                    if bytes.len() < 8 {
                        break;
                    }
                    let length = u32::from_be_bytes(bytes[..4].try_into().unwrap()) as usize;
                    let offset = u32::from_be_bytes(bytes[4..8].try_into().unwrap()) as usize;
                    if length == 0
                        || length > MAX_MESSAGE
                        || offset > length
                        || bytes.len() - 8 > length - offset
                    {
                        break;
                    }
                    if offset == 0 {
                        buffer.clear();
                        expected = length;
                    }
                    if offset != buffer.len() || expected != length {
                        break;
                    }
                    buffer.extend_from_slice(&bytes[8..]);
                    if buffer.len() == expected {
                        let _ = events
                            .send(PeerEvent::Frame {
                                id: id.clone(),
                                generation: generation.clone(),
                                bytes: std::mem::take(&mut buffer),
                            })
                            .await;
                        expected = 0;
                    }
                }
                DataChannelEvent::OnClose => break,
                _ => {}
            }
        }
        let _ = channel.close().await;
        let _ = events.send(PeerEvent::Closed { id, generation }).await;
    });
}
impl PeerConnectionState {
    pub async fn create(
        id: String,
        generation: String,
        ice: &[IceServer],
        relay_only: bool,
        events: Sender<PeerEvent>,
    ) -> Result<Self> {
        let servers = ice
            .iter()
            .map(|s| RTCIceServer {
                urls: s.urls.clone(),
                username: s.username.clone(),
                credential: s.credential.clone(),
            })
            .collect();
        let (tx, gather) = async_channel::bounded(1);
        let connection = Arc::new(
            PeerConnectionBuilder::new()
                .with_configuration(
                    RTCConfigurationBuilder::new()
                        .with_ice_servers(servers)
                        .with_ice_transport_policy(if relay_only {
                            RTCIceTransportPolicy::Relay
                        } else {
                            RTCIceTransportPolicy::All
                        })
                        .build(),
                )
                .with_handler(Arc::new(Handler {
                    id: id.clone(),
                    generation: generation.clone(),
                    gather: tx,
                    events: events.clone(),
                }))
                .with_data_channel_send_buffer_limit(MAX_MESSAGE)
                .with_udp_addrs(vec!["0.0.0.0:0".to_owned()])
                .build()
                .await?,
        );
        Ok(Self {
            id,
            generation,
            connection,
            channel: None,
            gather,
            events,
            created: Instant::now(),
        })
    }
    pub fn stalled(&self) -> bool {
        self.channel.is_none() && self.created.elapsed() >= NEGOTIATION_TIMEOUT
    }

    pub async fn offer(&self) -> Result<()> {
        let channel = self
            .connection
            .create_data_channel("gam-mls-pq", None)
            .await?;
        watch(
            self.id.clone(),
            self.generation.clone(),
            channel,
            self.events.clone(),
        );
        let offer = self.connection.create_offer(None).await?;
        self.connection.set_local_description(offer).await?;
        self.describe();
        Ok(())
    }
    pub async fn accept(&self, desc: RTCSessionDescription) -> Result<()> {
        let offer = desc.sdp_type == RTCSdpType::Offer;
        self.connection.set_remote_description(desc).await?;
        if offer {
            let answer = self.connection.create_answer(None).await?;
            self.connection.set_local_description(answer).await?;
            self.describe();
        }
        Ok(())
    }
    fn describe(&self) {
        let gather = self.gather.clone();
        let connection = self.connection.clone();
        let id = self.id.clone();
        let generation = self.generation.clone();
        let events = self.events.clone();
        tokio::spawn(async move {
            let _ = tokio::time::timeout(GATHER_TIMEOUT, gather.recv()).await;
            if let Some(description) = connection.local_description().await
                && let Ok(data) = serde_json::to_string(&Description {
                    generation: generation.clone(),
                    description,
                })
            {
                let _ = events
                    .send(PeerEvent::Description {
                        id,
                        generation,
                        data,
                    })
                    .await;
            }
        });
    }
    pub async fn send(&self, payload: &[u8]) -> Result<()> {
        ensure!(
            !payload.is_empty() && payload.len() <= MAX_MESSAGE,
            "{}",
            rust_i18n::t!("gam.transport.message_too_large")
        );
        let channel = self
            .channel
            .as_ref()
            .with_context(|| rust_i18n::t!("gam.transport.p2p_recovering"))?;
        for (index, chunk) in payload.chunks(12000).enumerate() {
            let mut frame = BytesMut::with_capacity(8 + chunk.len());
            frame.extend_from_slice(&(payload.len() as u32).to_be_bytes());
            frame.extend_from_slice(&((index * 12000) as u32).to_be_bytes());
            frame.extend_from_slice(chunk);
            tokio::time::timeout(Duration::from_secs(2), channel.send(frame))
                .await
                .with_context(|| rust_i18n::t!("gam.transport.p2p_send_timeout"))??;
        }
        Ok(())
    }
    pub async fn close(&self) {
        let _ = self.connection.close().await;
    }
}
