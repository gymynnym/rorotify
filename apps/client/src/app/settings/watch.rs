use crate::{
    app::Client,
    config::{
        Config,
        watch::{FileWatch, Snapshot},
    },
};
use gpui::{Context, Task, Window};
use std::{path::Path, time::Duration};

impl Client {
    pub(in crate::app) fn watch_settings(
        path: &Path,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let path = path.to_owned();
        let os = cx.platform_info().os;
        let executor = cx.background_executor().clone();
        cx.spawn_in(window, async move |client, cx| {
            let watcher = FileWatch::start(&path).ok();
            let mut rescan = true;
            loop {
                if !rescan {
                    if let Some(watcher) = &watcher {
                        if watcher.changes.recv().await.is_err() {
                            break;
                        }
                        loop {
                            executor.timer(Duration::from_millis(120)).await;
                            if watcher.changes.try_recv().is_err() {
                                break;
                            }
                        }
                    } else {
                        executor.timer(Duration::from_secs(2)).await;
                    }
                }
                let Ok(version) = client.read_with(cx, |client, _| client.config.save_version)
                else {
                    break;
                };
                let source = path.clone();
                let snapshot = executor
                    .spawn(async move { Snapshot::read(&source, os) })
                    .await;
                let Ok(retry) = client.update_in(cx, |client, window, cx| {
                    if version != client.config.save_version {
                        return true;
                    }
                    client.reload_settings(snapshot, window, cx);
                    false
                }) else {
                    break;
                };
                rescan = retry;
            }
        })
    }

    fn reload_settings(&mut self, snapshot: Snapshot, window: &mut Window, cx: &mut Context<Self>) {
        let changes = snapshot.apply(&mut self.config, &mut self.themes, &mut self.bindings);
        if let Some(previous) = changes.previous {
            self.apply_config_changes(&previous, changes.themes, window, cx);
            self.refresh_clean_settings(window, cx);
        } else if changes.themes {
            self.refresh_appearance(window, cx);
        } else if !changes.errors && !changes.bindings {
            return;
        }
        if self.config.has_pending_changes() {
            self.schedule_config_save(cx);
        }
        cx.notify();
    }

    pub(super) fn apply_config_changes(
        &mut self,
        previous: &Config,
        themes_changed: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if previous.cache != self.config.value.cache {
            crate::app::artwork::configure(self.config.value.cache.artwork, cx);
        }
        if previous.playback.audio_quality != self.config.value.playback.audio_quality {
            self.playback
                .set_audio_quality(self.config.value.playback.audio_quality);
        }
        if previous.playback.volume != self.config.value.playback.volume {
            self.playback.set_volume(self.config.value.playback.volume);
        }
        if previous.playback.external_device_queue
            != self.config.value.playback.external_device_queue
        {
            self.playback
                .set_external_device_queue(self.config.value.playback.external_device_queue);
        }
        if self.gam.active()
            && previous.gam.profile != self.config.value.gam.profile
            && let Err(error) = self.current_gam_profile().and_then(|profile| {
                self.playback
                    .request_gam(rorotify_gam::state::Action::SetProfile { profile })
            })
        {
            self.gam.error = Some(error.to_string());
        }
        if themes_changed
            || previous.window.zoom != self.config.value.window.zoom
            || previous.appearance != self.config.value.appearance
            || previous.themes != self.config.value.themes
        {
            self.refresh_appearance(window, cx);
        }
        if previous.effect != self.config.value.effect {
            self.sync_effect(cx);
        }
        if previous.sidebars != self.config.value.sidebars {
            self.library_collapsed = self.config.value.sidebars.library.collapsed;
            self.queue_collapsed = self.config.value.sidebars.queue.collapsed;
        }
        if previous.library.selected_tab != self.config.value.library.selected_tab
            || previous.library.view_mode != self.config.value.library.view_mode
        {
            let library = self.config.value.library.clone();
            self.apply_library_preferences(&library, window, cx);
        }
        let bounds = &self.config.value.window;
        if previous.window.width != bounds.width || previous.window.height != bounds.height {
            window.resize(gpui::size(gpui::px(bounds.width), gpui::px(bounds.height)));
        }
        if previous.window.maximized != bounds.maximized
            && bounds.maximized != window.is_maximized()
        {
            window.zoom_window();
        }
        if previous.playback != self.config.value.playback {
            self.notify_playback(cx);
        }
    }

    pub(super) fn refresh_appearance(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        crate::appearance::apply(&self.config.value, &self.themes, Some(window), cx);
        self.queue_region.update(cx, |_, cx| cx.notify());
        self.notify_playback(cx);
    }
}
