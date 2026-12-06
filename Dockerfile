# Stage 1: Build React/Vite frontend bundle
FROM node:24-bookworm-slim AS frontend-build
WORKDIR /app
COPY package.json package-lock.json ./
RUN npm ci --registry=https://registry.npmjs.org
COPY index.html tsconfig.json vite.config.ts ./
COPY src ./src
COPY shared ./shared
RUN npm run build:server

# Stage 2: Build optimized Rust backend binary
FROM rust:1.88-bookworm AS backend-build
WORKDIR /app/backend
COPY backend/Cargo.toml backend/Cargo.lock ./
# Pre-build dependencies for better Docker layer caching
RUN mkdir -p src && echo "fn main() {}" > src/main.rs && cargo build --release --locked && rm -rf src
COPY backend/src ./src
RUN touch src/main.rs src/lib.rs && cargo build --release --locked

# Stage 3: Minimal production runtime (no Node.js, no Rust toolchain)
FROM debian:bookworm-slim AS runtime
ARG APP_REVISION=unknown
LABEL org.opencontainers.image.revision=$APP_REVISION
RUN apt-get update && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --home-dir /nonexistent --shell /usr/sbin/nologin appuser
ENV NODE_ENV=production \
    HOST=0.0.0.0 \
    PORT=3000 \
    STATIC_ROOT=/app/dist \
    LOG_FORMAT=json \
    RUST_LOG=info
WORKDIR /app
COPY --from=frontend-build /app/dist ./dist
COPY --from=backend-build /app/backend/target/release/game-eval-studio-server /app/game-eval-studio-server
USER appuser
EXPOSE 3000
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s CMD ["/app/game-eval-studio-server", "healthcheck"]
ENTRYPOINT ["/app/game-eval-studio-server"]
CMD ["serve"]
