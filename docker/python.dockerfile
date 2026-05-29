# Use Python 3.11 slim image as base
FROM python:3.11-slim

# Set working directory
WORKDIR /app/python

# Install system dependencies required for psycopg2
RUN apt-get update \
    && apt-get install -y \
        libpq-dev \
        gcc \
    && rm -rf /var/lib/apt/lists/*

# Copy only requirements.txt first to leverage Docker layer caching
COPY python/requirements.txt ./requirements.txt

# Install dependencies
# Using --no-cache-dir to keep the image size smaller
RUN pip install --no-cache-dir -r requirements.txt

# Copy only the Python directory content
# This layer will only be rebuilt when code changes
COPY python/ .

# Set PYTHONPATH to ensure modules can find each other
ENV PYTHONPATH=/app/python

# Default command (can be overridden)
CMD ["--help"]