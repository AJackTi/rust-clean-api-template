# Security Policy

## Supported Versions

| Version | Supported |
|---------|-----------|
| 0.1.x   | ✅        |

## Reporting a Vulnerability

Please **do not** open a public issue for security problems.

Report vulnerabilities privately through GitHub's
[Security Advisories](https://docs.github.com/en/code-security/security-advisories/guidance-on-reporting-and-writing-information-about-vulnerabilities/privately-reporting-a-security-vulnerability)
("Report a vulnerability" on the Security tab of the repository).

Please include:

- a description of the issue and its impact,
- steps to reproduce or a proof of concept,
- the affected version/commit and the Rust toolchain used.

You can expect an initial acknowledgement within a few days. Once the report is confirmed,
a fix and advisory will be prepared and you will be credited unless you prefer otherwise.

Supply-chain checks (`cargo deny check`) and dependency updates (Dependabot) run regularly
in CI; see `deny.toml` for the advisory policy.
