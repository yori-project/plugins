# Yori plugins

Browse Yori panel plugins here. Each plugin name links to its own
repository for source code, documentation and releases.

## Official plugins

| Plugin | What it does | Source for review | Availability |
| --- | --- | --- | --- |
| [Notebook](https://github.com/yori-project/yori-notebook-plugin) | Search notes and organise the same notes as cards on a Kanban board. | [`b1dbc21`](https://github.com/yori-project/yori-notebook-plugin/tree/b1dbc2171b9250a7e20d2eb6d326cf2964d22fef) | Unreleased |

Browse the [source submodules](https://github.com/yori-project/plugins/tree/main/sources)
or [inspect a revision locally](sources/README.md).

## Community plugins

No community plugins are listed yet. [Submit your plugin](CONTRIBUTING.md)
to link your repository here and request a listing in Yori.

## How listings work

To install a listed plugin, open **Extensions → Discover** in Yori and
review its release and permissions. Yori fetches the signed package
identified by the catalogue. It never executes a Git checkout.
Notebook’s [draft](drafts/README.md) stays out of Discover until a release
is reviewed.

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

The [portable catalogue experiment](docs/portable.md) lets maintainers
rehearse listing, approval and blocking against a reviewed Rust source
revision offline. These packages are for the test harness only.
