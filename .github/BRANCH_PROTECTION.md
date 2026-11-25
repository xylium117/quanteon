# Branch Protection Rules for Quanteon

This document defines the branch protection rules that should be configured in GitHub repository settings.

## Protected Branches

### `main` (Primary)
- **Required**: Yes
- **Enforcement**: Everyone including administrators

#### Required Status Checks (must pass before merge)
- `CI / fmt` (Format Check)
- `CI / clippy` (Clippy Lint)
- `CI / test` (Test Suite)
- `CI / test-no-default-features` (Test Suite - no default features)
- `CI / security-audit` (Security Audit)
- `CI / docs` (Documentation)

#### Pull Request Requirements
- ✅ **Require a pull request before merging**
- ✅ **Require approvals**: 2 approvals from maintainers
- ✅ **Dismiss stale PR approvals when new commits are pushed**
- ✅ **Require review from CODEOWNERS**
- ✅ **Require linear history** (squash merge only)
- ✅ **Require status checks to pass before merging**
- ✅ **Require branches to be up to date before merging**
- ✅ **Do not allow bypassing the above settings**
- ✅ **Restrict who can push to matching branches**: Only maintainers
- ✅ **Allow force pushes**: No
- ✅ **Allow deletions**: No

### `develop` (Integration - Optional)
- **Required**: Yes (if branch exists)
- **Enforcement**: Everyone including administrators

#### Required Status Checks
- `CI / fmt` (Format Check)
- `CI / clippy` (Clippy Lint)
- `CI / test` (Test Suite)

#### Pull Request Requirements
- ✅ **Require a pull request before merging**
- ✅ **Require approvals**: 1 approval
- ✅ **Dismiss stale PR approvals when new commits are pushed**
- ✅ **Require linear history** (squash merge only)
- ✅ **Require status checks to pass before merging**

### `release/v*` (Release Branches)
- **Required**: Yes (when created)
- **Enforcement**: Everyone including administrators

#### Pull Request Requirements
- ✅ **Require a pull request before merging**
- ✅ **Require approvals**: 2 approvals
- ✅ **Require linear history** (squash merge only)
- ✅ **Require status checks to pass before merging**
- ✅ **Restrict who can push**: Release managers only

## Branch Naming Conventions

| Type | Pattern | Source | Target | Description |
|------|---------|--------|--------|-------------|
| Feature | `feature/<scope>-<description>` | `main` | `main` | Short-lived feature branches |
| Bug Fix | `fix/<scope>-<description>` | `main` | `main` | Bug fixes |
| Release | `release/v<major>.<minor>` | `main` | `main` | Release preparation |
| Hotfix | `hotfix/<scope>-<description>` | `main` | `main` | Urgent production fixes |
| Docs | `docs/<description>` | `main` | `main` | Documentation only |
| Refactor | `refactor/<scope>-<description>` | `main` | `main` | Code refactoring |
| Chore | `chore/<description>` | `main` | `main` | Maintenance tasks |

### Scope Names (matching conventional commits)
- `distributions`, `rng`, `statistics`, `kernel`
- `backtesting`, `portfolio`, `calibration`, `data`
- `api`, `cli`, `ui`, `viz`
- `risk`, `sensitivity`, `experiment`, `export`
- `deps`, `ci`, `build`, `docs`

## GitHub Settings Configuration

### Via GitHub UI
1. Go to Settings → Branches → Branch protection rules
2. Click "Add rule" for each pattern above
3. Configure as specified

### Via GitHub CLI (gh)
```bash
# Protect main branch
gh api repos/:owner/:repo/branches/main/protection \
  --method PUT \
  --field required_status_checks='{"strict":true,"contexts":["CI / fmt","CI / clippy","CI / test","CI / test-no-default-features","CI / security-audit","CI / docs"]}' \
  --field enforce_admins=true \
  --field required_pull_request_reviews='{"required_approving_review_count":2,"dismiss_stale_reviews":true,"require_code_owner_reviews":true}' \
  --field restrictions='{"users":[],"teams":["maintainers"]}' \
  --field required_linear_history=true \
  --field allow_force_pushes=false \
  --field allow_deletions=false

# Protect develop branch
gh api repos/:owner/:repo/branches/develop/protection \
  --method PUT \
  --field required_status_checks='{"strict":true,"contexts":["CI / fmt","CI / clippy","CI / test"]}' \
  --field enforce_admins=true \
  --field required_pull_request_reviews='{"required_approving_review_count":1,"dismiss_stale_reviews":true}' \
  --field required_linear_history=true
```

## Merge Strategy

All merges to protected branches **must use squash merge**:
- Single commit on target branch
- Clean history
- Easier reverts
- Commit message becomes the PR title + body

### PR Title Format (used as squash commit message)
```
<type>(<scope>): <subject>

<body>

<footer>
```

Example:
```
feat(distributions): add Beta distribution with MLE fitting

Adds Beta distribution support with maximum likelihood estimation
for parameter fitting. Includes PDF, CDF, quantile, and random
sampling methods.

Closes #42
```

## Bypass Process (Emergency Only)

For critical hotfixes requiring immediate deployment:
1. Create `hotfix/*` branch from `main`
2. Get 1 maintainer approval (reduced from 2)
3. Merge with squash
4. Tag release immediately
5. Document bypass in release notes
6. Post-incident review within 48 hours

## Automation

Branch protection is enforced by:
- GitHub branch protection rules (primary)
- CI workflows (status checks)
- Lefthook pre-push hooks (local enforcement)
- Renovate/Dependabot (automated dependency PRs with automerge)