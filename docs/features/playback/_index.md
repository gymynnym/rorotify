# Playback

[🇺🇸 English](_index.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](_index.ko-KR.md)

Rorotify manages the playback queue, uses Soloist for local track playback, and connects to the Spotify Web API to control external devices. The current track, album artwork, and playback position reflect the actual playback state. The progress bar interpolates elapsed time locally from the last received position.

Build with `mise run apps:client:build` and run with `mise exec -- cargo run -p rorotify`. Run `mise exec -- cargo run -p rorotify -- --check-integration` to verify connectivity without printing credentials.

- [Progress Bar](progress-bar.md)
- [Play/Pause](play-pause.md)
- [Device Selection](device-selection.md)
- [Volume](volume.md)
- [Shuffle](shuffle.md)
- [Repeat Mode](repeat-mode.md)
- [Playback Queue](queue.md)
