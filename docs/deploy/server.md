# Gam Server Deployment

[🇺🇸 English](server.md) / [🇰🇷 &#xD55C;&#xAD6D;&#xC5B4;](server.ko-KR.md)

There are two ways to deploy the Gam server: Tailscale self-hosting and public EC2 deployment.

| Category | Tailscale Self-Hosting | Public EC2 Deployment |
| --- | --- | --- |
| Participants | Tailnet users granted access | Internet users who can reach the server |
| Control connection | WSS served via Caddy | WSS served via Caddy |
| STUN/TURN | Server's Tailscale IPv4 address | EC2's static public IPv4 address |
| Operational considerations | Host uptime and Tailnet access policy | Instance cost, TURN bandwidth, and service abuse |

In both setups, the control API listens on `127.0.0.1:8787`. Caddy terminates TLS and proxies `/v1/connect` over WebSocket. STUN/TURN traffic is handled directly by the Go server without passing through a proxy. See [Gam Connection Architecture](../features/gam/connection.md).

## Common Preparation

On Linux (`amd64`, `arm64`), you can pull the [GHCR server image](https://github.com/gymynnym/rorotify/pkgs/container/rorotify-server) and run it directly with Docker. Because the container image defaults to `GAM_LISTEN=0.0.0.0:8787` and `GAM_TURN_LISTEN=0.0.0.0:3478`, configure host firewall rules and port mappings to match your deployment environment.

```sh
docker run -d --name rorotify-server --restart unless-stopped \
  -p 127.0.0.1:8787:8787 \
  -p 3478:3478/udp -p 3478:3478/tcp \
  -p 49152-49252:49152-49252/udp \
  -e GAM_TURN_PUBLIC_IP=203.0.113.10 \
  -e GAM_ALLOW_PRIVATE_PEERS=false \
  ghcr.io/gymynnym/rorotify-server:latest
```

To build from source, run the following from the project root on a machine matching the target operating system and CPU architecture.

```sh
mise run apps:server:test
mise run apps:server:build
```

When running the locally built binary, export the environment variables for your chosen deployment method below and then run `./target/rorotify-server` in the same shell. For continuous operation, run the service under a dedicated non-privileged user account and register the same environment variables in your service manager. Restarting the server terminates all active Gam groups.

## Tailscale Self-Hosting

Connect the server and participant devices to the same Tailnet. Do not forward Gam ports to the public internet on your router.

### Access Scope

In [Tailscale Grants](https://tailscale.com/docs/reference/syntax/grants), specify the allowed user group as the source and the Gam server as the destination. If an existing allow-all rule already applies to the same server, adding a more restrictive rule will not narrow access—review existing rules as well.

| Allowed Ports | Purpose |
| --- | --- |
| `tcp:443` | HTTPS/WSS via Caddy |
| `udp:3478`, `tcp:3478` | STUN/TURN listener |
| `udp:49152-49252` | TURN relay |

In the host firewall, allow inbound traffic to Caddy and the TURN relay sockets only on the Tailscale interface. On Linux, the default interface name is `tailscale0`.

### Server and Client

```sh
GAM_IP="$(tailscale ip -4)"
export GAM_LISTEN=127.0.0.1:8787
export GAM_TURN_LISTEN="${GAM_IP}:3478"
export GAM_TURN_PUBLIC_IP="${GAM_IP}"
export GAM_ALLOW_PRIVATE_PEERS=false
```

Enable MagicDNS and HTTPS certificates in the Tailnet admin console. If Caddy runs under a separate system account (for example, `caddy`), add `TS_PERMIT_CERT_UID=caddy` to `/etc/default/tailscaled` and restart `tailscaled` so Caddy can fetch `*.ts.net` certificates from the local `tailscaled`.

Run Caddy on the same host. Replace the domain in `Caddyfile` with your actual Tailscale hostname and apply the configuration. Caddy automatically handles [certificate issuance and renewal](https://caddyserver.com/docs/automatic-https) and [WebSocket proxying](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy) for `*.ts.net` domains.

```caddyfile
rorotify.example.ts.net {
    reverse_proxy 127.0.0.1:8787
}
```

Update the server URL under `[gam]` in each participant's `~/.config/rorotify/config.toml`, replacing the example hostname with your actual Tailscale domain.

```toml
[gam]
server_url = "wss://rorotify.example.ts.net/v1/connect"
```

## Public EC2 Deployment

**Pre-launch check** — The server currently does not authenticate group creators with separate user accounts. While E2EE protects the queue and user profiles, it does not prevent server resource abuse. Before opening the server to the general public, add rate limiting for group creation along with TURN quotas and bandwidth limits.

### Network and Security Group

Attach an [Elastic IP](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/elastic-ip-addresses-eip.html) to the EC2 instance and point your domain's A record to that IP. Allow only the required inbound traffic in the [EC2 Security Group](https://docs.aws.amazon.com/AWSEC2/latest/UserGuide/infrastructure-security.html) and host firewall.

| Port | Protocol | Allowed Scope |
| --- | --- | --- |
| 80 | TCP | Public access for Caddy HTTP certificate challenges and HTTPS redirects |
| 443 | TCP | Public access for HTTPS/WSS and TLS certificate challenges |
| 3478 | UDP/TCP | Public IP ranges of participants using STUN/TURN |
| 49152-49252 | UDP | Public IP ranges of peers participating in TURN relaying |
| 8787 | TCP | Blocked externally; accessible only from the local proxy |
| 22 | TCP | Blocked externally; use AWS Systems Manager Session Manager for administrative access |

For a public service where participants' public IPs are not known in advance, the STUN/TURN and relay ports must also be open to the internet. Keep administrative ports and the control API origin port blocked externally.

### Server and Client

Replace `203.0.113.10` in the example below with your actual Elastic IP.

```sh
export GAM_LISTEN=127.0.0.1:8787
export GAM_TURN_LISTEN=0.0.0.0:3478
export GAM_TURN_PUBLIC_IP=203.0.113.10
export GAM_ALLOW_PRIVATE_PEERS=false
```

Run Caddy on the same instance. Replace the domain in `Caddyfile` with your actual domain and apply the configuration. Caddy supports [certificate issuance and renewal](https://caddyserver.com/docs/automatic-https) and [WebSocket proxying](https://caddyserver.com/docs/caddyfile/directives/reverse_proxy).

```caddyfile
gam.example.com {
    reverse_proxy 127.0.0.1:8787
}
```

Set the same domain in each participant's `~/.config/rorotify/config.toml`.

```toml
[gam]
server_url = "wss://gam.example.com/v1/connect"
```

## Deployment Verification

1. On the server, run `curl -fsS http://127.0.0.1:8787/health` and verify that it responds with `{"status":"ok"}`.
2. From a participant device, run `curl -fsS https://gam.example.com/health` using the real hostname to verify the certificate and reverse proxy connection. For Tailscale deployments, also verify that unauthorized devices are blocked.
3. From clients on different networks using the same server URL, start a Gam session and verify invitations, queue changes, and host transfer. Because invite URLs contain secret material, do not record them in logs.
4. Run the command below with your deployed server URL to verify both standard connections and forced-TURN connections. Each test creates a temporary group where the host starts playback, a participant joins, and both sides synchronize profiles and the current track. No actual Spotify audio is played.

```sh
ROROTIFY_GAM_TEST_URL=wss://gam.example.com/v1/connect mise exec -- cargo test -p rorotify-gam --test network deployed_ -- --ignored --nocapture
```

Succeeding with a standard connection on the same machine does not guarantee direct connectivity across different networks. If `deployed_turn_join_during_playback` fails, check the following:

- Verify that `GAM_TURN_PUBLIC_IP` is a server address directly reachable from participant devices. STUN/TURN requests cannot pass through an HTTPS proxy address.
- Verify that `GAM_TURN_LISTEN` is bound to the interface receiving external requests. The current client WebRTC implementation uses UDP for TURN, so allowing TCP alone will not relay traffic.
- Check cloud firewalls, host firewalls, and container port mappings for both the STUN/TURN listener port and the UDP relay range. Relay port numbers must match between the host and container.
