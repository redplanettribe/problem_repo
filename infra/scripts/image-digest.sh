#!/usr/bin/env bash
# The rollback's first step (spec #32, ADR 0008): the digest of the image deploy.yml's build-push
# pushed for a commit, tagged `sha-<full sha>`, so the rollback deploys by digest, never a tag.
#
# usage: image-digest.sh <image> <sha>
#   image  the repository, e.g. ghcr.io/redplanettribe/problem_repo
#   sha    the full 40-character commit SHA, any case; surrounding whitespace is ignored
#
# Prints `sha=<sha>` (lower case, the version /api/health/live reports) and `digest=<sha256:...>`
# on stdout, ready to append to $GITHUB_OUTPUT. Fails with a message on stderr, before anything
# is deployed, when the SHA is not a full commit SHA or the registry has no image for it.
# Reads the registry with `docker buildx imagetools inspect`, anonymously: the package is public.
set -euo pipefail

(($# == 2)) || { echo "usage: image-digest.sh <image> <sha>" >&2; exit 2; }
image="$1"
# The SHA is checked before it reaches any command line, so only hex ever does.
sha="$(tr -d '[:space:]' <<<"$2" | tr A-F a-f)"
if [[ ! "${sha}" =~ ^[0-9a-f]{40}$ ]]; then
    echo "image-digest: '$2' is not a full 40-character commit SHA" >&2
    exit 2
fi

ref="${image}:sha-${sha}"
# stderr apart from stdout, so a warning never lands in front of the JSON.
errors="$(mktemp)"
trap 'rm -f "${errors}"' EXIT
if ! manifest="$(docker buildx imagetools inspect "${ref}" --format '{{json .Manifest}}' 2>"${errors}")"; then
    echo "image-digest: no image ${ref}; only commits deploy.yml built on main have one." >&2
    echo "image-digest: the registry said: $(cat "${errors}")" >&2
    exit 1
fi

# The top-level digest is the index's (or the manifest's, for a single-platform image): the same
# digest build-push deploys and attests.
digest="$(tr -d '\n' <<<"${manifest}" | sed -nE 's/^[[:space:]]*\{[^{]*"digest":[[:space:]]*"(sha256:[0-9a-f]{64})".*/\1/p')"
if [[ -z "${digest}" ]]; then
    echo "image-digest: the registry's answer for ${ref} has no digest:" >&2
    echo "${manifest}" >&2
    exit 1
fi
echo "sha=${sha}"
echo "digest=${digest}"
