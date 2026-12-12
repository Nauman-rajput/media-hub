FROM node:22-bookworm-slim

RUN apt-get update && apt-get install -y --no-install-recommends ffmpeg curl ca-certificates python3 && rm -rf /var/lib/apt/lists/*

# Pinned yt-dlp release (update version + checksum together when upgrading)
ARG YTDLP_VERSION=2025.03.31
RUN curl -fsSL "https://github.com/yt-dlp/yt-dlp/releases/download/${YTDLP_VERSION}/yt-dlp_linux" -o /usr/local/bin/yt-dlp \
  && chmod +x /usr/local/bin/yt-dlp

WORKDIR /app
COPY --chown=node:node package.json server.js config.example.json ./
COPY --chown=node:node core ./core
COPY --chown=node:node modules ./modules
COPY --chown=node:node public ./public

USER node
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s CMD node -e "fetch('http://127.0.0.1:8080/api/status').then(r=>process.exit(r.ok?0:1)).catch(()=>process.exit(1))"
CMD ["node", "server.js"]
