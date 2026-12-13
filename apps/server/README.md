# Rorotify Gam server

Run the published container image from GHCR (`ghcr.io/gymynnym/rorotify-server`) or build locally from source with `go build .`. Run `rorotify-server --version` to check the build version.

The server reads process environment variables at startup. It does not load files automatically. The sample `.env.example` matches the local defaults (the container image sets `GAM_LISTEN=0.0.0.0:8787` and `GAM_TURN_LISTEN=0.0.0.0:3478`). Check `http://127.0.0.1:8787/health` for HTTP availability.

- `GAM_LISTEN` sets the HTTP and WebSocket listener. Use a TLS reverse proxy for public access to `/v1/connect`.
- `GAM_TURN_LISTEN` sets the UDP and TCP listener. Set `GAM_TURN_PUBLIC_IP` to the address clients can reach. Allow the listener and UDP relay ports 49152-49252 through the firewall.
- Enable `GAM_ALLOW_PRIVATE_PEERS=true` only for private testing.
- Set `GAM_ORIGIN` to the exact browser origin if needed.

Restarting the server ends active groups.
