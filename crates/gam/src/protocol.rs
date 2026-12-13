use crate::{
    crypto::PROTOCOL,
    state::{Action, SharedState},
};
use serde::{Deserialize, Serialize};

pub const MAX_MESSAGE: usize = 4 * 1024 * 1024;
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Peer {
    pub id: String,
    pub key: String,
    pub rank: u64,
}
#[derive(Clone, Debug, Default, Serialize, Deserialize, PartialEq)]
pub struct Receipt {
    pub version: u64,
    pub epoch: u64,
    pub revision: u64,
    pub digest: String,
    pub request: String,
    #[serde(default)]
    pub host_key: String,
    pub signature: String,
}
impl Receipt {
    pub fn text(&self, group: &str) -> String {
        format!(
            "receipt\n{PROTOCOL}\n{group}\n{}\n{}\n{}\n{}\n{}\n{}",
            self.version, self.epoch, self.revision, self.digest, self.request, self.host_key
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct View {
    pub group: String,
    pub version: u64,
    pub epoch: u64,
    pub host: String,
    pub candidate: String,
    pub members: Vec<Peer>,
    pub pending: Vec<Peer>,
    pub committed: Receipt,
}
impl View {
    pub fn join_complete(&self, id: &str, state: &SharedState) -> bool {
        self.members.iter().any(|peer| peer.id == id) && state.profiles.contains_key(id)
    }

    pub fn ids(&self) -> Vec<String> {
        self.members
            .iter()
            .map(|participant| participant.id.clone())
            .collect()
    }
    pub fn peer(&self, id: &str) -> Option<&Peer> {
        self.members
            .iter()
            .chain(&self.pending)
            .find(|participant| participant.id == id)
    }
    pub fn ack_text(&self, revision: u64, digest: &str) -> String {
        format!(
            "ack\n{PROTOCOL}\n{}\n{}\n{}\n{revision}\n{digest}",
            self.group, self.version, self.epoch
        )
    }
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct IceServer {
    pub urls: Vec<String>,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub credential: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Vote {
    pub id: String,
    pub signature: String,
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ClientMessage {
    Hello {
        protocol: String,
        group: String,
        id: String,
        key: String,
        invite_key: String,
        proof: String,
        signature: String,
        create: bool,
    },
    Heartbeat,
    Signal {
        to: String,
        data: String,
        signature: String,
    },
    Admit {
        id: String,
    },
    Ready {
        revision: u64,
        digest: String,
    },
    Transfer {
        id: String,
    },
    Confirm {
        version: u64,
        epoch: u64,
        revision: u64,
        digest: String,
        request: String,
        votes: Vec<Vote>,
    },
    Leave,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ServerMessage {
    Challenge {
        nonce: String,
        key: String,
    },
    View {
        view: View,
        ice: Vec<IceServer>,
    },
    Signal {
        from: String,
        data: String,
        signature: String,
    },
    Committed {
        receipt: Receipt,
    },
    Heartbeat,
    Error {
        message: String,
    },
}
pub fn hello_text(nonce: &str, group: &str, id: &str, key: &str, create: bool) -> String {
    format!("hello\n{PROTOCOL}\n{nonce}\n{group}\n{id}\n{key}\n{create}")
}
pub fn signal_text(group: &str, from: &str, to: &str, data: &str) -> String {
    format!(
        "signal\n{PROTOCOL}\n{group}\n{from}\n{to}\n{}",
        crate::crypto::digest(data.as_bytes())
    )
}
#[derive(Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PeerMessage {
    Package {
        bytes: String,
    },
    Welcome {
        bytes: String,
    },
    Commit {
        bytes: String,
    },
    Encrypted {
        bytes: String,
        #[serde(default)]
        proof: String,
    },
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Content {
    Bootstrap {
        state: Box<SharedState>,
        receipt: Receipt,
        recovery: Option<Box<Recovery>>,
    },
    Recover {
        revision: u64,
        digest: String,
    },
    Recovered {
        receipt: Receipt,
        recovery: Box<Recovery>,
    },
    KeyReady {
        epoch: u64,
    },
    BootstrapReady,
    Request {
        id: String,
        action: Action,
    },
    Prepare {
        version: u64,
        epoch: u64,
        revision: u64,
        request: String,
        state: SharedState,
    },
    Ack {
        version: u64,
        epoch: u64,
        revision: u64,
        digest: String,
        signature: String,
    },
    Clock {
        nonce: u64,
        sent_ms: u64,
    },
    ClockReply {
        to: String,
        nonce: u64,
        sent_ms: u64,
        host_ms: u64,
    },
    Position {
        epoch: u64,
        revision: u64,
        item: Option<u64>,
        position_ms: u64,
        playing: bool,
        host_ms: u64,
    },
    Reject {
        to: String,
        request: String,
        message: String,
    },
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Recovery {
    pub version: u64,
    pub epoch: u64,
    pub revision: u64,
    pub request: String,
    pub digest: String,
    pub state: SharedState,
    pub proof: String,
}
impl Recovery {
    pub fn text(&self, group: &str) -> anyhow::Result<String> {
        Ok(format!(
            "prepare\n{}\n{}\n{}\n{}\n{}\n{}\n{}\n{}",
            PROTOCOL,
            group,
            self.version,
            self.epoch,
            self.revision,
            self.request,
            self.digest,
            crate::crypto::digest(&serde_json::to_vec(&self.state)?)
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::Profile;

    #[test]
    fn joining_ends_after_admission_and_profile_sync_even_during_succession() {
        let id = "guest";
        let mut view = View {
            group: "group".into(),
            version: 1,
            epoch: 1,
            host: "host".into(),
            candidate: String::new(),
            members: Vec::new(),
            pending: vec![Peer {
                id: id.into(),
                key: String::new(),
                rank: 2,
            }],
            committed: Receipt::default(),
        };
        let mut state = SharedState::default();
        assert!(!view.join_complete(id, &state));
        view.members.append(&mut view.pending);
        assert!(!view.join_complete(id, &state));
        state.profiles.insert(
            id.into(),
            Profile {
                id: id.into(),
                username: "Guest".into(),
                avatar: None,
            },
        );
        assert!(view.join_complete(id, &state));
        view.host.clear();
        view.candidate = id.into();
        assert!(view.join_complete(id, &state));
        view.members.clear();
        assert!(!view.join_complete(id, &state));
    }
}
