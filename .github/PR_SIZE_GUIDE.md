# PR Size Guide

This document explains the PR size categories used by the automated size labeling system.

## Size Categories

| Label | Changes | Files | Reviewers | Merge Policy |
|-------|---------|-------|-----------|--------------|
| `size/XS` | ≤ 10 | 1-2 | 1 (can be author) | Fast-track, auto-merge eligible |
| `size/S` | 11-50 | 1-5 | 1 | Standard review, auto-merge eligible |
| `size/M` | 51-200 | 3-15 | 1-2 | Standard review |
| `size/L` | 201-500 | 10-30 | 2+ required | Thorough review, no auto-merge |
| `size/XL` | > 500 | 20+ | 2+ required, consider splitting | Blocking review, must split if possible |

## How Size is Calculated

The size label is automatically determined by:
- **Total changes** = Additions + Deletions (from `git diff --numstat`)
- **File count** = Number of files modified
- **Binary files** = Large binary assets (counted separately)
- **Renamed files** = Files with rename detection

## Review Requirements by Size

### XS (Extra Small) - ≤ 10 changes
- Typo fixes, single-line changes, config tweaks
- Can be self-reviewed and merged by author
- Eligible for auto-merge if CI passes

### S (Small) - 11-50 changes
- Bug fixes, small features, documentation updates
- 1 reviewer required
- Eligible for auto-merge if CI passes and no breaking changes

### M (Medium) - 51-200 changes
- New features, refactoring, multiple file changes
- 1-2 reviewers recommended
- Standard review process

### L (Large) - 201-500 changes
- Significant features, architectural changes
- **2+ reviewers required**
- No auto-merge
- Consider breaking into smaller PRs

### XL (Extra Large) - > 500 changes
- Major rewrites, new modules, cross-cutting changes
- **2+ reviewers required**
- **Strongly consider splitting into multiple PRs**
- No auto-merge
- Requires explicit approval from maintainer

## Best Practices

### Keep PRs Small
- Aim for **S or M** size for faster reviews
- Break large features into incremental PRs
- Use feature flags for incomplete functionality

### When You Have a Large PR
1. **Split logically** - Separate refactoring from new features
2. **Use stacked PRs** - Depend on each other but review independently
3. **Document the scope** - Clear description of what's included/excluded
4. **Add extra context** - More comments, design docs, test plans

### Reviewer Guidelines
- **XS/S**: Quick review (5-15 min), focus on correctness
- **M**: Standard review (15-30 min), check tests and design
- **L/XL**: Deep review (30+ min), may need multiple sessions

## Auto-Merge Eligibility

| Size | Auto-Merge | Conditions |
|------|------------|------------|
| XS | ✅ Yes | CI passes, no breaking changes |
| S | ✅ Yes | CI passes, no breaking changes, 1 approval |
| M | ⚠️ Conditional | CI passes, no breaking changes, 1 approval, no security labels |
| L | ❌ No | Manual merge required |
| XL | ❌ No | Manual merge required, maintainer approval |

## Label Management

Labels are automatically managed by the `size.yml` workflow:
- Updated on every push/synchronize
- Removed when PR is closed/merged
- Draft PRs are not labeled until marked ready for review

## Manual Override

If the automatic size is incorrect:
1. Add a comment: `/size override:S` (requires maintainer permissions)
2. Or manually add/remove size labels
3. The workflow will respect manual labels on next run

## Related Workflows

- [Size Labeler](workflows/size.yml) - Automatic labeling
- [Auto Merge](workflows/auto-merge.yml) - Merge automation
- [Required Checks](workflows/checklist.yml) - Review requirements
- [Labeler](workflows/labeler.yml) - Path-based labels