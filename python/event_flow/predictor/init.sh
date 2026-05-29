#!/bin/bash
touch /tmp/ready
# Wait indefinitely but handle signals properly
exec tail -f /dev/null
