#!/usr/bin/env bash
# The deploy's first step (ADR 0008): Sevalla pulls the image with no registry credential, so the
# image must be readable anonymously. A private GHCR package, as the first push creates it, would
# otherwise fail the Sevalla deployment seconds in with only "status: failed".
#
# usage: require-public-image.sh <image>@<digest>
#   image   the repository, e.g. ghcr.io/redplanettribe/problem_repo
#   digest  the sha256 digest the deploy ships
#
# Passes when the registry answers for the digest. Fails with a GitHub error annotation, before
# anything is deployed, naming the package settings that make it public.
# Reads the registry with `docker buildx imagetools inspect`, anonymously: the job calling it never
# logs in to a registry, so it reads exactly what Sevalla can.
set -euo pipefail

(($# == 1)) || { echo "usage: require-public-image.sh <image>@<digest>" >&2; exit 2; }
ref="$1"
# Checked before it reaches any command line.
if [[ ! "${ref}" =~ ^([a-z0-9.-]+)/([a-z0-9._/-]+)@sha256:[0-9a-f]{64}$ ]]; then
    echo "require-public-image: '${ref}' is not <registry>/<repository>@sha256:<digest>" >&2
    exit 2
fi
registry="${BASH_REMATCH[1]}"
repository="${BASH_REMATCH[2]}"

errors="$(mktemp)"
trap 'rm -f "${errors}"' EXIT
if ! docker buildx imagetools inspect "${ref}" --format '{{json .Manifest}}' >/dev/null 2>"${errors}"; then
    echo "::error::Sevalla cannot pull ${ref}: an anonymous read of it failed."
    if [[ "${registry}" == ghcr.io && "${repository}" == */* ]]; then
        echo "::error::If the package is private, make it public: github.com/${repository%%/*} > Packages >" \
            "${repository#*/} > Package settings > Change visibility, then re-run the failed jobs. When Public is" \
            "disabled there, an organization owner first ticks Public under the organization's Settings > Packages."
    fi
    echo "require-public-image: the registry said:" >&2
    cat "${errors}" >&2
    exit 1
fi
echo "${ref} is readable anonymously."
