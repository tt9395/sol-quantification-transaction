load('ext://restart_process', 'docker_build_with_restart')
load('./tilt_modules/exec_hub/replay.tilt', 'backtest_ui')
load('./tilt_modules/model_gate/model_gate.tilt', 'config_predicator')
load('./tilt_modules/sample_jobs/sample_jobs.tilt', 'config_data_pipeline')
# Add training pipeline
config_predicator()

# Add backtest UI
backtest_ui()

# Add data pipeline
config_data_pipeline()

k8s_yaml(kustomize('k8s/overlays/dev'))

# Define command line arguments
config.define_string_list("mode", args=True)
cfg = config.parse()

# Helper function to create k8s_resource entries with consistent labels
def group_k8s_resources(resources, label):
    for resource in resources:
        # Check if resource is a dictionary by trying to access 'objects' key
        if type(resource) == "dict":
            k8s_resource(
                objects=resource['objects'],
                new_name=resource['name'],
                labels=label
            )
        else:
            k8s_resource(
                workload=resource,
                labels=label
            )

docker_build_with_restart(
    'event-seed-worker',
    '.',
    dockerfile='./docker/python.dockerfile',
    only=[
        './python/',
    ],
    live_update=[
        sync('./python', '/app/python'),
        run(
            'cd /app/python && pip install -r requirements.txt',
            trigger='./requirements.txt',
        ),
    ],
    entrypoint='python event_flow/event_seed_main.py',
)

docker_build_with_restart(
    'event-stream-worker',
    '.',
    only=[
        './python/',
    ],
    dockerfile='./docker/python.dockerfile',
    live_update=[
        sync('./python', '/app/python'),
        run(
            'cd /app/python && pip install -r requirements.txt',
            trigger='./requirements.txt',
        ),
    ],
    entrypoint='python event_flow/event_stream_main.py',
)

docker_build_with_restart(
    'dataset-exporter',
    '.',
    dockerfile='./python/event_flow/sample_exporter/Dockerfile',
    only=[
        './python/event_flow/sample_exporter',
    ],
    live_update=[
        sync('./python/event_flow/sample_exporter', '/app/python'),
        run(
            'cd /app/python && pip install -r requirements.txt',
            trigger='./python/event_flow/sample_exporter/requirements.txt',
        ),
    ],
    entrypoint='python dataset_exporter.py 2024-12-29',
)

docker_build_with_restart(
    'sample-exporter',
    '.',
    dockerfile='./python/event_flow/sample_exporter/Dockerfile',
    only=[
        './python/event_flow/sample_exporter',
    ],
    live_update=[
        sync('./python/event_flow/sample_exporter', '/app/python'),
        run(
            'cd /app/python && pip install -r requirements.txt',
            trigger='./python/event_flow/sample_exporter/requirements.txt',
        ),
    ],
    entrypoint='python sample_exporter.py 2024-12-29',
)

local_resource(
    'compile-exec-hub',
    'cd crates/exec_core && cargo build',
    deps=['./crates/exec_core'],
    trigger_mode=TRIGGER_MODE_MANUAL,
    labels=['exec-hub'],
)

docker_build(
    'exec-hub',
    '.',
    dockerfile='./crates/exec_core/Dockerfile',
    only=['./crates/exec_core'],
)

cluster_setup_resources = [
    'local-path-provisioner',
    {
        'name': 'local-path-storage',
        'objects': [
            'local-path-storage:namespace',
            'local-path:storageclass',
            'local-path-provisioner-service-account:serviceaccount',
            'local-path-provisioner-role:role',
            'local-path-provisioner-role:clusterrole',
            'local-path-provisioner-bind:rolebinding',
            'local-path-provisioner-bind:clusterrolebinding',
            'local-path-config:configmap',
        ],
    },
]

pg_resources = [
    'postgres',
    {
        'name': 'postgres-secrets',
        'objects': [
            'postgres-secrets:secret',
            'postgres-pvc:persistentvolumeclaim'
        ],
    },
    'flyway-migration',
]

redis_resources = [
    'redis',
]

data_sub_resources = [
    'event-seed-worker',
    'event-stream-worker',
    {
        'name': 'callstatic-secrets',
        'objects': [
            'callstatic-secrets',
        ],
    }
]

exec_hub_resources = [
    'exec-hub',
]

data_pipeline_resources = [
    'nginx-server',
    'sample-exporter',
    'sample-exporter-daily',
    'dataset-exporter',
    'seed-event-exporter-daily',
    'sample-labeler',
    'sample-labeler-daily',
    {
        'name': 'sample-export-pvc',
        'objects': [
            'sample-export-pvc:persistentvolumeclaim',
        ],
    },
    {
        'name': 'nginx-config',
        'objects': [
            'nginx-config:configmap',
        ],
    }
]

train_resources = [
    'train',
    {
        'name': 'train-pvc',
        'objects': [
            'train-data-pvc:persistentvolumeclaim',
        ],
    }
]

predictor_api_resources = [
    'predictor-api',
    {
        'name': 'model-pvc',
        'objects': [
            'model-pvc:persistentvolumeclaim',
        ],
    }
]

group_k8s_resources(cluster_setup_resources, 'cluster-setup')
group_k8s_resources(predictor_api_resources, 'predictor-api')
group_k8s_resources(pg_resources, 'postgres')
group_k8s_resources(redis_resources, 'redis')
group_k8s_resources(data_sub_resources, 'data-subscription')
group_k8s_resources(data_pipeline_resources, 'data-pipeline')
group_k8s_resources(train_resources, 'train')

k8s_resource('exec-hub', labels='exec-hub', trigger_mode=TRIGGER_MODE_MANUAL)
k8s_resource('postgres', port_forwards='5432:5432')
k8s_resource('predictor-api', port_forwards='8000:8000')
k8s_resource('nginx-server', port_forwards='30080:30080')

# Set enabled resources based on mode
mode = cfg.get('mode', [])
enabled_resources = []

if 'train' in mode:
    enabled_resources.extend(['local-path-provisioner', 'local-path-storage', 'train', 'train-pvc'])
elif 'backtest' in mode:
    enabled_resources.extend([
        'local-path-provisioner', 'local-path-storage', 'compile-exec-hub', 'predictor-api', 'model-pvc',
    ])
elif 'exec-hub' in mode:
    enabled_resources.extend([
        'local-path-provisioner', 'local-path-storage', 'predictor-api', 'model-pvc',
        'sample-export-pvc',
        'event-seed-worker',
        'event-stream-worker',
        'callstatic-secrets',
        'postgres',
        'flyway-migration',
        'postgres-secrets',
        'redis',
        'exec-hub',
    ])

config.clear_enabled_resources()
config.set_enabled_resources(enabled_resources)
