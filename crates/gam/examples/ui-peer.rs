use rorotify_core::Track;
use rorotify_gam::{
    crypto::Invitation,
    session::{GamCommand, GamConnection, GamEvent, Identity, Options},
    state::{Action, Profile},
};
use std::time::Duration;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let endpoint = std::env::args()
        .nth(1)
        .unwrap_or_else(|| "ws://127.0.0.1:8787/v1/connect".into());
    let mut link = String::new();
    std::io::stdin().read_line(&mut link)?;
    let invitation = Invitation::parse(link.trim())?;
    let identity = Identity::create();
    let profile = Profile {
        id: identity.id.clone(),
        username: "Integration Test Peer".into(),
        avatar: None,
    };
    let (connection, events) = GamConnection::start(
        endpoint,
        identity.clone(),
        profile,
        Some(invitation),
        Options::default(),
    );
    let limit = tokio::time::sleep(Duration::from_secs(180));
    tokio::pin!(limit);
    let mut appended = false;
    let mut revision = None;
    loop {
        let event = tokio::select! {
            _ = &mut limit => break,
            event = events.recv() => event?,
        };
        match event {
            GamEvent::Snapshot { view, state } => {
                let admitted = view.members.iter().any(|peer| peer.id == identity.id)
                    && state.profiles.contains_key(&identity.id);
                if !appended && admitted {
                    appended = true;
                    let track = state
                        .queue
                        .current()
                        .map(|entry| entry.track.clone())
                        .unwrap_or_else(example_track);
                    connection.send(GamCommand::Request(Action::Append {
                        tracks: vec![track],
                    }));
                }
                if revision != Some(view.committed.revision) {
                    revision = Some(view.committed.revision);
                    println!(
                        "members {}, revision {}, upcoming {}, playing {}",
                        view.members.len(),
                        view.committed.revision,
                        state.queue.pending_ids().len(),
                        state.playing
                    );
                }
            }
            GamEvent::Error(error) => eprintln!("{error}"),
            GamEvent::Left => break,
            _ => {}
        }
    }
    connection.send(GamCommand::Leave);
    Ok(())
}

fn example_track() -> Track {
    Track {
        uri: format!("spotify:track:{}", "a".repeat(22)),
        title: "Long track title added by Gam integration test for ellipsis and full width check"
            .into(),
        artist: "Integration Test Peer".into(),
        duration_ms: 180_000,
        ..Default::default()
    }
}
