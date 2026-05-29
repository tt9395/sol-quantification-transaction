# Signal generation

## feature calculation

copycat features are calculated by a argo cron job

to create the job: `kubectl diff -k k8s/overlays/prod/ -l "app=token-copycat-features"`

note you only need to create the job once
