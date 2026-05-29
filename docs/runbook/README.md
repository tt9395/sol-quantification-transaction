# K3s Runbook

## Server Unresponsive Due to Resource Exhaustion

### Symptoms
- Server becomes unresponsive (cannot SSH in)
- Caused by jobs running without proper resource limits
- After server restart, k3s automatically restarts and runs the problematic job again

### Solution

1. Use the stop-k3s.sh script to disable k3s:
   ```bash
   ./scripts/stop-k3s.sh
   ```
   This script will:
   - Continuously attempt to SSH into the server
   - Stop and disable the k3s service when successful
   - Keep retrying until it succeeds

2. Once you regain SSH access:
   - Investigate and fix the problematic job's resource limits
   - Consider adding resource requests/limits to all jobs
   - Review cluster resource usage and capacity

3. Re-enable k3s after fixing the issue:
   ```bash
   ssh oracle "sudo systemctl enable k3s && sudo systemctl start k3s"
   ```

### Prevention
- Always set resource requests and limits for all jobs
- Monitor cluster resource usage
