FROM python:3.10-slim

WORKDIR /app

# Install system dependencies
RUN apt-get update && apt-get install -y \
    build-essential \
    && rm -rf /var/lib/apt/lists/*

# Install Python dependencies
COPY ./python/event_flow/predictor/requirements.txt .
RUN pip install --no-cache-dir -r requirements.txt

# Easier for sync data
RUN mkdir /data
RUN mkdir /output

# Copy source code
COPY ./python/event_flow/predictor /app
RUN pip install -e .

# Set environment variables
ENV PYTHONUNBUFFERED=1
ENV PYTHONDONTWRITEBYTECODE=1

# Default command
CMD ["trading_signal_predictor"]
