# Static musl `silcrow` on alpine; ca-certificates is required for TLS to GitHub.

FROM alpine:3 AS fetch
ARG VERSION
ARG TARGETARCH
RUN apk add --no-cache curl tar coreutils
# Right after upload a release asset can answer the workflow's HEAD probe yet 404 on GET for a
# few seconds (v0.2.3), so the downloads retry every error, the 404 included.
RUN set -eu; \
  case "$TARGETARCH" in \
  amd64) TARGET=x86_64-unknown-linux-musl ;; \
  arm64) TARGET=aarch64-unknown-linux-musl ;; \
  *) echo "unsupported architecture: $TARGETARCH" >&2; exit 1 ;; \
  esac; \
  base="https://github.com/zifeo/silcrow/releases/download/v${VERSION}"; \
  asset="silcrow-v${VERSION}-${TARGET}.tar.gz"; \
  curl -fsSL --retry 5 --retry-all-errors "${base}/${asset}" -o /tmp/silcrow.tar.gz; \
  curl -fsSL --retry 5 --retry-all-errors "${base}/${asset}.sha256" -o /tmp/silcrow.sha256; \
  echo "$(cut -d' ' -f1 /tmp/silcrow.sha256)  /tmp/silcrow.tar.gz" | sha256sum -c -; \
  tar -xzf /tmp/silcrow.tar.gz -C /usr/local/bin silcrow; \
  chmod +x /usr/local/bin/silcrow

FROM alpine:3
RUN apk add --no-cache ca-certificates
COPY --from=fetch /usr/local/bin/silcrow /usr/local/bin/silcrow
ENTRYPOINT ["/usr/local/bin/silcrow"]
