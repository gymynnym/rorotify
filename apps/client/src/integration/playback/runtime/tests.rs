use super::{local::local_device, *};
use std::thread;
#[test]
fn early_exit_is_not_a_completed_track() {
    let state = PlaybackState {
        track: Some(Track {
            duration_ms: 10000,
            ..Default::default()
        }),
        position_ms: 1000,
        ..Default::default()
    };
    let session = TrackSession {
        instance: 1,
        paused: false,
        track: Track::default(),
        last: Some(state),
    };
    assert!(!session.completed(true));
    assert!(!session.completed(false));
}

#[test]
fn only_successful_end_near_track_boundary_advances_queue() {
    let state = PlaybackState {
        track: Some(Track {
            duration_ms: 10000,
            ..Default::default()
        }),
        position_ms: 10000,
        ..Default::default()
    };
    let session = TrackSession {
        instance: 1,
        paused: false,
        track: Track::default(),
        last: Some(state),
    };
    assert!(session.completed(true));
    assert!(!session.completed(false));
}
fn test_runtime(events: &Sender<PlaybackEvent>) -> PlaybackRuntime<'_> {
    let credentials = Credentials {
        config_path: Default::default(),
        state_path: Default::default(),
        client_id: "test-client".into(),
        access_token: "test-access".into(),
        refresh_token: "test-refresh".into(),
        expiry: None,
        soloist_key: None,
    };
    PlaybackRuntime {
        quality: Default::default(),
        volume: Arc::new(Mutex::new(crate::config::Playback::DEFAULT_VOLUME)),
        initial_volume: None,
        api: Spotify::new(credentials).unwrap(),
        local: None,
        events,
        state: PlaybackState {
            playing: true,
            device: Some(local_device(true, false)),
            ..Default::default()
        },
        session: None,
        single_track_mode: true,
        remote_polling: false,
        devices_requested: false,
        paired: true,
        poll_at: Instant::now(),
        devices_at: Instant::now(),
        reconnect_at: Instant::now(),
    }
}

fn track_session(paused: bool) -> TrackSession {
    let track = Track {
        uri: "spotify:track:test".into(),
        duration_ms: 100_000,
        ..Default::default()
    };
    TrackSession {
        instance: 42,
        paused,
        track: track.clone(),
        last: Some(PlaybackState {
            track: Some(track),
            position_ms: 12_345,
            playing: !paused,
            ..Default::default()
        }),
    }
}

#[test]
fn paused_timeout_keeps_the_session_and_allows_local_edits_and_retry() {
    let (events, receiver) = async_channel::unbounded();
    let mut runtime = test_runtime(&events);
    runtime.finish_track(track_session(true), TrackExit::Timeout);
    assert!(
        matches!(receiver.try_recv(), Ok(PlaybackEvent::State(state))
        if !state.playing && state.position() == 12_345 && state.device.as_ref().unwrap().active)
    );
    assert!(receiver.is_empty());
    assert_eq!(runtime.session.as_ref().unwrap().instance, 42);
    assert_eq!(
        runtime.state.track.as_ref().unwrap().uri,
        "spotify:track:test"
    );
    for command in [
        PlaybackCommand::Pause,
        PlaybackCommand::Seek(32_100),
        PlaybackCommand::Volume(64),
    ] {
        runtime
            .command(&PlaybackRequest { id: 43, command })
            .unwrap();
    }
    assert_eq!(runtime.state.position(), 32_100);
    assert_eq!(runtime.local_volume(), 64);
    assert!(runtime.local.is_none());
    let resume = PlaybackRequest {
        id: 44,
        command: PlaybackCommand::Play,
    };
    assert!(runtime.command(&resume).is_err());
    assert_eq!(runtime.session.as_ref().unwrap().instance, 42);
    assert!(!runtime.state.playing);
    assert_eq!(runtime.state.position(), 32_100);
    runtime.stop_track();
    assert!(runtime.session.is_none());
    assert!(runtime.state.track.is_none());
}

#[test]
fn playback_stalls_and_unrelated_paused_exits_still_interrupt_the_track() {
    for (paused, exit) in [
        (false, TrackExit::Timeout),
        (true, TrackExit::Failure),
        (false, TrackExit::Failure),
    ] {
        let (events, receiver) = async_channel::unbounded();
        let mut runtime = test_runtime(&events);
        runtime.finish_track(track_session(paused), exit);
        assert!(runtime.session.is_none());
        assert!(matches!(receiver.try_recv(), Ok(PlaybackEvent::State(_))));
        assert!(matches!(
            receiver.try_recv(),
            Ok(PlaybackEvent::TrackEnded {
                instance: 42,
                completed: false
            })
        ));
    }
}

#[test]
fn full_channel_preserves_command_results_and_track_end_in_order() {
    let (events, receiver) = async_channel::bounded(1);
    events
        .try_send(PlaybackEvent::State(PlaybackState::default()))
        .unwrap();
    let producer = thread::spawn(move || {
        let runtime = test_runtime(&events);
        runtime.emit(PlaybackEvent::CommandFinished(1));
        runtime.emit(PlaybackEvent::CommandFailed {
            id: 2,
            message: "failed".into(),
        });
        runtime.emit(PlaybackEvent::TrackEnded {
            instance: 1,
            completed: true,
        });
    });
    assert!(matches!(
        receiver.recv_blocking(),
        Ok(PlaybackEvent::State(_))
    ));
    assert!(matches!(
        receiver.recv_blocking(),
        Ok(PlaybackEvent::CommandFinished(1))
    ));
    assert!(matches!(
        receiver.recv_blocking(),
        Ok(PlaybackEvent::CommandFailed { id: 2, .. })
    ));
    assert!(matches!(
        receiver.recv_blocking(),
        Ok(PlaybackEvent::TrackEnded {
            instance: 1,
            completed: true
        })
    ));
    producer.join().unwrap();
}

#[test]
fn stopping_local_playback_clears_device_activity_without_remote_commands() {
    let (events, receiver) = async_channel::bounded(8);
    let mut runtime = test_runtime(&events);
    runtime
        .command(&PlaybackRequest {
            id: 1,
            command: PlaybackCommand::StopTrack,
        })
        .unwrap();
    assert!(!runtime.state.playing);
    assert!(runtime.state.track.is_none());
    assert!(!runtime.state.device.as_ref().unwrap().active);
    assert!(matches!(
        receiver.try_recv().unwrap(),
        PlaybackEvent::State(_)
    ));
    assert!(matches!(
        receiver.try_recv().unwrap(),
        PlaybackEvent::Soloist { active: false, .. }
    ));
    runtime.single_track_mode = false;
    runtime.poll();
    assert!(receiver.try_recv().is_err());
}

#[test]
fn soloist_updates_preserve_active_sessions_and_reenable_idle_reconnect() {
    let (events, receiver) = async_channel::bounded(2);
    let mut runtime = test_runtime(&events);
    runtime.api.credentials.soloist_key = Some("test-key".into());
    runtime.session = Some(TrackSession {
        instance: 1,
        paused: false,
        track: Track::default(),
        last: None,
    });
    assert!(runtime.prepare_soloist_update().is_err());
    assert!(runtime.session.is_some());
    assert!(receiver.is_empty());
    runtime.session = None;
    runtime.reconnect_at = Instant::now() + Duration::from_secs(30);
    runtime.prepare_soloist_update().unwrap();
    assert!(!runtime.single_track_mode);
    assert!(runtime.reconnect_at <= Instant::now());
    assert!(matches!(
        receiver.try_recv(),
        Ok(PlaybackEvent::Soloist { active: false, .. })
    ));
}

#[test]
fn missing_soloist_key_does_not_interrupt_external_playback() {
    let (events, receiver) = async_channel::bounded(4);
    let mut runtime = test_runtime(&events);
    runtime.remote_polling = true;
    runtime.single_track_mode = false;
    let transfer = PlaybackRequest {
        id: 1,
        command: PlaybackCommand::TransferLocal {
            track: Some(Track::default()),
            position_ms: 0,
        },
    };
    assert!(runtime.command(&transfer).is_err());
    assert!(runtime.remote_polling);
    assert!(runtime.state.playing);
    assert!(receiver.is_empty());
}

#[test]
fn reconcile_local_volume_preserves_expected_initial_volume_and_tracks_later_changes() {
    let (events, _receiver) = async_channel::bounded(4);
    let mut runtime = test_runtime(&events);
    runtime.set_local_volume(75);
    runtime.initial_volume = Some(InitialVolume::Pending(75));

    runtime.state.volume = Some(40);
    runtime.reconcile_local_volume();
    assert_eq!(runtime.state.volume, Some(75));
    assert_eq!(runtime.local_volume(), 75);

    runtime.initial_volume = Some(InitialVolume::Pending(75));
    runtime.state.volume = Some(75);
    runtime.reconcile_local_volume();
    assert_eq!(runtime.initial_volume, None);
    assert_eq!(runtime.state.volume, Some(75));

    runtime.state.volume = Some(62);
    runtime.reconcile_local_volume();
    assert_eq!(runtime.local_volume(), 62);
}

#[test]
#[ignore = "Requires ROROTIFY_SOLOIST_BIN and local network access"]
fn unpaired_soloist_stays_available_after_playback_requests() {
    let binary = std::env::var_os("ROROTIFY_SOLOIST_BIN").expect("Specify a Soloist executable");
    assert!(std::path::Path::new(&binary).is_file());
    let directory = tempfile::tempdir().unwrap();
    let (events, receiver) = async_channel::bounded(16);
    let mut runtime = test_runtime(&events);
    let key = "test-key";
    runtime.api.credentials.soloist_key = Some(key.into());
    runtime.paired = false;
    runtime.single_track_mode = false;
    runtime.local = Some(
        Soloist::launch_in(
            key,
            None,
            AudioQuality::SpotifyDefault,
            crate::config::Playback::DEFAULT_VOLUME,
            directory.path(),
            &directory.path().join("cache"),
        )
        .unwrap(),
    );
    let verify_pairing = |runtime: &mut PlaybackRuntime<'_>| {
        let deadline = Instant::now() + Duration::from_secs(3);
        while receiver.is_empty() && Instant::now() < deadline {
            runtime.read_local();
        }
        assert!(matches!(
            receiver.try_recv(),
            Ok(PlaybackEvent::Soloist {
                paired: false,
                pairing_required: true,
                ..
            })
        ));
    };
    verify_pairing(&mut runtime);
    let track = Track {
        uri: "spotify:track:2fFlmlePz9hrVMv4LvdQxN".into(),
        ..Default::default()
    };
    for command in [
        PlaybackCommand::StartTrack(track.clone()),
        PlaybackCommand::TransferLocal {
            track: Some(track),
            position_ms: 0,
        },
    ] {
        let error = runtime
            .command(&PlaybackRequest { id: 1, command })
            .unwrap_err();
        assert_eq!(error.to_string(), t!("playback.status.select_device_hint"));
        assert!(!runtime.single_track_mode);
        assert!(runtime.session.is_none());
        let local = runtime.local.as_mut().unwrap();
        assert!(local.owned());
        assert!(local.exit_status().unwrap().is_none());
        local.send("get_auth_state", serde_json::json!({})).unwrap();
        verify_pairing(&mut runtime);
    }
}
