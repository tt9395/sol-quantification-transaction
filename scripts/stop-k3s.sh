#!/bin/bash

SERVER="oracle"
while true; do
    echo "Attempting to stop k3s..."
    # -o ConnectTimeout=5: SSH will timeout after 5 seconds if it can't connect
    # -o BatchMode=yes: Don't ask for passwords
    # -o StrictHostKeyChecking=no: Don't ask about host key verification
    ssh -o ConnectTimeout=5 -o BatchMode=yes -o StrictHostKeyChecking=no $SERVER "sudo systemctl stop k3s && sudo systemctl disable k3s" && {
        echo "Successfully stopped k3s!"
        break
    }
    echo "Failed to stop k3s, retrying in 1 second..."
    sleep 1
done
