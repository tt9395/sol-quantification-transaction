# Multi-stage build for Rust ingester service
FROM rust:1.87-slim AS builder

# Install required system dependencies for building
RUN apt-get update && apt-get install -y \
    pkg-config \
    libssl-dev \
    ca-certificates \
    build-essential \
    g++ \
    make \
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
RUN mkdir -p crates/ingester/src \
    && echo "fn main() {}" > crates/ingester/src/to-ch.rs

# Copy the ingester's Cargo.toml
COPY crates/ingester/Cargo.toml crates/ingester/

# Copy any other crate dependencies that might exist
COPY crates/ crates/

# Build dependencies (this layer will be cached)
RUN cargo build --release -p ingester

# Remove the dummy main.rs and copy the real source code
RUN rm crates/ingester/src/to-ch.rs
COPY crates/ingester/src/ crates/ingester/src/

# Build the actual application
RUN cargo build --release -p ingester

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
COPY --from=builder /app/target/release/ingester /usr/local/bin/ingester

# Make sure the binary is executable
RUN chmod +x /usr/local/bin/ingester

# Change ownership of the app directory
RUN chown -R app:app /app

# Switch to non-root user
USER app

# Set the entrypoint
ENTRYPOINT ["/usr/local/bin/ingester"]

# Default command (config file path should be provided at runtime)
CMD ["--config", "/app/config.yaml"]