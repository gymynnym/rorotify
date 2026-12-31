use rorotify_core::Track;
use rorotify_gam::{
    crypto::Invitation,
    protocol::View,
    session::{GamCommand, GamConnection, GamEvent, Identity, Options},
    state::{Action, Permissions, Profile, SharedState},
};
use std::{
    io::{Read, Write},
    net::{TcpListener, TcpStream},
    process::{Child, Stdio},
    sync::{Arc, Mutex},
    time::Duration,
};

struct Server {
    child: Child,
    endpoint: String,
}
impl Server {
    async fn start(turn_ip: &str) -> Self {
        let binary =
            std::env::var("ROROTIFY_GAM_SERVER_BIN").expect("Set ROROTIFY_GAM_SERVER_BIN.");
        let port = || {
            TcpListener::bind("127.0.0.1:0")
                .unwrap()
                .local_addr()
                .unwrap()
                .port()
        };
        let control = port();
        let turn = port();
        let child = std::process::Command::new(binary)
            .env("GAM_LISTEN", format!("127.0.0.1:{control}"))
            .env("GAM_TURN_LISTEN", format!("127.0.0.1:{turn}"))
            .env("GAM_TURN_PUBLIC_IP", turn_ip)
            .env("GAM_ALLOW_PRIVATE_PEERS", "true")
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let server = Self {
            child,
            endpoint: format!("ws://127.0.0.1:{control}/v1/connect"),
        };
        for _ in 0..100 {
            if let Ok(mut socket) = TcpStream::connect(format!("127.0.0.1:{control}")) {
                socket
                    .set_read_timeout(Some(Duration::from_secs(1)))
                    .unwrap();
                socket
                    .write_all(b"GET /health HTTP/1.0\r\nHost: localhost\r\n\r\n")
                    .unwrap();
                let mut response = String::new();
                socket.read_to_string(&mut response).unwrap();
                if response.contains("200 OK") {
                    return server;
                }
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
        panic!("Gam test server failed to start.");
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
#[derive(Default, Clone)]
struct Observed {
    invitation: Option<String>,
    view: Option<View>,
    state: SharedState,
    errors: Vec<String>,
    left: bool,
}
struct Participant {
    identity: Identity,
    connection: Option<GamConnection>,
    observed: Arc<Mutex<Observed>>,
}
impl Participant {
    fn start(endpoint: &str, name: &str, invite: Option<Invitation>, relay_only: bool) -> Self {
        let identity = Identity::create();
        let profile = Profile {
            id: identity.id.clone(),
            username: name.into(),
            avatar: None,
        };
        let (connection, events) = GamConnection::start(
            endpoint.to_owned(),
            identity.clone(),
            profile,
            invite,
            Options {
                relay_only,
                default_permissions: Permissions {
                    add: true,
                    ..Permissions::none()
                },
            },
        );
        let observed = Arc::new(Mutex::new(Observed::default()));
        let updates = observed.clone();
        tokio::spawn(async move {
            while let Ok(event) = events.recv().await {
                let mut value = updates.lock().unwrap();
                match event {
                    GamEvent::Joined { invitation } => value.invitation = Some(invitation),
                    GamEvent::Snapshot { view, state } => {
                        value.view = Some(*view);
                        value.state = *state;
                    }
                    GamEvent::Error(message) => {
                        eprintln!("Gam test error: {message}");
                        value.errors.push(message);
                    }
                    GamEvent::Left => value.left = true,
                    _ => {}
                }
            }
        });
        Self {
            identity,
            connection: Some(connection),
            observed,
        }
    }
    fn action(&self, action: Action) {
        assert!(
            self.connection
                .as_ref()
                .unwrap()
                .send(GamCommand::Request(action))
        );
    }
    async fn until(&self, label: &str, predicate: impl Fn(&Observed) -> bool) -> Observed {
        let limit = tokio::time::Instant::now() + Duration::from_secs(35);
        loop {
            let value = self.observed.lock().unwrap().clone();
            if predicate(&value) {
                return value;
            }
            assert!(
                !value.left,
                "{label}: left unexpectedly: {:?}",
                value.errors
            );
            assert!(
                tokio::time::Instant::now() < limit,
                "{label}: timed out, view {:?}, errors {:?}",
                value.view.as_ref().map(|v| (
                    v.members.len(),
                    v.pending.len(),
                    v.committed.revision,
                    v.host == self.identity.id
                )),
                value.errors
            );
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

fn test_track() -> Track {
    Track {
        uri: format!("spotify:track:{}", "a".repeat(22)),
        title: "Network verification track".into(),
        duration_ms: 180_000,
        ..Default::default()
    }
}

async fn exercise(relay_only: bool) {
    let server = Server::start("127.0.0.1").await;
    let mut host = Participant::start(&server.endpoint, "Host", None, relay_only);
    let created = host.until("create group", |v| v.invitation.is_some()).await;
    let invitation = Invitation::parse(created.invitation.as_ref().unwrap()).unwrap();
    let member = Participant::start(
        &server.endpoint,
        "Member",
        Some(invitation.clone()),
        relay_only,
    );
    member
        .until("two members joined", |v| {
            v.view.as_ref().is_some_and(|v| v.members.len() == 2) && v.state.profiles.len() == 2
        })
        .await;
    println!("joined successfully, force TURN: {relay_only}");
    let track = test_track();
    member.action(Action::Append {
        tracks: vec![track.clone(), track],
    });
    host.until("member appended tracks", |v| {
        v.state.queue.upcoming().count() == 2
    })
    .await;
    member.action(Action::Shuffle { enabled: true });
    member
        .until("unauthorized request rejected", |v| {
            v.errors
                .iter()
                .any(|e| e.to_ascii_lowercase().contains("permission"))
        })
        .await;
    host.action(Action::SetPermissions {
        id: member.identity.id.clone(),
        permissions: Permissions::all(),
    });
    member
        .until("permissions updated", |v| {
            v.state.permissions.get(&member.identity.id) == Some(&Permissions::all())
        })
        .await;
    member.action(Action::Play);
    host.until("shared play", |v| {
        v.state.playing && v.state.queue.current().is_some()
    })
    .await;
    member.action(Action::Seek {
        position_ms: 20_000,
    });
    host.until("shared seek", |v| v.state.position_ms == 20_000)
        .await;
    member.action(Action::Pause);
    let paused = host
        .until("shared pause", |v| {
            !v.state.playing && (20_000..22_000).contains(&v.state.position_ms)
        })
        .await;
    let original = paused.state.queue.pending_ids();
    member.action(Action::EnqueueNext {
        tracks: vec![test_track(), test_track()],
    });
    let inserted = host
        .until("inserted after current", |v| {
            let pending = v.state.queue.pending_ids();
            pending.len() == original.len() + 2 && pending.ends_with(original)
        })
        .await;
    let ids = inserted.state.queue.pending_ids()[..2].to_vec();
    member.action(Action::MoveBlock {
        ids: ids.clone(),
        before: None,
    });
    host.until("moved selected tracks", |v| {
        v.state.queue.pending_ids().ends_with(&ids)
    })
    .await;
    member.action(Action::RemoveBlock { ids });
    let restored = host
        .until("removed selected tracks", |v| {
            v.state.queue.pending_ids() == original
        })
        .await;
    assert_eq!(restored.state.queue.current(), paused.state.queue.current());
    assert_eq!(restored.state.position_ms, paused.state.position_ms);
    assert!(!restored.state.playing);
    let third = Participant::start(
        &server.endpoint,
        "Late Member",
        Some(invitation),
        relay_only,
    );
    third
        .until("join group with committed state", |v| {
            v.view.as_ref().is_some_and(|v| v.members.len() == 3)
                && v.state.queue.current().is_some()
                && v.state.profiles.len() == 3
        })
        .await;
    assert_eq!(
        third.observed.lock().unwrap().state.position_ms,
        paused.state.position_ms
    );
    let skip_only = Permissions {
        skip: true,
        ..Permissions::none()
    };
    host.action(Action::SetPermissions {
        id: third.identity.id.clone(),
        permissions: skip_only,
    });
    third
        .until("skip permission granted", |v| {
            v.state.permissions.get(&third.identity.id) == Some(&skip_only)
        })
        .await;
    let next = paused.state.queue.upcoming().next().unwrap().id;
    third.action(Action::Next);
    let skipped = member
        .until("skip while paused", |v| {
            v.state
                .queue
                .current()
                .is_some_and(|entry| entry.id == next)
        })
        .await;
    assert!(!skipped.state.playing);
    assert_eq!(skipped.state.position_ms, 0);
    println!("permissions and shared queue sync succeeded");
    host.connection.take();
    member
        .until("FIFO host succession", |v| {
            v.view
                .as_ref()
                .is_some_and(|v| v.members.len() == 2 && v.host == member.identity.id)
        })
        .await;
    member.action(Action::Shuffle { enabled: true });
    third
        .until("commit after succession", |v| v.state.queue.shuffled())
        .await;
    assert!(
        member
            .connection
            .as_ref()
            .unwrap()
            .send(GamCommand::Transfer(third.identity.id.clone()))
    );
    third
        .until("manual host transfer", |v| {
            v.view.as_ref().is_some_and(|v| v.host == third.identity.id)
        })
        .await;
    third.action(Action::Shuffle { enabled: false });
    member
        .until("commit after transfer", |v| !v.state.queue.shuffled())
        .await;
    println!("FIFO succession and manual transfer succeeded");
    assert!(host.observed.lock().unwrap().errors.is_empty());
    assert!(third.observed.lock().unwrap().errors.is_empty());
    assert!(
        member
            .observed
            .lock()
            .unwrap()
            .errors
            .iter()
            .all(|error| error.to_ascii_lowercase().contains("permission"))
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires local Gam server binary and network access."]
async fn direct_and_turn_connections_share_state_and_transfer_host() {
    exercise(false).await;
    exercise(true).await;
}

async fn playing_host(endpoint: &str, relay_only: bool) -> (Participant, Invitation) {
    let host = Participant::start(endpoint, "Host", None, relay_only);
    let created = host.until("create group", |v| v.invitation.is_some()).await;
    let invitation = Invitation::parse(created.invitation.as_ref().unwrap()).unwrap();
    host.action(Action::PlayNow {
        track: test_track(),
    });
    host.until("solo playback", |v| v.state.playing).await;
    (host, invitation)
}

async fn join_during_playback(endpoint: &str, relay_only: bool) {
    let (host, invitation) = playing_host(endpoint, relay_only).await;
    let member = Participant::start(endpoint, "Member", Some(invitation), relay_only);
    for participant in [&member, &host] {
        participant
            .until("join during playback", |v| {
                v.view
                    .as_ref()
                    .is_some_and(|v| v.members.len() == 2 && v.pending.is_empty())
                    && v.state.profiles.len() == 2
                    && v.state.playing
                    && v.state.queue.current().is_some()
            })
            .await;
    }
    println!("Joined during playback, force TURN: {relay_only}");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires local Gam server binary and network access."]
async fn direct_join_survives_unreachable_ice_servers() {
    let server = Server::start("127.0.0.2").await;
    join_during_playback(&server.endpoint, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires local Gam server binary and network access."]
async fn first_join_expires_without_a_relay_and_releases_the_slot() {
    let server = Server::start("127.0.0.2").await;
    let (host, invitation) = playing_host(&server.endpoint, true).await;
    let member = Participant::start(&server.endpoint, "Member", Some(invitation), true);
    host.until("pending member", |v| {
        v.view.as_ref().is_some_and(|v| v.pending.len() == 1)
    })
    .await;
    let result = member.until("join timeout", |v| v.left).await;
    assert!(
        result
            .errors
            .iter()
            .any(|error| error.contains("STUN/TURN"))
    );
    host.until("pending slot released", |v| {
        v.view
            .as_ref()
            .is_some_and(|v| v.pending.is_empty() && v.members.len() == 1)
            && v.state.playing
    })
    .await;
    host.action(Action::Pause);
    host.until("host still controls playback", |v| !v.state.playing)
        .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires local Gam server binary and network access."]
async fn cancelling_pending_joins_releases_the_slot_before_timeout() {
    let server = Server::start("127.0.0.2").await;
    let (host, invitation) = playing_host(&server.endpoint, true).await;
    let identity = Identity::create();
    for _ in 0..2 {
        let (connection, events) = GamConnection::start(
            server.endpoint.clone(),
            identity.clone(),
            Profile {
                id: identity.id.clone(),
                username: "Guest".into(),
                avatar: None,
            },
            Some(invitation.clone()),
            Options {
                relay_only: true,
                ..Default::default()
            },
        );
        host.until("join pending", |v| {
            v.view
                .as_ref()
                .is_some_and(|v| v.pending.iter().any(|p| p.id == identity.id))
        })
        .await;
        drop(events);
        drop(connection);
        tokio::time::timeout(
            Duration::from_secs(3),
            host.until("cancel join", |v| {
                v.view
                    .as_ref()
                    .is_some_and(|v| v.pending.is_empty() && v.members.len() == 1)
            }),
        )
        .await
        .expect("pending slot was not released promptly");
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires an explicit Gam endpoint and network access."]
async fn deployed_join_during_playback() {
    let endpoint = std::env::var("ROROTIFY_GAM_TEST_URL").expect("Set ROROTIFY_GAM_TEST_URL.");
    join_during_playback(&endpoint, false).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "Requires an explicit Gam endpoint and network access."]
async fn deployed_turn_join_during_playback() {
    let endpoint = std::env::var("ROROTIFY_GAM_TEST_URL").expect("Set ROROTIFY_GAM_TEST_URL.");
    join_during_playback(&endpoint, true).await;
}
