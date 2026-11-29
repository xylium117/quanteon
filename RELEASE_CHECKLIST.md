# Quanteon Release Checklist

This document outlines the complete release process for Quanteon.

## Release Flow Overview

```
1. Create Release PR          →  release-pr.yml workflow
2. Merge to Main              →  Auto-triggers version bump
3. Tag Created Automatically  →  version.yml workflow
4. Release Workflow Runs      →  release.yml (orchestrates all)
   ├── Validate & Test
   ├── Publish Crates (crates.io)
   ├── Publish Docker (GHCR + Docker Hub)
   ├── Publish Python (PyPI)
   ├── Publish npm (TypeScript SDK)
   ├── Create GitHub Release
   ├── Deploy Documentation
   ├── Deploy to Staging
   └── (Manual) Promote to Production
```

## Pre-Release Checklist

### Code Quality
- [ ] All CI checks passing on `main` branch
- [ ] No critical security vulnerabilities (run `cargo audit`)
- [ ] All tests passing: `cargo test --workspace --all-features`
- [ ] Clippy clean: `cargo clippy --workspace --all-targets --all-features -- -D warnings`
- [ ] Formatting correct: `cargo fmt --all -- --check`

### Documentation
- [ ] CHANGELOG.md updated with release notes
- [ ] API documentation builds without errors
- [ ] README.md reflects current state
- [ ] Migration guide updated (if breaking changes)

### Versioning
- [ ] Version follows SemVer (MAJOR.MINOR.PATCH)
- [ ] Pre-release suffixes correct (alpha, beta, rc)
- [ ] All Cargo.toml versions synchronized

## Release Process

### 1. Create Release PR (Manual)
```bash
# Option A: Using GitHub Actions UI
# Go to Actions → Create Release PR → Run workflow
# Input: version (e.g., v0.2.0), target_branch (main)

# Option B: Using GitHub CLI
gh workflow run release-pr.yml -f version=v0.2.0 -f target_branch=main
```

The release PR will:
- Update all Cargo.toml versions
- Update CHANGELOG.md
- Create a PR titled `chore(release): v0.2.0`

### 2. Review and Merge
- [ ] Review release PR
- [ ] Ensure all checks pass
- [ ] Merge to `main` branch

### 3. Automatic Tag & Release
Upon merge to `main`:
- `version.yml` detects merged PR with `version:release` label
- Bumps version in cargo-workspace.toml
- Creates annotated tag `v0.2.0`
- Pushes tag to origin

### 4. Release Workflow Execution
Tag push triggers `release.yml` which runs:

| Job | Description | Condition |
|-----|-------------|-----------|
| `validate` | Extract version, validate format | Always |
| `test` | Full test suite | Always |
| `publish-crates` | cargo publish to crates.io | Not dry-run, not pre-release |
| `publish-docker` | Build/push multi-arch images | Not dry-run |
| `publish-pypi` | maturin publish wheels | Not dry-run, not pre-release |
| `publish-npm` | npm publish SDK | Not dry-run, not pre-release |
| `generate-changelog` | Generate release notes | Always |
| `github-release` | Create GitHub Release | After publish jobs |
| `deploy-docs` | Deploy to GitHub Pages | Not dry-run |
| `deploy-staging` | Deploy API to staging | Not dry-run (auto on push) |
| `deploy-production` | Deploy API to production | Manual trigger only |

### 5. Post-Release Verification
- [ ] GitHub Release created with correct artifacts
- [ ] Crates available on crates.io
- [ ] Docker images on GHCR (and Docker Hub if configured)
- [ ] Python wheels on PyPI
- [ ] npm package published
- [ ] Documentation deployed
- [ ] Staging deployment healthy
- [ ] Smoke tests passing

### 6. Production Deployment (Manual)
```bash
# Trigger production deployment
gh workflow run release.yml -f version=v0.2.0 -f deploy_production=true
```
Or use the "Promote to Production" button in the release workflow run.

## Rollback Procedure

If a release has critical issues:

### 1. Delete GitHub Release
```bash
gh release delete v0.2.0 --yes
```

### 2. Yank Crates
```bash
# For each crate
cargo yank -p quanteon-core --version 0.2.0
cargo yank -p quanteon-data --version 0.2.0
# ... etc
```

### 3. Retract Docker Tags
```bash
# GHCR - via UI or API
# Docker Hub - via UI or docker manifest rm
```

### 4. Remove PyPI Release
```bash
# Via PyPI UI or twine
# Note: PyPI doesn't support yanking, only removal (irreversible)
```

### 5. Remove npm Package
```bash
npm unpublish @quanteon/sdk@0.2.0
# Note: Only allowed within 72 hours
```

### 6. Rollback Kubernetes
```bash
kubectl rollout undo deployment/quanteon-api -n quanteon-production
```

## Required Secrets

Configure these in GitHub repository settings → Secrets and variables → Actions:

| Secret | Description | Required For |
|--------|-------------|--------------|
| `CARGO_REGISTRY_TOKEN` | crates.io publish token | publish-crates |
| `DOCKERHUB_USERNAME` | Docker Hub username | publish-docker |
| `DOCKERHUB_TOKEN` | Docker Hub access token | publish-docker |
| `GHCR_TOKEN` | GHCR token (or use GITHUB_TOKEN) | publish-docker |
| `PYPI_API_TOKEN` | PyPI API token | publish-pypi |
| `NPM_TOKEN` | npm publish token | publish-npm |
| `KUBECONFIG_STAGING` | Kubeconfig for staging cluster | deploy-staging |
| `KUBECONFIG_PRODUCTION` | Kubeconfig for production cluster | deploy-production |
| `RAILWAY_TOKEN` | Railway API token | deploy-railway |
| `RAILWAY_PROJECT_ID` | Railway project ID | deploy-railway |
| `RAILWAY_SERVICE_ID` | Railway service ID | deploy-railway |
| `FLY_API_TOKEN` | Fly.io API token | deploy-flyio |
| `FLY_APP_NAME` | Fly.io app name | deploy-flyio |
| `COSIGN_PRIVATE_KEY` | Cosign signing key | publish-docker (optional) |
| `COSIGN_PASSWORD` | Cosign key password | publish-docker (optional) |
| `NETLIFY_AUTH_TOKEN` | Netlify auth token | deploy-docs (optional) |
| `NETLIFY_SITE_ID` | Netlify site ID | deploy-docs (optional) |

## Release Types

| Type | Version Format | crates.io | Docker | PyPI | npm | GitHub Release |
|------|----------------|-----------|--------|------|-----|----------------|
| Alpha | v0.2.0-alpha.1 | ❌ | ✅ | ❌ | ❌ | ✅ (pre-release) |
| Beta | v0.2.0-beta.1 | ❌ | ✅ | ❌ | ❌ | ✅ (pre-release) |
| RC | v0.2.0-rc.1 | ❌ | ✅ | ❌ | ❌ | ✅ (pre-release) |
| Release | v0.2.0 | ✅ | ✅ | ✅ | ✅ | ✅ |
| Patch | v0.2.1 | ✅ | ✅ | ✅ | ✅ | ✅ |

## Monitoring

- GitHub Actions: Check workflow runs for failures
- Crates.io: Verify packages published
- Docker Hub/GHCR: Verify images pushed and scanned
- PyPI: Verify wheels uploaded
- npm: Verify package published
- Kubernetes: Check deployment status and health endpoints
- Documentation: Verify deployed correctly

## Communication

Post-release announcement template:
```
🚀 Quanteon v0.2.0 Released!

## Highlights
- Feature X: Description
- Improvement Y: Description
- Bug fix Z: Description

## Installation
### Rust
cargo add quanteon-core@0.2.0

### Docker
docker pull ghcr.io/quanteon/quanteon-api:v0.2.0

### Python
pip install quanteon-viz==0.2.0

### TypeScript
npm install @quanteon/sdk@0.2.0

## Full Changelog
https://github.com/quanteon/quanteon/releases/tag/v0.2.0
```

## Troubleshooting

### Release workflow fails
1. Check workflow logs for specific error
2. Fix issue in codebase
3. Re-run failed jobs from GitHub Actions UI
4. Or create new patch release

### Crate publish fails
- Wait 15-30 minutes for crates.io indexing
- Check crate name/version conflicts
- Verify CARGO_REGISTRY_TOKEN is valid

### Docker push fails
- Verify registry credentials
- Check image name conflicts
- Ensure Buildx is configured for multi-arch

### Kubernetes deploy fails
- Check kubeconfig validity
- Verify image pull secrets
- Check resource quotas
- Review pod logs for startup issues

## Version Bump Labels

Add these labels to PRs to control version bump on merge:

| Label | Effect |
|-------|--------|
| `version:major` | Major version bump (1.0.0 → 2.0.0) |
| `version:minor` | Minor version bump (1.0.0 → 1.1.0) |
| `version:patch` | Patch version bump (1.0.0 → 1.0.1) |
| `version:pre-alpha` | Alpha pre-release (1.0.0 → 1.1.0-alpha.1) |
| `version:pre-beta` | Beta pre-release (1.0.0 → 1.1.0-beta.1) |
| `version:pre-rc` | Release candidate (1.0.0 → 1.1.0-rc.1) |
| `version:release` | Strip pre-release suffix (1.1.0-rc.1 → 1.1.0) |

Default: `version:patch` for merged PRs without version labels.