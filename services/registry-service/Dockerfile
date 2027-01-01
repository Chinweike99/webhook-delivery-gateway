# ==========================================
# STAGE 1: Build & Dependency Caching
# ==========================================
FROM rust:1.101-slim-trixie AS builder

WORKDIR /usr/src/app

COPY Cargo.toml ./
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release

#3. Remove dummy build artifacts and copy real source code
RUN rm -rf src
COPY src ./src

# 4. Build the actual production binary
# RUN cargo build --release
RUN touch src/main.rs && cargo build --release --locked

# ==========================================
# STAGE 2: Minimal Hardened Runtime
# ==========================================
FROM debian:trixie-slim  AS runtime

# Install CA certificates (for TLS) and curl (for DOcker healthchecks)
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create a non-root user and group
RUN groupadd -r appgroup && useradd -r -g appgroup appuser

WORKDIR /app

# Copy ONLY the compiled binary from the builder stage
COPY --from=builder /usr/src/app/target/release/registry-service /app/registry-service

# Ensure binary ownership and drop root privileges
RUN chown appuser:appgroup /app/registry-service
USER appuser

EXPOSE 8081

CMD ["./registry-service"]
