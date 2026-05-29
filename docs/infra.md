# Infrastructure

## k3s setup

1. install k3s on remote server

2. regenerate the tls certificate to match the hostname

    ```
    # First, stop k3s
    sudo systemctl stop k3s

    # Add your Tailscale hostname to the k3s configuration
    sudo vim /etc/systemd/system/k3s.service
    # Add this to the ExecStart line:
    # --tls-san oracle

    # Remove the old certificates
    sudo rm -rf /var/lib/rancher/k3s/server/tls

    # Restart k3s to regenerate certificates
    sudo systemctl daemon-reload
    sudo systemctl start k3s

    # Get the new kubeconfig
    sudo cat /etc/rancher/k3s/k3s.yaml
    ```

3. copy the k3s.yaml to local and merge it with local ~/.kube/config

4. run `kubectl -f k8s/base/storage/local-path-storage.yaml` to provision the local path storage

5. edit `/etc/rancher/k3s/registries.yaml` so that the k3s cluster can access the private docker registry

## argo workflow

1. run `kubectl apply -f base/argoworkflow/namespace.yaml`
2. run `kubectl apply -f base/argoworkflow/quick-start-minimal.yaml`

## start services

run `kubectl apply -k overlays/prod` and fix things as needed
