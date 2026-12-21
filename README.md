# Yori Extensions registry

Submit reviewed references to public native Rust extensions here. Each
extension lives in its own repository. This registry has no published
Notebook release. The [draft](drafts/README.md) is excluded from discovery.

- **Official** means maintained by Yori. It does not imply release approval.
- **Community** identifies a contributed listing. **Approved** applies to a
  specific publisher-signed release after separate review.
- **Blocked** denies that signed release and executable digest, including
  cached installations and direct GitHub URLs. Withdrawal removes approval
  without blocking.

The app fetches public artifacts without disclosing which extensions a
person uses. It verifies the signed list and catalog digest independently
of GitHub. Installation still requires a verified publisher, Developer ID,
notarisation, enforced isolation and explicit consent. Permissions start off.

## Get involved

[Submit an extension](CONTRIBUTING.md), [open a public issue](https://github.com/yori-project/plugins/issues/new)
or [report a vulnerability privately](https://github.com/yori-project/plugins/security/advisories/new).
Do not include personal data, logs, terminal contents or credentials.

## Development

Use the pinned Rust toolchain. Run `just check` to format-check, lint, test,
build and validate all production references. Validation uses the network
only when references exist. The [operator guide](docs/operator.md)
explains staging, protected publication setup and emergency response.
The [roadmap](docs/roadmap.md) and [verification notes](docs/verification.md)
describe scope and evidence. No signing material belongs in this repository.
