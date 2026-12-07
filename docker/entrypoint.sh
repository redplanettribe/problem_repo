#!/usr/bin/env bash
# The production container's command, run under tini as PID 1 (ADR 0003).
#
# Starts the Rust API on API_BIND_ADDR (127.0.0.1:8081) and Next.js on $PORT in front of it.
# If either process exits, the other is stopped and the container exits, so the platform is the
# only thing that ever restarts anything. On SIGTERM (Sevalla kills 30 s later) Node stops first,
# so renders still waiting on Rust can finish, then Rust drains.

set -euo pipefail

# Up to about 20 s for in-flight renders, then about 8 s for Rust to drain: 28 s in all, inside
# Sevalla's 30 s.
readonly NODE_GRACE_SECONDS=20
readonly RUST_GRACE_SECONDS=8
# Collect garbage before the container reaches the 1 GB instance's limit.
readonly NODE_MAX_OLD_SPACE_MB=448

# One line per event in the same shape as the two services' lines: flat JSON by default, as in
# production, or plain text with LOG_FORMAT=pretty. Messages never contain quotes.
log() {
    local level=$1 message=$2
    if [[ "${LOG_FORMAT:-}" == pretty ]]; then
        printf '%s %5s entrypoint: %s\n' "$(date -u +%Y-%m-%dT%H:%M:%SZ)" "${level^^}" "${message}"
    else
        printf '{"timestamp":"%s","level":"%s","service":"entrypoint","message":"%s"}\n' \
            "$(date -u +%Y-%m-%dT%H:%M:%S.%3NZ)" "${level}" "${message}"
    fi
}

# Sends SIGTERM to a child, waits up to its grace period, then sends SIGKILL.
stop() {
    local name=$1 pid=$2 grace=$3
    kill -TERM "${pid}" 2>/dev/null || return 0
    local deadline=$((SECONDS + grace))
    while kill -0 "${pid}" 2>/dev/null; do
        if ((SECONDS >= deadline)); then
            log warn "${name} still running after ${grace}s; killing it"
            kill -KILL "${pid}" 2>/dev/null || true
            break
        fi
        sleep 0.2
    done
    wait "${pid}" 2>/dev/null || true
}

signal=""
trap 'signal=TERM' TERM
trap 'signal=INT' INT

backend serve &
rust_pid=$!
# Docker sets HOSTNAME to the container id; Next's standalone server binds to it.
HOSTNAME=0.0.0.0 node --max-old-space-size="${NODE_MAX_OLD_SPACE_MB}" server.js &
node_pid=$!
log info "started backend (pid ${rust_pid}) and frontend (pid ${node_pid})"

# Returns when either child exits, or early when a trapped signal arrives.
status=0
wait -n "${rust_pid}" "${node_pid}" || status=$?

if [[ -n "${signal}" ]]; then
    log info "received SIG${signal}; stopping frontend, then backend"
    stop frontend "${node_pid}" "${NODE_GRACE_SECONDS}"
    stop backend "${rust_pid}" "${RUST_GRACE_SECONDS}"
    log info "stopped"
    exit 0
fi

if kill -0 "${node_pid}" 2>/dev/null; then
    exited=backend
else
    exited=frontend
fi
log error "${exited} exited with status ${status}; stopping the container"
stop frontend "${node_pid}" "${NODE_GRACE_SECONDS}"
stop backend "${rust_pid}" "${RUST_GRACE_SECONDS}"
# A child that exits on its own is a failure even with status 0: nothing restarts it here.
if ((status == 0)); then
    status=1
fi
exit "${status}"
