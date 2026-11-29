# Multi-stage Dockerfile for Quanteon API
# Build stage
FROM rust:1.82-slim-bookworm AS builder

# Install build dependencies
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    libpq-dev \
    && rm -rf /var/lib/apt/lists/*

WORKDIR /app

# Copy workspace files
COPY Cargo.toml cargo-workspace.toml ./
COPY quanteon-core/ ./quanteon-core/
COPY quanteon-data/ ./quanteon-data/
COPY quanteon-portfolio/ ./quanteon-portfolio/
COPY quanteon-model-calibration/ ./quanteon-model-calibration/
COPY quanteon-cli/ ./quanteon-cli/

# Copy API source (root crate)
COPY src/ ./src/

# Build the API binary
RUN cargo build --workspace --release --bin quanteon-api

# Runtime stage
FROM debian:bookworm-slim AS runtime

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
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

# Copy configuration
COPY config/ ./config/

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