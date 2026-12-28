FROM rust:1-bookworm AS builder

RUN apt-get update \
  && apt-get install -y --no-install-recommends pkg-config libssl-dev \
  && rm -rf /var/lib/apt/lists/*

WORKDIR /src
COPY Cargo.toml Cargo.lock* ./
COPY src ./src
RUN cargo build --release

FROM debian:bookworm-slim

RUN apt-get update \
  && apt-get install -y --no-install-recommends ffmpeg curl ca-certificates python3 libssl3 \
  && rm -rf /var/lib/apt/lists/*

# Pinned yt-dlp release (update version together when upgrading)
ARG YTDLP_VERSION=2025.03.31
RUN curl -fsSL "https://github.com/yt-dlp/yt-dlp/releases/download/${YTDLP_VERSION}/yt-dlp_linux" -o /usr/local/bin/yt-dlp \
  && chmod +x /usr/local/bin/yt-dlp

RUN useradd -m -u 1000 mediahub
WORKDIR /app
COPY --from=builder --chown=mediahub:mediahub /src/target/release/media-hub /app/media-hub
COPY --chown=mediahub:mediahub config.example.json ./
COPY --chown=mediahub:mediahub public ./public

USER mediahub
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
  CMD curl -fsS http://127.0.0.1:8080/healthz || exit 1
CMD ["/app/media-hub"]
