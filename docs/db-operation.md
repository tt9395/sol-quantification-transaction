# DB Operation Guide

## Schema migration

1. add migration file to `k8s/base/migrations/`

2. update `k8s/base/kustomization.yaml` to include this file

3. delete the existing migration job if it exists

4. run `kubectl diff -k overlays/dev -l "app=postgres,component=migration"` to confirm the scope of the change

5. run `kubectl apply -k overlays/dev -l "app=postgres,component=migration"`
