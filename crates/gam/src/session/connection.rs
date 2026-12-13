use super::{GamCommand, GamEvent, Identity, Options, SessionActor, Socket};
use crate::{
    crypto::{self, Cipher, Invitation},
    protocol::{ClientMessage, IceServer, Receipt, ServerMessage, View, hello_text, signal_text},
    state::{Profile, SharedState},
    transport::{Description, PeerConnectionState},
};
use anyhow::{Context, Result, bail, ensure};
use async_channel::{Receiver, Sender};
use futures_util::{SinkExt, StreamExt};
use rust_i18n::t;
use std::{
    collections::{BTreeMap, VecDeque},
    time::{Duration, Instant},
};
use tokio_tungstenite::tungstenite::{self, Message};

async fn connect(
    endpoint: &str,
    identity: &Identity,
    invitation: &Invitation,
    create: bool,
    pin: Option<&str>,
) -> Result<(Socket, String, View, Vec<IceServer>)> {
    let parsed = url::Url::parse(endpoint).with_context(|| t!("gam.session.check_server_url"))?;
    ensure!(
        matches!(parsed.scheme(), "ws" | "wss")
            && parsed.username().is_empty()
            && parsed.password().is_none(),
        "{}",
        t!("gam.session.check_server_url")
    );
    let (mut socket, _) = tokio::time::timeout(
        Duration::from_secs(5),
        tokio_tungstenite::connect_async(endpoint),
    )
    .await
    .with_context(|| t!("gam.session.connect_timeout"))??;
    let frame = tokio::time::timeout(Duration::from_secs(5), socket.next())
        .await?
        .with_context(|| t!("gam.session.server_closed"))??;
    let ServerMessage::Challenge { nonce, key } = serde_json::from_slice(&frame.into_data())?
    else {
        bail!("{}", t!("gam.session.invalid_challenge"));
    };
    if let Some(pin) = pin {
        ensure!(pin == key, "{}", t!("gam.session.server_restarted"));
    }
    let text = hello_text(
        &nonce,
        &invitation.group,
        &identity.id,
        &identity.signer.public(),
        create,
    );
    let hello = ClientMessage::Hello {
        protocol: crypto::PROTOCOL.into(),
        group: invitation.group.clone(),
        id: identity.id.clone(),
        key: identity.signer.public(),
        invite_key: invitation.proof_key().public(),
        proof: invitation.proof_key().sign_text(&text)?,
        signature: identity.signer.sign_text(&text)?,
        create,
    };
    socket
        .send(Message::Text(serde_json::to_string(&hello)?.into()))
        .await?;
    let frame = tokio::time::timeout(Duration::from_secs(5), socket.next())
        .await?
        .with_context(|| t!("gam.session.server_closed"))??;
    match serde_json::from_slice(&frame.into_data())? {
        ServerMessage::View { view, ice } => {
            ensure!(
                view.group == invitation.group,
                "{}",
                t!("gam.session.group_mismatch")
            );
            Ok((socket, key, view, ice))
        }
        ServerMessage::Error { message } => bail!(message),
        _ => bail!("{}", t!("gam.session.invalid_server_response")),
    }
}
pub(super) async fn run(
    endpoint: String,
    identity: Identity,
    profile: Profile,
    invite: Option<Invitation>,
    options: Options,
    commands: Receiver<GamCommand>,
    events: Sender<GamEvent>,
) -> Result<()> {
    profile.validate()?;
    ensure!(
        profile.id == identity.id,
        "{}",
        t!("gam.session.profile_id_mismatch")
    );
    let creator = invite.is_none();
    let invitation = invite.unwrap_or_else(Invitation::create);
    let cipher = Cipher::new(
        identity.id.clone(),
        identity.signer.clone(),
        invitation.clone(),
        creator,
    )?;
    let (socket, server_key, view, ice) = tokio::select! {
        _ = events.closed() => return Ok(()),
        result = connect(&endpoint, &identity, &invitation, creator, None) => result?,
    };
    let (peer_tx, peer_rx) = async_channel::bounded(128);
    let now = Instant::now();
    let mut state = SharedState::default();
    if creator {
        state.default_permissions = options.default_permissions;
        state.profiles.insert(profile.id.clone(), profile.clone());
        state
            .permissions
            .insert(profile.id.clone(), options.default_permissions);
    }
    let mut actor = SessionActor {
        endpoint,
        identity,
        invitation,
        profile,
        options,
        socket,
        server_key,
        view,
        ice,
        cipher,
        peers: BTreeMap::new(),
        events: events.clone(),
        peer_tx,
        peer_rx,
        commands,
        state,
        receipt: Receipt::default(),
        prepared: BTreeMap::new(),
        pending_digest: None,
        requests: VecDeque::new(),
        packages: VecDeque::new(),
        barrier: None,
        started: now,
        last_control: now,
        last_host: now,
        reconnecting: false,
        observed: None,
        playback_sample: (None, 0, false, now),
        clock_offset: 0,
        best_rtt: u64::MAX,
        profile_sent: creator,
        checkpoint: None,
        waiting_frames: VecDeque::new(),
    };
    let _ = actor
        .events
        .send(GamEvent::Joined {
            invitation: actor.invitation.url(),
        })
        .await;
    let result = tokio::select! {
        _ = events.closed() => Ok(()),
        result = actor.run_loop() => result,
    };
    for peer in actor.peers.values() {
        peer.close().await;
    }
    let _ = actor.send_control(ClientMessage::Leave).await;
    result
}

impl SessionActor {
    pub(super) async fn send_control(&mut self, message: ClientMessage) -> Result<()> {
        tokio::time::timeout(
            Duration::from_secs(3),
            self.socket
                .send(Message::Text(serde_json::to_string(&message)?.into())),
        )
        .await
        .with_context(|| t!("gam.session.control_timeout"))??;
        Ok(())
    }

    pub(super) async fn handle_control_frame(
        &mut self,
        frame: Option<tungstenite::Result<Message>>,
    ) -> Result<()> {
        match frame {
            Some(Ok(Message::Text(text))) => {
                ensure!(
                    text.len() <= 256 * 1024,
                    "{}",
                    t!("gam.session.control_response_too_large")
                );
                self.last_control = Instant::now();
                self.handle_server_message(serde_json::from_str(&text)?)
                    .await?;
            }
            Some(Ok(Message::Ping(bytes))) => self.socket.send(Message::Pong(bytes)).await?,
            Some(Ok(Message::Pong(_))) => {}
            _ => self.reconnect().await?,
        }
        Ok(())
    }

    async fn reconnect(&mut self) -> Result<()> {
        let _ = self.events.try_send(GamEvent::Status(
            t!("gam.session.status_control_recovering").into_owned(),
        ));
        while self.last_control.elapsed() < Duration::from_secs(15) {
            if let Ok((socket, key, view, ice)) = connect(
                &self.endpoint,
                &self.identity,
                &self.invitation,
                false,
                Some(&self.server_key),
            )
            .await
            {
                self.socket = socket;
                self.server_key = key;
                self.last_control = Instant::now();
                self.update_view(view, ice).await?;
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }
        bail!("{}", t!("gam.session.connection_expired"))
    }

    async fn handle_server_message(&mut self, message: ServerMessage) -> Result<()> {
        match message {
            ServerMessage::View { view, ice } => self.update_view(view, ice).await?,
            ServerMessage::Signal {
                from,
                data,
                signature,
            } => {
                let key = self
                    .view
                    .peer(&from)
                    .with_context(|| t!("gam.session.member_not_found"))?
                    .key
                    .clone();
                crypto::verify(
                    &key,
                    &signal_text(&self.invitation.group, &from, &self.identity.id, &data),
                    &signature,
                )?;
                let description: Description = serde_json::from_str(&data)?;
                if description.description.sdp_type == webrtc::peer_connection::RTCSdpType::Offer {
                    if let Some(previous) = self.peers.remove(&from) {
                        previous.close().await;
                    }
                    let peer = PeerConnectionState::create(
                        from.clone(),
                        description.generation.clone(),
                        &self.ice,
                        self.options.relay_only,
                        self.peer_tx.clone(),
                    )
                    .await?;
                    peer.accept(description.description).await?;
                    self.peers.insert(from, peer);
                } else if let Some(peer) = self.peers.get(&from)
                    && peer.generation == description.generation
                {
                    peer.accept(description.description).await?;
                }
            }
            ServerMessage::Committed { receipt } => self.apply_commit(receipt)?,
            ServerMessage::Error { message } => {
                let _ = self.events.try_send(GamEvent::Error(message));
            }
            ServerMessage::Heartbeat => {}
            ServerMessage::Challenge { .. } => {
                bail!("{}", t!("gam.session.invalid_control_session"))
            }
        }
        Ok(())
    }
}
