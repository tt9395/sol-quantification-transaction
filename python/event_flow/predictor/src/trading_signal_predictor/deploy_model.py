import argparse
import json
import os
import shutil
import subprocess
import re
import time

from datetime import datetime
from pathlib import Path
from typing import Dict, List

from kubernetes import client, config
from kubernetes.client.rest import ApiException

from github import Github
import base64

# Auto-detect environment
try:
    # Load kubeconfig (assumes running in cluster or has valid config)
    config.load_incluster_config()  # In-cluster config
except config.ConfigException:
    config.load_kube_config()  # Local development config

DEPLOY_THRESHOLDS = {
    'min_precision': 0.5,
    'min_recall': 0.05,
    'min_f1': 0.1
}

SERVICES = {
    'predictor-api': {
        'model_path': '/model/prod/current',
        'model_files': ['model.joblib', 'feature_metadata.json']
    },
    'trader-server': {
        'required_files': ['model.joblib', 'metrics.json']
    }
}

def load_metrics(model_dir: Path) -> Dict:
    metrics_file = model_dir / 'metrics.json'
    if not metrics_file.exists():
        raise ValueError(f"No metrics found in {model_dir}")
    
    with open(metrics_file) as f:
        metrics = json.load(f)
    
    if 'recommended_threshold' not in metrics:
        raise ValueError("Metrics missing recommended threshold")
    
    return metrics

def meets_deployment_criteria(metrics: Dict, thresholds: Dict) -> bool:
    t = metrics['recommended_threshold']
    return (
        t['target_precision'] >= thresholds['min_precision'] and
        t['recall'] >= thresholds['min_recall'] and
        t['f1'] >= thresholds['min_f1']
    )

def deploy_model(model_dir: Path, service_config: Dict):
    """Deploy model to Kubernetes cluster following GitOps practices"""
    model_dir = model_dir.resolve()  # Get absolute path

    symlink_path = Path(service_config['model_path'])
    symlink_path.parent.mkdir(parents=True, exist_ok=True)
    
    # 1. Create temporary symlink
    temp_symlink = symlink_path.parent / f".{symlink_path.name}.tmp"
    if temp_symlink.exists():
        temp_symlink.unlink()  # Cleanup any existing temp
    temp_symlink.symlink_to(model_dir)
    
    # 2. Atomic replacement using rename()
    temp_symlink.rename(symlink_path)
    
    print(f"Updated predictor-api symlink: {symlink_path} → {model_dir}")

    _restart_deployment('predictor-api', 'default')
    # for service, config in SERVICES.items():
    #     # Patch deployment with new checksum annotation
    #     body = {
    #         "spec": {
    #             "template": {
    #                 "metadata": {
    #                     "annotations": {
    #                         "model-checksum": checksum,
    #                         "deployment-timestamp": datetime.utcnow().isoformat()
    #                     }
    #                 }
    #             }
    #         }
    #     }
        
    #     apps_v1.patch_namespaced_deployment(
    #         name=config['deployment'],
    #         namespace=config['namespace'],
    #         body=body
    #     )
        
    #     # Verify rollout status
    #     self._wait_for_rollout(config['deployment'], config['namespace'])

def _restart_deployment(deployment_name: str, namespace: str, timeout: int = 300, interval: int = 5):
    """Trigger and monitor rolling restart with progress tracking"""
    try:
        apps_v1 = client.AppsV1Api()
        core_v1 = client.CoreV1Api()
        
        # Get initial state
        original_deployment = apps_v1.read_namespaced_deployment(
            name=deployment_name,
            namespace=namespace
        )
        original_generation = original_deployment.metadata.generation
        
        # Trigger restart
        body = {
            "spec": {
                "template": {
                    "metadata": {
                        "annotations": {
                            "kubectl.kubernetes.io/restartedAt": datetime.utcnow().isoformat()
                        }
                    }
                }
            }
        }
        apps_v1.patch_namespaced_deployment(
            name=deployment_name,
            namespace=namespace,
            body=body
        )
        print(f"Triggered restart for {deployment_name} in {namespace}")
        
        # Monitor rollout status
        start_time = time.time()
        while time.time() - start_time < timeout:
            deployment = apps_v1.read_namespaced_deployment(
                name=deployment_name,
                namespace=namespace
            )
            
            # Check rollout completion
            if (deployment.status.observed_generation >= original_generation + 1 and
                deployment.status.updated_replicas == deployment.spec.replicas and
                deployment.status.available_replicas == deployment.spec.replicas):
                print(f"Rollout complete for {deployment_name}")
                return
                
            # Check for failed pods
            pods = core_v1.list_namespaced_pod(
                namespace=namespace,
                label_selector=f"app={deployment_name}"
            )
            for pod in pods.items:
                if pod.status.phase == "Failed":
                    raise RuntimeError(f"Pod {pod.metadata.name} failed to start")
            
            print(f"Waiting for rollout... ({deployment.status.available_replicas}/{deployment.spec.replicas} ready)")
            time.sleep(interval)
            
        raise TimeoutError(f"Rollout timed out after {timeout} seconds")
        
    except ApiException as e:
        print(f"Deployment error: {e.reason}")
        raise

def _wait_for_rollout(deployment_name: str, namespace: str, timeout=300):
    """Wait for deployment to complete rollout"""
    core_v1 = client.CoreV1Api()
    start = time.time()
    
    while time.time() - start < timeout:
        time.sleep(5)
        
        # Get deployment status
        dep = apps_v1.read_namespaced_deployment_status(
            name=deployment_name,
            namespace=namespace
        )
        
        # Check rollout conditions
        if (dep.status.updated_replicas == dep.status.replicas and
            dep.status.available_replicas == dep.status.replicas):
            print(f"{deployment_name} rollout successful")
            return
    
    raise TimeoutError(f"Rollout for {deployment_name} timed out")

def verify_deployment():
    """Verify model version in running pods"""
    core_v1 = client.CoreV1Api()
    
    for service, config in SERVICES.items():
        pods = core_v1.list_namespaced_pod(
            namespace=config['namespace'],
            label_selector=f"app={config['deployment']}"
        )
        
        for pod in pods.items:
            # Exec into pod to verify model version
            resp = core_v1.connect_get_namespaced_pod_exec(
                name=pod.metadata.name,
                namespace=config['namespace'],
                command=['cat', f"{config['model_volume']}/metrics.json"],
                stderr=True, stdin=False, stdout=True, tty=False
            )
            
            print(f"Pod {pod.metadata.name} model version:")
            print(json.loads(resp)['model_version'])

def deploy_model1(model_dir: Path, service_config: Dict):
    # Validate model files
    for f in service_config['required_files']:
        if not (model_dir / f).exists():
            raise FileNotFoundError(f"Required file {f} missing in {model_dir}")
    
    # Deploy to each service
    for service, config in service_config.items():
        dest = Path(config['model_path'])
        dest.mkdir(parents=True, exist_ok=True)
        
        # Copy files with atomic replacement
        temp_dir = dest.parent / 'temp_deploy'
        temp_dir.mkdir(exist_ok=True)
        
        for f in config['required_files']:
            shutil.copy2(model_dir / f, temp_dir / f)
        
        # Atomic rename
        temp_dir.rename(dest)
        print(f"Deployed to {service} at {dest}")

def generate_release_notes(model_dir: Path, metrics: Dict) -> str:
    config_name = model_dir.parent.name
    train_date = model_dir.name.split('_')[0]
    
    notes = f"""## Model Deployment - {config_name}
    
**Trained**: {train_date}
**Model Version**: {model_dir.name}
    
### Performance Metrics
- Precision: {metrics['recommended_threshold']['target_precision']:.3f}
- Recall: {metrics['recommended_threshold']['recall']:.3f}
- F1 Score: {metrics['recommended_threshold']['f1']:.3f}
    
### Threshold Configuration
- Minimum Precision: {DEPLOY_THRESHOLDS['min_precision']}
- Minimum Recall: {DEPLOY_THRESHOLDS['min_recall']}
- Minimum F1: {DEPLOY_THRESHOLDS['min_f1']}
"""
    return notes

def upload_release_notes(repo_name, file_path, content, commit_message, branch="main", github_token=None):
    """
    Upload release notes to GitHub repository
    
    Args:
        repo_name (str): Format should be 'username/repository'
        file_path (str): Path to the file in the repository
        content (str): Content of the release notes in markdown
        commit_message (str): Commit message
        branch (str): Branch to commit to (default: main)
        github_token (str): GitHub personal access token
    """
    # Initialize GitHub instance
    g = Github(github_token)
    
    # Get the repository
    repo = g.get_repo(repo_name)
    
    try:
        # Try to get the file first to update it
        file = repo.get_contents(file_path, ref=branch)
        repo.update_file(
            path=file_path,
            message=commit_message,
            content=content,
            sha=file.sha,
            branch=branch
        )
        print(f"Successfully updated {file_path}")
    except:
        # If the file doesn't exist, create it
        repo.create_file(
            path=file_path,
            message=commit_message,
            content=content,
            branch=branch
        )
        print(f"Successfully created {file_path}")

def notify_deployment(notes: str):
    # Implementation depends on your notification system
    # Example: Send email or Slack message
    print("\n=== Deployment Notification ===")
    print(notes)
    print("===============================")

def find_models_by_date(parent_dir: Path, date_str: str) -> List[Path]:
    """Find model directories in training configs with strict directory checks"""
    if not re.match(r'^\d{8}$', date_str):
        raise ValueError(f"Invalid date format: {date_str}, expected YYYYMMDD")

    model_dirs = []
    
    # Search through training output structure:
    # parent_dir/
    # └── YYYYMMDD_train{period}d_test{period}d/  # Training config dir
    #     └── YYYYMMDD_HHMMSS/                   # Training run timestamp
    #         └── prefix_YYYYMMDD_HHMMSS/        # Actual model dir

    # Match training config directories starting with date_str
    # Format: YYYYMMDD_train{X}d_test{Y}d
    train_config_pattern = re.compile(rf"^{date_str}_train\d+d_test\d+d$")
    
    for train_config_dir in parent_dir.iterdir():
        if not train_config_dir.is_dir():
            continue
            
        # Check if directory name starts with date_str + training config
        if train_config_pattern.match(train_config_dir.name):
            # Find all training run directories
            for training_run in train_config_dir.iterdir():
                if training_run.is_dir():
                    # Collect model directories from training run
                    for model_candidate in training_run.iterdir():
                        if model_candidate.is_dir():
                            model_dirs.append(model_candidate)

    # Fallback for old directory structures
    if not model_dirs:
        model_dirs = list(parent_dir.glob(f"*{date_str}*"))
    
    return sorted(model_dirs, key=lambda x: x.name, reverse=True)

def main():
    parser = argparse.ArgumentParser(description='Model deployment script')
    group = parser.add_mutually_exclusive_group(required=True)
    
    # Option 1: Auto-discover by date
    group.add_argument('--parent-date', nargs=2,
                      metavar=('PARENT_DIR', 'DATE'),
                      help='Parent directory and date (YYYYMMDD) to search')
    
    # Option 2: Explicit model directories
    group.add_argument('--model-dirs', nargs='+', type=Path,
                      help='List of explicit model directories to evaluate')
    
    # Existing arguments
    parser.add_argument('--output-dir', type=Path, default='deployments',
                      help='Output directory for deployment artifacts')
    parser.add_argument('--min-precision', type=float, 
                      default=DEPLOY_THRESHOLDS['min_precision'],
                      help='Minimum precision for deployment')
    parser.add_argument('--min-recall', type=float,
                      default=DEPLOY_THRESHOLDS['min_recall'],
                      help='Minimum recall for deployment')
    parser.add_argument('--min-f1', type=float,
                      default=DEPLOY_THRESHOLDS['min_f1'],
                      help='Minimum F1 score for deployment')

    args = parser.parse_args()

    # Handle input options
    if args.parent_date:
        parent_dir = Path(args.parent_date[0])
        date_str = args.parent_date[1]
        model_dirs = find_models_by_date(parent_dir, date_str)
    else:
        model_dirs = args.model_dirs

    # Validate at least one model directory exists
    if not model_dirs:
        raise FileNotFoundError("No valid model directories found in input")

    # Check environment variables
    github_access_token = os.getenv("GITHUB_ACCESS_TOKEN")
    if not github_access_token:
        raise RuntimeError("GITHUB_ACCESS_TOKEN environment variable must be set")

    # Existing candidate selection logic
    candidates = []
    for model_dir in model_dirs:
        print(f"model_dir: {model_dir}")
        try:
            metrics = load_metrics(model_dir)
            if meets_deployment_criteria(metrics, vars(args)):
                candidates.append((model_dir, metrics))
        except Exception as e:
            print(f"Skipping {model_dir.name}: {str(e)}")
    
    if not candidates:
        print("No models meeting deployment criteria found. Skip deployment!")
        return
    
    # Select best model (prioritize precision, then recall)
    best_model = max(candidates, key=lambda x: (
        x[1]['recommended_threshold']['target_precision'],
        x[1]['recommended_threshold']['recall'],
        x[1]['recommended_threshold']['f1']
    ))
    
    # Deploy the selected model
    deploy_model(best_model[0], SERVICES['predictor-api'])
    
    # Generate and save release notes
    args.output_dir.mkdir(exist_ok=True)
    notes = generate_release_notes(best_model[0], best_model[1])
    version = f"{best_model[0].name}"

    release_repo = os.getenv("MODEL_RELEASE_REPO", "example/private-ops")

    # Upload release notes to github
    upload_release_notes(
        repo_name=release_repo,
        file_path=f"docs/releases/release_notes_{version}.md",
        content=notes,
        commit_message=f"Add release notes for {version}",
        github_token=github_access_token
    )
    
    # Send notification
    notify_deployment(notes)
    
    print(f"\nSuccessfully deployed model: {best_model[0].name}")

if __name__ == '__main__':
    main() 
