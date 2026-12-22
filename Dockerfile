# syntax=docker/dockerfile:1@sha256:572cebbc2b15e6f84c077742952674889cb63cd5e9b80abdffcbe587b6f19183

# Every toolchain is pinned here and in its native pin file (ADR 0005, layout decision #19).
# Images are digest-pinned; Renovate refreshes the digests.

FROM rust:1.100.1-slim-trixie@sha256:bdf548b9314415469f081d13981d641e7720fb716ca288af2006993cdf8fd819 AS rust-base

FROM node:26.15.0-trixie-slim@sha256:d1bc497dd8ceb2b022365a924f667bca16d1cfe64079911ede70f426a8346818 AS node-slim
# Every Node of the site, dev and production, takes requests and answers whose headers are up to
# 64 KiB, not 16: the form of a Solution carries two long descriptions in its address. The longest
# address the API writes goes with it (LONGEST_ADDRESS in typed_in_query.rs, ADR 0019).
ENV NODE_OPTIONS=--max-http-header-size=65536

FROM node-slim AS node-base
# Corepack is gone from Node 25+, so pnpm comes from pnpm's official image.
COPY --from=ghcr.io/pnpm/pnpm:12.26.0@sha256:a786cedd8eb12b4952d107fc1fd803b1f5dbd09bbe6b3ff324bdbabcb582e842 /opt/pnpm /opt/pnpm
RUN ln -s /opt/pnpm/pnpm /usr/local/bin/pnpm

# ---------------------------------------------------------------------------------------------
# Dev stages: used by compose.yaml. The repo is bind-mounted at /app, build artifacts live in
# named volumes, and the containers run as the host user so generated files land on the host
# owned by them. Directories that named volumes mount over are world-writable in the image so
# the volumes inherit that on first use.
# ---------------------------------------------------------------------------------------------

FROM rust-base AS backend-dev
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl git xz-utils \
    && rm -rf /var/lib/apt/lists/*
# renovate: datasource=github-releases depName=watchexec/watchexec extractVersion=^v(?<version>.*)$
ARG WATCHEXEC_VERSION=2.9.1
RUN target="$(uname -m)-unknown-linux-gnu" \
    && curl -fsSL "https://github.com/watchexec/watchexec/releases/download/v${WATCHEXEC_VERSION}/watchexec-${WATCHEXEC_VERSION}-${target}.tar.xz" \
    | tar -xJ --strip-components=1 -C /usr/local/bin "watchexec-${WATCHEXEC_VERSION}-${target}/watchexec"
# sqlx-cli writes the committed `.sqlx/` offline query data (`just gen`) and checks it is fresh.
# Keep it on the same minor version as the sqlx crate in backend/Cargo.toml.
# renovate: datasource=crate depName=sqlx-cli
ARG SQLX_CLI_VERSION=0.9.1
RUN cargo install sqlx-cli --version "${SQLX_CLI_VERSION}" --locked \
        --no-default-features --features postgres,completions \
    && rm -rf /usr/local/cargo/registry /usr/local/cargo/git
# cargo-deny checks the dependencies' licenses, bans, sources and advisories (backend/deny.toml).
# ci.yml installs the same version.
# renovate: datasource=github-releases depName=EmbarkStudios/cargo-deny
ARG CARGO_DENY_VERSION=0.22.3
RUN target="$(uname -m)-unknown-linux-musl" \
    && curl -fsSL "https://github.com/EmbarkStudios/cargo-deny/releases/download/${CARGO_DENY_VERSION}/cargo-deny-${CARGO_DENY_VERSION}-${target}.tar.gz" \
    | tar -xz --strip-components=1 -C /usr/local/bin "cargo-deny-${CARGO_DENY_VERSION}-${target}/cargo-deny"
# squawk lints new migrations (backend/.squawk.toml). ci.yml installs the same version.
# renovate: datasource=github-releases depName=sbdchd/squawk extractVersion=^v(?<version>.*)$
ARG SQUAWK_VERSION=2.75.0
RUN arch="$(dpkg --print-architecture | sed 's/^amd64$/x64/')" \
    && curl -fsSL -o /usr/local/bin/squawk \
        "https://github.com/sbdchd/squawk/releases/download/v${SQUAWK_VERSION}/squawk-linux-${arch}" \
    && chmod 755 /usr/local/bin/squawk
# /srv/images is where the image store's volume mounts (IMAGE_STORE_DIRECTORY).
RUN rustup component add rustfmt clippy \
    && mkdir -p /usr/local/cargo/registry /usr/local/cargo/git /app/backend/target /home/dev /srv/images \
    && chmod 777 /usr/local/cargo /usr/local/cargo/registry /usr/local/cargo/git /app/backend/target /home/dev /srv/images
ENV HOME=/home/dev
WORKDIR /app/backend

FROM node-base AS frontend-dev
RUN mkdir -p /app/frontend/node_modules /app/frontend/.next /home/dev/.local/share/pnpm \
    && chmod -R 777 /app/frontend/node_modules /app/frontend/.next /home/dev
ENV HOME=/home/dev \
    NEXT_TELEMETRY_DISABLED=1 \
    pnpm_config_store_dir=/home/dev/.local/share/pnpm/store
WORKDIR /app/frontend

# ---------------------------------------------------------------------------------------------
# Production stages (ADR 0003): one image, Node.js on $PORT in front of the Rust API on
# 127.0.0.1:8081, both started by docker/entrypoint.sh under tini. Each build stage copies only
# its own side of the repo, so separate backend and frontend targets stay a small addition.
# ---------------------------------------------------------------------------------------------

FROM rust-base AS backend-build
WORKDIR /app/backend
COPY backend/ ./
# The build's git SHA, reported by /api/health/live; `dev` when unset.
ARG GIT_SHA=""
# Queries are checked against the committed `.sqlx/` data, with no database at build time.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/usr/local/cargo/git \
    --mount=type=cache,target=/app/backend/target \
    SQLX_OFFLINE=true GIT_SHA="${GIT_SHA}" cargo build --release --locked --bin backend \
    && cp target/release/backend /usr/local/bin/backend

FROM node-base AS frontend-build
ENV NEXT_TELEMETRY_DISABLED=1
WORKDIR /app/frontend
COPY frontend/package.json frontend/pnpm-lock.yaml frontend/pnpm-workspace.yaml ./
RUN --mount=type=cache,target=/root/.local/share/pnpm/store \
    pnpm install --frozen-lockfile
COPY frontend/ ./
RUN pnpm build

FROM node-slim AS runtime
# tini comes from the digest-pinned base's Debian release, which only takes security fixes.
RUN apt-get update \
    && apt-get install -y --no-install-recommends tini \
    && rm -rf /var/lib/apt/lists/*
ENV NODE_ENV=production \
    NEXT_TELEMETRY_DISABLED=1 \
    PORT=8080 \
    API_BIND_ADDR=127.0.0.1:8081 \
    API_INTERNAL_URL=http://127.0.0.1:8081
WORKDIR /app
# Next's standalone server with the dependencies it traced, plus the assets it does not copy.
COPY --from=frontend-build --chown=node:node /app/frontend/.next/standalone ./
COPY --from=frontend-build --chown=node:node /app/frontend/.next/static ./.next/static
COPY --from=frontend-build --chown=node:node /app/frontend/public ./public
COPY --from=backend-build /usr/local/bin/backend /usr/local/bin/backend
COPY docker/entrypoint.sh /usr/local/bin/entrypoint
# Where `just prod-local` mounts the image store's volume, owned by the user that writes to it;
# production keeps pictures in a bucket and never writes here.
RUN mkdir -p /srv/images && chown node:node /srv/images
USER node
EXPOSE 8080
# tini is PID 1: it reaps zombies and forwards signals to the command. The default command runs
# both processes; `backend migrate` in its place is the pre-deploy job (ADR 0007).
ENTRYPOINT ["/usr/bin/tini", "--"]
CMD ["/usr/local/bin/entrypoint"]
