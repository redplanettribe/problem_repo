# Next.js fronts Rust in one container under tini

Sevalla gives an application exactly one public web process, and the skeleton runs frontend and backend on a single 1 GB instance, so both processes share one container.
Next.js owns the public `$PORT` and forwards `/api/*` to Rust with a `rewrites()` rule targeting `API_INTERNAL_URL`, while Rust listens only on `127.0.0.1:8081` and Server Components call it there directly.
`tini` is PID 1 and a small bash entrypoint starts both processes; if either one exits, the container exits, so Sevalla is the only thing that ever restarts anything.
This adds no extra process and no proxy code, and splitting frontend and backend later is mostly an env var change, because the browser keeps calling same-origin `/api`.

## Considered Options

- **Rust (axum) owns the port and proxies pages to Next.js**: browser API calls would skip Node, but it needs custom streaming proxy code in Rust for HTML and RSC payloads, and that code is dead weight once the two are split.
- **Caddy in front of both**: the cleanest path routing, but a third process to supervise and configure on a memory-tight instance, and after a split it would need a new home or be replaced by the rewrite anyway.
- **s6-overlay, supervisord or PM2 as supervisor**: more capable, but heavier, and restarting a crashed child inside the container hides failures from Sevalla.
- **Rust as a separate Sevalla background worker**: the platform-native shape, but a second billed instance, and same-app reachability over the internal hostname is unverified.

## Consequences

- On `SIGTERM` (Sevalla kills 30 s later) the entrypoint stops Node first and waits up to about 20 s for in-flight renders, then stops Rust, which drains for up to about 8 s; stopping both at once would break renders still waiting on Rust.
- Health endpoints live on Rust outside the versioned contract.
  `/api/health/live` never touches the database and backs the liveness probe; `/api/health/ready` runs `SELECT 1` and backs the readiness probe.
  So a database blip never restarts the container, but a broken `DATABASE_URL` keeps the old instance serving during a deploy.
  Both probes go through the public port, so they exercise Node, the rewrite and Rust together.
- Rust sees Node as its TCP peer, so it reads the client from `CF-Connecting-IP`, and only when that peer is loopback ([ADR 0015](0015-login-limits-are-counted-in-postgres-and-bound-to-the-browser.md)).
- Node's heap is capped with `--max-old-space-size=448` so it collects garbage before the container hits the 1 GB limit.
- To keep a split cheap: all cross-process addressing goes through `API_INTERNAL_URL` and `API_BIND_ADDR`, Rust never reads `PORT`, the processes share no filesystem, and the `Dockerfile` stages stay self-contained so separate `backend` and `frontend` targets are a small addition.
- The split itself: a second Sevalla application for the backend, `API_BIND_ADDR=0.0.0.0:$PORT`, `API_INTERNAL_URL` pointed at the backend (internal connection if app-to-app works, public URL otherwise), Rust believing `CF-Connecting-IP` from the frontend's egress as it does from loopback today, and `tini` plus the entrypoint removed.
