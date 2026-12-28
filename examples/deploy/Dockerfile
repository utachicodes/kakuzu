# Example Dockerfile for a Kakuzu app.
# Copy this file to your app root (next to Cargo.toml) as `Dockerfile`.
#
# Build:
#   docker build -t my-kakuzu-app .
# Run:
#   docker run --rm -p 3000:3000 -e PORT=3000 my-kakuzu-app
#
# Notes:
# - The scaffolded app depends on Kakuzu via git (until crates.io publish),
#   so the build stage needs git and network access.
# - If your app serves files from assets/, keep the COPY assets/ line.

FROM rust:1.88-bookworm AS build
WORKDIR /app

# Cache dependencies.
COPY Cargo.toml Cargo.lock* ./
RUN mkdir src && printf 'fn main() {}\n' > src/main.rs
RUN cargo build --release || true
RUN rm -rf src

# Build the app.
COPY . .
RUN cargo build --release

FROM debian:bookworm-slim
WORKDIR /app
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Copy the release binary (replace `my-app` with your package name).
COPY --from=build /app/target/release/my-app /app/my-app
# Uncomment if your app uses an assets/ directory:
# COPY --from=build /app/assets /app/assets

ENV PORT=3000
EXPOSE 3000
CMD ["/app/my-app"]
