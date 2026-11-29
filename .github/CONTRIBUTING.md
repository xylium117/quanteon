# Contributing to Quanteon

Thank you for your interest in contributing to Quanteon! This guide will help you get started.

## Table of Contents

- [Code of Conduct](#code-of-conduct)
- [Getting Started](#getting-started)
- [Development Workflow](#development-workflow)
- [Coding Standards](#coding-standards)
- [Testing](#testing)
- [Documentation](#documentation)
- [Pull Request Process](#pull-request-process)
- [Release Process](#release-process)
- [Community](#community)

---

## Code of Conduct

This project follows the [Contributor Covenant Code of Conduct](CODE_OF_CONDUCT.md). By participating, you agree to uphold this code.

---

## Getting Started

### Prerequisites

- **Rust**: 1.75+ (install via [rustup](https://rustup.rs/))
- **Git**: 2.40+
- **Cargo**: Included with Rust
- **Optional**: `cargo-nextest` for faster tests, `cargo-llvm-cov` for coverage

### Clone and Build

```bash
# Clone the repository
git clone https://github.com/quanteon/quanteon.git
cd quanteon

# Build all crates
cargo build --workspace

# Run tests
cargo test --workspace

# Run clippy (linting)
cargo clippy --workspace -- -D warnings

# Check formatting
cargo fmt --check --workspace
```

### IDE Setup

We recommend **VS Code** with the **rust-analyzer** extension.

Recommended extensions:
- `rust-lang.rust-analyzer`
- `tamasfe.even-better-toml`
- `vadimcn.vscode-lldb` (debugging)

---

## Development Workflow

### 1. Create an Issue First

Before starting work, please:
- Check [existing issues](https://github.com/quanteon/quanteon/issues)
- Create a new issue if none exists
- Discuss the approach with maintainers

### 2. Branch Naming

```bash
# Feature branches
git checkout -b feat/short-description

# Bug fixes
git checkout -b fix/short-description

# Documentation
git checkout -b docs/short-description

# Refactoring
git checkout -b refactor/short-description
```

### 3. Commit Messages

We follow [Conventional Commits](https://www.conventionalcommits.org/):

```
<type>(<scope>): <subject>

<body>

<footer>
```

**Types**: `feat`, `fix`, `docs`, `refactor`, `perf`, `test`, `chore`, `build`, `ci`

**Examples**:
```
feat(core): add exponential distribution support

Adds Exp distribution with PDF, CDF, and sampling methods.

Closes #123
```

```
fix(portfolio): handle edge case in HRP clustering

Fixes panic when covariance matrix is singular.

Fixes #456
```

### 4. Keep Commits Atomic

- One logical change per commit
- Each commit should build and pass tests
- Squash fixup commits before merging

---

## Coding Standards

### Rust Style

- Follow [Rust API Guidelines](https://rust-lang.github.io/api-guidelines/)
- Use `cargo fmt` for formatting
- Use `cargo clippy` with `-D warnings`

```bash
# Format code
cargo fmt --workspace

# Lint code
cargo clippy --workspace -- -D warnings
```

### Key Guidelines

1. **No `unsafe` in public APIs** - Core crates forbid unsafe code
2. **Document public APIs** - All public items need `///` docs
3. **Use `#[must_use]`** - For functions with important return values
4. **Prefer `Result` over `panic`** - Handle errors gracefully
5. **Avoid `unwrap()`/`expect()`** - Use proper error handling in production code

### Architecture Principles

- **Modularity**: Each crate has a single responsibility
- **Zero-cost abstractions**: Performance-critical paths optimized
- **Type safety**: Use newtypes, enums, and traits for domain modeling
- **Composability**: Build complex functionality from simple primitives

### Naming Conventions

| Item | Convention |
| ---- | ---------- |
| Crates | `kebab-case` (e.g., `quanteon-core`) |
| Modules | `snake_case` |
| Types/Traits | `PascalCase` |
| Functions/Variables | `snake_case` |
| Constants | `SCREAMING_SNAKE_CASE` |
| Features | `kebab-case` |

---

## Testing

### Test Organization

```
├── tests/              # Integration tests
│   ├── common/         # Shared test utilities
│   └── *.rs            # Test files
├── benches/            # Benchmarks
└── examples/           # Example applications
```

### Running Tests

```bash
# All tests
cargo test --workspace

# Specific crate
cargo test -p quanteon-core

# With nextest (faster)
cargo nextest run --workspace

# With coverage
cargo llvm-cov --workspace --html
```

### Test Requirements

- **Unit tests**: In `#[cfg(test)]` modules alongside code
- **Integration tests**: In `tests/` directory
- **Property tests**: Use `proptest` for mathematical properties
- **Benchmarks**: In `benches/` using `criterion`

### Test Coverage

- Target: **≥80%** line coverage for core crates
- All new code must include tests
- Run `cargo llvm-cov` before submitting PR

---

## Documentation

### Types of Documentation

1. **API Docs**: `///` comments on public items
2. **Module Docs**: `//!` comments at module root
3. **Guides**: Markdown in `docs/guides/`
4. **Examples**: Runnable code in `examples/`
5. **README**: Project overview and quickstart

### Writing Docs

```rust
/// Computes the Black-Litterman expected returns.
///
/// # Arguments
///
/// * `prior` - The equilibrium returns (market-implied)
/// * `views` - Investor views on assets
/// * `omega` - Uncertainty in views
/// * `tau` - Scaling factor for prior uncertainty
///
/// # Returns
///
/// Posterior expected returns incorporating views.
///
/// # Example
///
/// ```rust
/// use quanteon_portfolio::optimization::black_litterman;
///
/// let posterior = black_litterman(prior, views, omega, tau)?;
/// ```
///
/// # Errors
///
/// Returns `Error::DimensionMismatch` if inputs have incompatible shapes.
pub fn black_litterman(...) -> Result<Vector, Error> { ... }
```

### Building Docs

```bash
# Build and open locally
cargo doc --workspace --open

# Check for broken links
cargo doc --workspace --document-private-items 2>&1 | grep -i "warning"
```

---

## Pull Request Process

### Before Submitting

- [ ] All tests pass: `cargo test --workspace`
- [ ] No clippy warnings: `cargo clippy --workspace -- -D warnings`
- [ ] Code formatted: `cargo fmt --check --workspace`
- [ ] Docs build: `cargo doc --workspace`
- [ ] CHANGELOG.md updated (for user-facing changes)

### PR Template

Fill out the [PR template](.github/pull_request_template.md):
- Clear description of changes
- Related issue number
- Testing performed
- Breaking changes (if any)
- Checklist completed

### Review Process

1. **Automated checks** must pass (CI)
2. **Code review** by at least one maintainer
3. **Domain expert review** for specialized areas
4. **Address feedback** - resolve all conversations
5. **Squash and merge** - maintainers will merge

### Review Criteria

- ✅ Correctness: Does it solve the problem?
- ✅ Performance: No regressions without justification
- ✅ Style: Follows project conventions
- ✅ Tests: Adequate coverage for new code
- ✅ Docs: Public APIs documented
- ✅ Changelog: User-facing changes noted

---

## Release Process

### Versioning

We follow [Semantic Versioning](https://semver.org/):

- **Major**: Breaking API changes
- **Minor**: New features (backward compatible)
- **Patch**: Bug fixes (backward compatible)

Pre-1.0: Minor versions may have breaking changes.

### Release Workflow

1. Maintainers create a release PR with version bump
2. CI runs full test suite + publishes to crates.io
3. GitHub Release created with changelog
4. Docker images published
5. Documentation deployed to docs.rs

### Changelog

We maintain `CHANGELOG.md` following [Keep a Changelog](https://keepachangelog.com/):

```markdown
## [0.2.0] - 2024-01-15

### Added
- feat(core): Add exponential distribution (#123)

### Fixed
- fix(portfolio): Handle singular covariance matrix (#456)

### Changed
- refactor(api): Simplify optimization API (#789)
```

---

## Community

### Communication Channels

- **GitHub Discussions**: Questions, ideas, showcases
- **GitHub Issues**: Bugs, feature requests
- **Discord**: [quanteon](https://discord.gg/quanteon) (real-time chat)
- **Mailing List**: announce@quanteon.org (releases only)

### Getting Help

- Check [FAQ](https://github.com/quanteon/quanteon/wiki/FAQ)
- Search [existing issues](https://github.com/quanteon/quanteon/issues)
- Ask in [Discussions](https://github.com/quanteon/quanteon/discussions)

### Recognition

Contributors are recognized in:
- `AUTHORS.md` (all contributors)
- Release notes (significant contributions)
- GitHub Contributors graph

---

## License

By contributing, you agree that your contributions will be licensed under the project's dual license: **MIT OR Apache-2.0**.

See [LICENSE](LICENSE) for details.

---

*Thank you for contributing to Quanteon! 🚀*