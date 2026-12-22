# Rorotify

[🇺🇸 English](../README.md) / [🇨🇳 简体中文](README.zh-CN.md) / [🇯🇵 日本語](README.ja-JP.md) / [🇰🇷 한국어](README.ko-KR.md)

## 目次

- [概要](#概要)
- [ダウンロードと認証](#ダウンロードと認証)
- [ビルドと実行](#ビルドと実行)
- [コントリビュート](#コントリビュート)
- [ライセンス](#ライセンス)

![Rorotify のスクリーンショット](screenshots/client-1.png)

![Rorotify のスクリーンショット](screenshots/client-2.png)

## 概要

### クライアント

Rorotify（`R(ust) + (G)o`）は **Rust と GPUI** で実装した Spotify 用のネイティブデスクトップクライアントです。

- [**TOML 設定ファイル**](features/settings/config-files.md): 画面や再生方法をカスタマイズし、別の端末でも同じ設定を再利用できます。
- [**Vim 風のキーバインド**](features/settings/keybindings.md): キーボードだけで再生キューを編集できます（`/` で検索、`h`/`j`/`k`/`l` で移動、`a` で追加）。

### Gam?

[Gam](features/gam/_index.md)（`Go + Jam`）は、URL や QR コードで友だちを招待し、各端末で Spotify を再生しながらキューと再生位置を同期できる機能です。

[Go の Gam サーバー](features/gam/connection.md)が STUN による WebRTC 直接接続（P2P）と TURN 中継を調整し、メッセージは DTLS 上の MLS（ML-KEM-768、X25519、ChaCha20-Poly1305、ML-DSA-44）で[エンドツーエンド暗号化（E2EE）](features/gam/security.md)されます。

## ダウンロードと認証

### ダウンロード

```bash
# homebrew
brew tap gymynnym/tap
brew trust --cask gymynnym/tap/rorotify
brew install --cask gymynnym/tap/rorotify
xattr -dr com.apple.quarantine /Applications/rorotify.app
# scoop
scoop bucket add gymynnym https://github.com/gymynnym/scoop-bucket
scoop install gymynnym/rorotify
```

- **クライアント**: [最新リリース](https://github.com/gymynnym/rorotify/releases/latest)
- **サーバー**: [GHCR イメージ](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)

> [!IMPORTANT]
> ローカル再生には [Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates) が必要です。**設定 → 再生** からインストールまたは更新するか、`rorotify` と同じフォルダーに配置してください（`ROROTIFY_SOLOIST_BIN` と `PATH` にも対応）。

### 認証

1. Rorotify を起動し、[Spotify Dashboard](https://developer.spotify.com/dashboard) の Client ID（Redirect URI 例: `http://127.0.0.1:43821/callback`、`/callback` パスなら任意のポートが利用可能）と任意の [Soloist](https://developer.spotify.com/dashboard/soloist) API キーを入力します。
2. **Spotifyでログイン** をクリックしてブラウザーで [PKCE ログイン](features/integration/spotify-web-api.md)を完了します。
3. （任意、ローカル再生時）同じネットワーク上の Spotify アプリで `Rorotify` を選んで [Soloist をペアリング](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication#spotify-connect-login)します。

## ビルドと実行

[mise](https://mise.jdx.dev/getting-started.html) をインストールし、リポジトリのルートからクライアントとサーバーをビルドします。

```sh
mise trust
mise install
mise run build
```

- **クライアント**: `./target/debug/rorotify`（Windows は `target/debug/rorotify.exe`）を実行します。不足している[設定ファイル](features/settings/config-files.md)は `~/.config/rorotify/` に自動生成されます。
- **Gam サーバーのセルフホスティング**: 既定のサーバーではなく自前で運用する場合のみ必要です。[デプロイガイド](deploy/server.md)に沿って [GHCR イメージ](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)を運用するか、`GAM_ALLOW_PRIVATE_PEERS=true ./target/rorotify-server` で[ローカルテスト](features/gam/local-development.md)を実行します。

## コントリビュート

開発環境の設定、検証コマンド、プルリクエストの手順は[貢献ガイド](CONTRIBUTING.ja-JP.md)を参照してください。

## ライセンス

[Apache License 2.0](../LICENSE) のもとで公開されています。
