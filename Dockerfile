# syntax=docker/dockerfile:1

# Every toolchain is pinned here and in its native pin file (ADR 0005, layout decision #19).
# Images are digest-pinned; Renovate refreshes the digests.

FROM rust:1.100.1-slim-trixie@sha256:391b75c3f92c9be38199a8c5b93a4e05394f1b33e288aac99f327706f918a578 AS rust-base

FROM node:26.14.0-trixie-slim@sha256:0266f6c9d930c7e62881a56f737231ea23fc02b0e96703da0784a09032f71389 AS node-base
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
    && apt-get install -y --no-install-recommends ca-certificates curl xz-utils \
    && rm -rf /var/lib/apt/lists/*
# renovate: datasource=github-releases depName=watchexec/watchexec extractVersion=^v(?<version>.*)$
ARG WATCHEXEC_VERSION=2.8.0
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
RUN rustup component add rustfmt clippy \
    && mkdir -p /usr/local/cargo/registry /usr/local/cargo/git /app/backend/target /home/dev \
    && chmod 777 /usr/local/cargo /usr/local/cargo/registry /usr/local/cargo/git /app/backend/target /home/dev
ENV HOME=/home/dev
WORKDIR /app/backend

FROM node-base AS frontend-dev
RUN mkdir -p /app/frontend/node_modules /app/frontend/.next /home/dev/.local/share/pnpm \
    && chmod -R 777 /app/frontend/node_modules /app/frontend/.next /home/dev
ENV HOME=/home/dev \
    NEXT_TELEMETRY_DISABLED=1 \
    pnpm_config_store_dir=/home/dev/.local/share/pnpm/store
WORKDIR /app/frontend
