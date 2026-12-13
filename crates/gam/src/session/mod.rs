mod actor;
mod commit;
mod connection;
mod membership;
mod peers;
mod playback;
mod recovery;

use crate::{
    crypto::{self, Cipher, Invitation, SigningKey},
    protocol::{IceServer, Receipt, Recovery, View},
    state::{Action, Permissions, Profile, SharedState},
    transport::{PeerConnectionState, PeerEvent},
};
use async_channel::{Receiver, Sender};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    time::Instant,
};
use tokio::net::TcpStream;
use tokio_tungstenite::{MaybeTlsStream, WebSocketStream};

#[derive(Clone)]
pub struct Identity {
    pub id: String,
    pub signer: SigningKey,
}
impl Identity {
    pub fn create() -> Self {
        Self {
            id: crypto::identifier(),
            signer: SigningKey::create(),
        }
    }
}
#[derive(Clone, Default)]
pub struct Options {
    pub relay_only: bool,
    pub default_permissions: Permissions,
}
pub enum GamCommand {
    Request(Action),
    Transfer(String),
    Leave,
    Observe {
        item: Option<u64>,
        position_ms: u64,
        playing: bool,
    },
}
#[derive(Clone)]
pub enum GamEvent {
    Joined {
        invitation: String,
    },
    Snapshot {
        view: Box<View>,
        state: Box<SharedState>,
    },
    Position {
        item: Option<u64>,
        position_ms: u64,
        playing: bool,
    },
    Status(String),
    Error(String),
    Left,
}
pub struct GamConnection {
    commands: Sender<GamCommand>,
}
impl GamConnection {
    pub fn start(
        endpoint: String,
        identity: Identity,
        profile: Profile,
        invitation: Option<Invitation>,
        options: Options,
    ) -> (Self, Receiver<GamEvent>) {
        let (commands, receiver) = async_channel::bounded(32);
        let (events, updates) = async_channel::bounded(64);
        std::thread::spawn(move || {
            let result = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .enable_all()
                .build()
                .map_err(anyhow::Error::from)
                .and_then(|runtime| {
                    runtime.block_on(connection::run(
                        endpoint,
                        identity,
                        profile,
                        invitation,
                        options,
                        receiver,
                        events.clone(),
                    ))
                });
            if let Err(error) = result {
                let _ = events.send_blocking(GamEvent::Error(error.to_string()));
            }
            let _ = events.send_blocking(GamEvent::Left);
        });
        (Self { commands }, updates)
    }

    pub fn send(&self, command: GamCommand) -> bool {
        self.commands.try_send(command).is_ok()
    }

    pub fn sender(&self) -> Sender<GamCommand> {
        self.commands.clone()
    }
}
impl Drop for GamConnection {
    fn drop(&mut self) {
        let _ = self.commands.try_send(GamCommand::Leave);
        self.commands.close();
    }
}

type Socket = WebSocketStream<MaybeTlsStream<TcpStream>>;
struct PreparedProposal {
    state: SharedState,
    revision: u64,
    request: String,
    digest: String,
    recovery: Recovery,
    votes: BTreeMap<String, String>,
    sent: bool,
}
struct MembershipBarrier {
    peer: Option<String>,
    epoch: u64,
    ready: BTreeSet<String>,
    bootstrap: bool,
    admission: bool,
    early_profile: Option<(String, Profile)>,
}
struct SessionActor {
    endpoint: String,
    identity: Identity,
    invitation: Invitation,
    profile: Profile,
    options: Options,
    socket: Socket,
    server_key: String,
    view: View,
    ice: Vec<IceServer>,
    cipher: Cipher,
    peers: BTreeMap<String, PeerConnectionState>,
    events: Sender<GamEvent>,
    peer_tx: Sender<PeerEvent>,
    peer_rx: Receiver<PeerEvent>,
    commands: Receiver<GamCommand>,
    state: SharedState,
    receipt: Receipt,
    prepared: BTreeMap<String, PreparedProposal>,
    pending_digest: Option<String>,
    requests: VecDeque<(String, String, Action)>,
    packages: VecDeque<(String, Vec<u8>)>,
    barrier: Option<MembershipBarrier>,
    started: Instant,
    last_control: Instant,
    last_host: Instant,
    reconnecting: bool,
    observed: Option<(Option<u64>, u64, bool, Instant)>,
    playback_sample: (Option<u64>, u64, bool, Instant),
    clock_offset: i64,
    best_rtt: u64,
    profile_sent: bool,
    checkpoint: Option<Recovery>,
    waiting_frames: VecDeque<(String, Vec<u8>)>,
}

impl SessionActor {
    fn is_host(&self) -> bool {
        self.view.host == self.identity.id
    }

    fn publish(&self) {
        let _ = self.events.try_send(GamEvent::Snapshot {
            view: Box::new(self.view.clone()),
            state: Box::new(self.state.clone()),
        });
    }
}
