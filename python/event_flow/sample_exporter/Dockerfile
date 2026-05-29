# Use official Python 3.11 image
FROM python:3.11-slim

# Set environment variables
ENV PYTHONUNBUFFERED=1 \
    PYTHONDONTWRITEBYTECODE=1

# Install system dependencies
RUN apt-get update && apt-get install -y --no-install-recommends \
    build-essential \
    libpq-dev \
    && rm -rf /var/lib/apt/lists/*

# Install Python dependencies
WORKDIR /app
COPY python/event_flow/sample_exporter/requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

# Copy the application code
COPY python/event_flow/sample_exporter /app/

# Set the entrypoint
ENTRYPOINT ["python", "sample_exporter.py"]
