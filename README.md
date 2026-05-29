# Event Operations Workspace

Private monorepo for event ingestion, signal evaluation, execution routing, and analytics jobs.

## Components

### stream collector

Subscribes to upstream event data and publishes normalized messages for downstream services.

**Instances:**

*   **staging:** Used for integration checks and dashboard validation.
*   **prod:** Feeds production consumers.

**Deployment Configuration:**

*   Instance defaults live under `ansible/roles/`.
*   Host-specific files should stay private and should be provided outside the repository.

## Release Process

### Releasing a component

Follow these steps to tag and release a component:

1.  **Create Tag:**
    Run the following command to create a new git tag for the release:
    ```bash
    just tag-release <component>
    ```

2.  **Update Version:**
    Update the version variable in the Ansible configuration to match the tag you just created:
    *   File: `ansible/roles/<component>/defaults/main.yml`
    *   Variable: `<component>_version`. Ensure it reflects the new tag.

3.  **Deploy to Staging:**
    Run the command to deploy the new version to the staging environment:
    ```bash
    just <component>-staging
    ```
    Verify functionality in the staging environment.

    **Note:** To test a specific branch or commit *before* tagging and updating the `tx_sub_version` variable, you can override the version using an environment variable:
    ```bash
    export COMPONENT_VERSION="your-branch-or-commit-hash"
    just <component>-staging
    ```

4.  **Deploy to Production:**
    Once staging is verified, run the command to deploy to the production environment:
    ```bash
    just <component>-prod
    ```
    *(The version override environment variable can also be used here if needed, similar to staging.)*
