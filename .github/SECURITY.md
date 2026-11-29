# Security Policy

## Supported Versions

We take security seriously. The following versions of Quanteon are currently supported with security updates:

| Version | Supported          | End of Life |
| ------- | ------------------ | ----------- |
| 0.1.x   | ✅ Yes             | TBD         |
| < 0.1   | ❌ No              | N/A         |

> **Note**: As a pre-1.0 project, our API is not yet stable. We recommend always using the latest version.

## Reporting a Vulnerability

We appreciate responsible disclosure of security vulnerabilities. Please follow these steps:

### 1. Private Disclosure (Preferred)

**Do not create a public issue** for security vulnerabilities.

- **GitHub Security Advisories**: [Create a private advisory](https://github.com/quanteon/quanteon/security/advisories/new)
- **Email**: security@quanteon.org
- **PGP Key**: Available at [keys.quanteon.org](https://keys.quanteon.org) (Fingerprint: `XXXX XXXX XXXX XXXX XXXX  XXXX XXXX XXXX XXXX XXXX`)

### 2. What to Include

Please provide as much detail as possible:

- **Description**: Clear description of the vulnerability
- **Impact**: What an attacker could achieve
- **Reproduction**: Steps to reproduce (proof-of-concept code if safe)
- **Affected Components**: Specific crates, modules, or functions
- **Versions**: Which versions are affected
- **Mitigation**: Any known workarounds or mitigations

### 3. Our Response Timeline

| Phase | Timeline |
| ----- | -------- |
| Acknowledgment | Within 48 hours |
| Initial Assessment | Within 5 business days |
| Fix Development | Within 30 days (varies by severity) |
| Public Disclosure | Coordinated with reporter |

### 4. Disclosure Policy

- We follow **coordinated vulnerability disclosure**
- We will work with you to understand and validate the issue
- We aim to release a fix before public disclosure
- We will credit you in the advisory (unless you prefer anonymity)
- We request a 90-day grace period before public disclosure

## Security Best Practices for Users

### Dependency Management

```bash
# Audit dependencies regularly
cargo audit

# Check for outdated dependencies
cargo outdated

# Enable GitHub Dependabot alerts for this repository
```

### Supply Chain Security

- We publish provenance attestations for all releases
- Verify checksums when downloading pre-built binaries
- Use `cargo verify-project` to verify project integrity

### Runtime Security

- Run with minimal privileges
- Use sandboxing/containers in production
- Keep Rust toolchain updated (`rustup update`)

## Security Features

### Memory Safety

- Written in Rust with `#![forbid(unsafe_code)]` in core crates
- No `unsafe` blocks in public APIs
- Dependencies audited for soundness

### Cryptography

- Uses well-audited crates: `ring`, `rustls`, `p256`, `ed25519-dalek`
- No custom cryptographic implementations
- TLS 1.3 only for network communications

### Input Validation

- Strict deserialization with `serde` deny_unknown_fields
- Bounds checking on all array/slice operations
- Rate limiting on API endpoints

## Security Contacts

| Role | Contact |
| ---- | ------- |
| Security Team | security@quanteon.org |
| Maintainers | maintainers@quanteon.org |
| PGP Key | [keys.quanteon.org](https://keys.quanteon.org) |

## Acknowledgments

We thank all security researchers who responsibly disclose vulnerabilities. Contributors will be acknowledged in our [Security Hall of Fame](https://github.com/quanteon/quanteon/security/advisories?state=published) (with permission).

---

*This policy is adapted from the [GitHub Security Policy template](https://docs.github.com/en/code-security/getting-started/adding-a-security-policy-to-your-repository) and follows [Coordinated Vulnerability Disclosure](https://en.wikipedia.org/wiki/Coordinated_vulnerability_disclosure) best practices.*