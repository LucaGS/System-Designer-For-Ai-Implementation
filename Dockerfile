FROM node:22-slim AS web
WORKDIR /app/web
ENV PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1
COPY web/package.json web/package-lock.json ./
RUN npm ci
COPY docs/beispiel-link-sammlung/design.json ../docs/beispiel-link-sammlung/design.json
COPY web ./
RUN npm run build

FROM rust:1.97-slim-bookworm AS server
WORKDIR /app/server
# Building the dependencies on their own keeps them cached while only our code changes.
COPY server/Cargo.toml server/Cargo.lock ./
COPY importer ../importer
RUN mkdir src && echo 'fn main() {}' > src/main.rs && touch src/lib.rs \
    && cargo build --release --locked && rm -r src
COPY schema ../schema
COPY server/migrations migrations
COPY server/src src
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

FROM debian:bookworm-slim
COPY --from=server /app/server/target/release/server /usr/local/bin/server
# The slim image has none, and calls to Gemini need them.
COPY --from=server /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=web /app/web/dist /srv/web
COPY --from=web /app/web/dist-engine/engine.js /srv/engine.js
ENV WEB_DIR=/srv/web ENGINE_FILE=/srv/engine.js
USER nobody
CMD ["server"]
