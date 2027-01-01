# ==========================================
# STAGE 1: Build & Dependency Caching
# ==========================================
FROM rust:1.101-slim-trixie AS builder

WORKDIR /usr/src/app

# 1. Copy only manifests first to cache crate compilation
COPY Cargo.toml ./

# 2. Create a dummy source file to compile dependencies
RUN mkdir src && echo "fn main() {}" > src/main.rs
RUN cargo build --release

# 3. Remove dummy build artifacts and copy real source code
RUN rm -rf src target/release/deps/delivery_service*
COPY src ./src

# 4. Build the actual production binary
# RUN cargo build --release
RUN touch src/main.rs && cargo build --release --locked

# ==========================================
# STAGE 2: Minimal Hardened Runtime
# ==========================================
FROM debian:trixie-slim AS runtime

# Install CA certificates (for outbound HTTPS webhooks) and curl (for healthchecks)
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create a non-root user and group
RUN groupadd -r appgroup && useradd -r -g appgroup appuser

WORKDIR /app

# Copy ONLY the compiled binary from the builder stage
COPY --from=builder /usr/src/app/target/release/delivery-service /app/delivery-service

# Ensure binary ownership and drop root privileges
RUN chown appuser:appgroup /app/delivery-service
USER appuser

EXPOSE 8082

CMD ["./delivery-service"]
