# Multi-stage build for Rust API server
FROM rust:1.87-slim AS builder

# Install required system dependencies for building
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    perl \
    perl-modules \
    make \
    gcc \
    g++ \
    && rm -rf /var/lib/apt/lists/*

# Install nightly toolchain
RUN rustup toolchain install nightly && rustup default nightly

# Set working directory
WORKDIR /app

# Copy workspace Cargo.toml and Cargo.lock first for better caching
COPY Cargo.toml Cargo.lock ./

# Create a dummy main.rs to cache dependencies
RUN mkdir -p crates/api-server/src \
    && echo "fn main() {}" > crates/api-server/src/main.rs

# Copy the api-server's Cargo.toml
COPY crates/api-server/Cargo.toml crates/api-server/

# Copy any other crate dependencies that might exist
COPY crates/ crates/

# Build dependencies (this layer will be cached)
RUN cargo build --release -p api-server

# Remove the dummy main.rs and copy the real source code
RUN rm crates/api-server/src/main.rs
COPY crates/api-server/src/ crates/api-server/src/

# Build the actual application
RUN cargo build --release -p api-server

# Runtime stage - use a minimal base image
FROM debian:bookworm-slim

# Install runtime dependencies
RUN apt-get update && apt-get install -y \
    ca-certificates \
    libssl3 \
    && rm -rf /var/lib/apt/lists/*

# Create a non-root user
RUN useradd --create-home --shell /bin/bash app

# Set working directory
WORKDIR /app

# Copy the built binary from builder stage
COPY --from=builder /app/target/release/api-server /usr/local/bin/api-server

# Make sure the binary is executable
RUN chmod +x /usr/local/bin/api-server

# Change ownership of the app directory
RUN chown -R app:app /app

# Switch to non-root user
USER app

# Expose the port (you may need to adjust this based on your config)
EXPOSE 8080

# Health check
HEALTHCHECK --interval=30s --timeout=3s --start-period=5s --retries=3 \
    CMD curl -f http://localhost:8080/healthcheck || exit 1

# Set the entrypoint
ENTRYPOINT ["/usr/local/bin/api-server"]

# Default command (config file path should be provided at runtime)
CMD ["--config", "/app/config.yaml"]
