#!/bin/bash

# Check if model path is provided
if [ $# -ne 1 ]; then
    echo "Usage: $0 <local_model_directory>"
    echo "Example: $0 ~/Downloads/50pct_5m_20250108_152941"
    exit 1
fi

# Define variables
DEPLOYMENT_NAME="predictor-api"
LOCAL_MODEL_PATH="$1"
MODEL_NAME=$(basename "$LOCAL_MODEL_PATH")
REMOTE_MODEL_PATH="/model/$MODEL_NAME"

# Get the pod name from deployment
POD_NAME=$(kubectl get pods -l app="$DEPLOYMENT_NAME" --sort-by=.metadata.creationTimestamp -o jsonpath='{.items[-1].metadata.name}')
if [ -z "$POD_NAME" ]; then
    echo "Error: Could not find pod for deployment $DEPLOYMENT_NAME"
    exit 1
fi
echo "Found pod: $POD_NAME"

# Check if local model directory exists
if [ ! -d "$LOCAL_MODEL_PATH" ]; then
    echo "Error: Local model directory does not exist: $LOCAL_MODEL_PATH"
    exit 1
fi

# Copy the model directory to the pod
echo "Copying model to pod..."
kubectl cp "$LOCAL_MODEL_PATH" "$POD_NAME:$REMOTE_MODEL_PATH"

# Verify the copy was successful
echo "Verifying copy..."
kubectl exec "$POD_NAME" -- ls -l "$REMOTE_MODEL_PATH"

if [ $? -eq 0 ]; then
    echo "Model successfully copied to pod"
else
    echo "Error: Failed to verify model copy"
    exit 1
fi
