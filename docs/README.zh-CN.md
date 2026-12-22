# Rorotify

[🇺🇸 English](../README.md) / [🇨🇳 简体中文](README.zh-CN.md) / [🇯🇵 日本語](README.ja-JP.md) / [🇰🇷 한국어](README.ko-KR.md)

## 目录

- [概览](#概览)
- [下载与认证](#下载与认证)
- [构建与运行](#构建与运行)
- [贡献代码](#贡献代码)
- [许可证](#许可证)

![Rorotify 截图](screenshots/client-1.png)

![Rorotify 截图](screenshots/client-2.png)

## 概览

### 客户端

Rorotify（`R(ust) + (G)o`）是一款使用 **Rust 和 GPUI** 实现的原生 Spotify 桌面客户端。

- [**TOML 配置文件**](features/settings/config-files.md)：自定义界面与播放方式，并可在多台设备间复用相同配置。
- [**类 Vim 快捷键**](features/settings/keybindings.md)：仅用键盘即可编辑播放队列（`/` 搜索，`h`/`j`/`k`/`l` 移动，`a` 添加）。

### Gam?

[Gam](features/gam/_index.md)（`Go + Jam`）支持通过链接或二维码邀请朋友一起听歌，各设备直接播放 Spotify 音频并同步队列与播放进度。

[Go Gam 服务器](features/gam/connection.md)通过 STUN 协调 WebRTC 点对点（P2P）连接（不可直连时回退到 TURN 中继），所有消息均在 DTLS 之上通过 MLS（ML-KEM-768、X25519、ChaCha20-Poly1305、ML-DSA-44）进行[端到端加密（E2EE）](features/gam/security.md)。

## 下载与认证

### 下载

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

- **客户端**：[最新发布版本](https://github.com/gymynnym/rorotify/releases/latest)
- **服务器**：[GHCR 镜像](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)

> [!IMPORTANT]
> 本机播放需要 [Spotify Soloist](https://developer.spotify.com/personal/documentation/soloist/reference/downloads-and-updates)。可在 **设置 → 播放** 中安装或更新，也可直接放到 `rorotify` 同级目录（同时支持 `ROROTIFY_SOLOIST_BIN` 和 `PATH`）。

### 认证

1. 启动 Rorotify，填入 [Spotify Dashboard](https://developer.spotify.com/dashboard) Client ID（Redirect URI 示例：`http://127.0.0.1:43821/callback`，`/callback` 路径下任意端口均可）与可选的 [Soloist](https://developer.spotify.com/dashboard/soloist) API 密钥。
2. 点击 **使用 Spotify 登录**，在浏览器中完成 [PKCE 登录](features/integration/spotify-web-api.md)。
3. （可选，如需本机播放）在同一局域网的 Spotify 应用中选择 `Rorotify` 完成 [Soloist 配对](https://developer.spotify.com/personal/documentation/soloist/concepts/authentication#spotify-connect-login)。

## 构建与运行

安装 [mise](https://mise.jdx.dev/getting-started.html) 后，在仓库根目录构建客户端与服务器：

```sh
mise trust
mise install
mise run build
```

- **客户端**：运行 `./target/debug/rorotify`（Windows 为 `target/debug/rorotify.exe`），缺失的[配置文件](features/settings/config-files.md)会自动生成在 `~/.config/rorotify/`。
- **自托管 Gam 服务器**：仅在自建服务器而非使用默认地址时需要。可参考[部署指南](deploy/server.md)运行 [GHCR 镜像](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server)，或执行 `GAM_ALLOW_PRIVATE_PEERS=true ./target/rorotify-server` 进行[本地测试](features/gam/local-development.md)。

## 贡献代码

开发环境配置、检查命令与拉取请求流程请参阅[贡献指南](CONTRIBUTING.zh-CN.md)。

## 许可证

本项目基于 [Apache License 2.0](../LICENSE) 开源。
