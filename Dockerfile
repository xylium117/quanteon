# Multi-stage Dockerfile for Quanteon API
# Build stage
FROM rust:1.89-slim-bookworm AS builder

# Install build dependencies (including LAPACK/BLAS for nalgebra/lax used by qvizz)
# hadolint ignore=DL3008
RUN apt-get update && apt-get install -y --no-install-recommends \
    pkg-config \
    libssl-dev \
    libpq-dev \
    libopenblas-dev \
    liblapack-dev \
    g++ \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy workspace files
COPY Cargo.toml ./
COPY quantcore/ ./quantcore/
COPY qdata/ ./qdata/
COPY qallocation/ ./qallocation/
COPY qexec/ ./qexec/
COPY qalibrate/ ./qalibrate/
COPY qvizz/ ./qvizz/
COPY quanteon-wasm/ ./quanteon-wasm/

# Copy API source (root crate)
COPY src/ ./src/

# Build the API binary (exclude qvizz-cli which needs WASM target)
RUN cargo build --workspace --release --bin quanteon-api --exclude qvizz-cli

# Runtime stage
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies
# hadolint ignore=DL3008
RUN apt-get update && apt-get install -y --no-install-recommends \
    ca-certificates \
    libssl3 \
    libpq5 \
    curl \
    && rm -rf /var/lib/apt/lists/*

# Create non-root user
RUN useradd -r -s /bin/false -u 1001 quanteon

WORKDIR /app

# Copy binary from builder
COPY --from=builder /app/target/release/quanteon-api /app/quanteon-api

# Set ownership
RUN chown -R quanteon:quanteon /app

# Switch to non-root user
USER quanteon

# Expose port
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/health || exit 1

# Run the API
ENTRYPOINT ["/app/quanteon-api"]