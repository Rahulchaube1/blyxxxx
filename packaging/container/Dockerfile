# Ubuntu 24.04 provides the glibc 2.39 used by the published hosted Linux compiler.
FROM ubuntu:24.04@sha256:168a88cc61bdd95c8f871e3903d4e0a525e340c2b28a70dadd6d1503ecc7c391 AS system
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates curl python3 \
    && rm -rf /var/lib/apt/lists/*

FROM system AS download
ARG TARGETARCH
ARG BLYX_TAG
ARG NEST_VERSION=0.2.0
WORKDIR /tmp/assets
COPY smoke.blyx .
RUN set -eu; \
    case "$TARGETARCH" in amd64) triple=x86_64-unknown-linux-gnu;; arm64) triple=aarch64-unknown-linux-gnu;; *) exit 1;; esac; \
    compiler="blyx-$BLYX_TAG-$triple.tar.gz"; nest="nest-$NEST_VERSION-linux-$TARGETARCH.tar.gz"; \
    fetch() { \
        base="$1"; file="$2"; dest="$3"; \
        curl -qfsSL --proto '=https' --proto-redir '=https' --retry 2 "$base/$file" -o "$file"; \
        curl -qfsSL --proto '=https' --proto-redir '=https' --retry 2 "$base/SHA256SUMS" -o SHA256SUMS; \
        awk -v file="$file" '$2 == file {print; count++} END {if (count != 1) exit 1}' SHA256SUMS > selected; \
        sha256sum --check selected; mkdir -p "$dest"; tar -xzf "$file" -C "$dest"; \
    }; \
    fetch "https://github.com/Rahulchaube1/blyxxxx/releases/download/$BLYX_TAG" "$compiler" /opt/blyx; \
    fetch "https://github.com/Rahulchaube1/blyx-nest/releases/download/v$NEST_VERSION" "$nest" /opt/nest; \
    test "$(/opt/blyx/blyxc --version)" = "blyxc ${BLYX_TAG#v}"; \
    test "$(/opt/blyx/blyxc run smoke.blyx)" = "5"; \
    /opt/nest/nest --help >/dev/null; test -f /opt/nest/libexec/nest/publish.py

FROM system
LABEL org.opencontainers.image.source="https://github.com/Rahulchaube1/blyxxxx"
COPY --from=download /opt/blyx /opt/blyx
COPY --from=download /opt/nest /opt/nest
ENV PATH="/opt/blyx:/opt/nest:${PATH}"
RUN install -d -m 1777 /workspace
WORKDIR /workspace
USER 65532:65532
ENTRYPOINT ["blyxc"]
CMD ["--version"]
