# Yori plugins

Browse Yori panel plugins here. Each plugin name links to its own
repository for source code, documentation and releases.

## Official plugins

| Plugin | What it does | Source for review | Availability |
| --- | --- | --- | --- |
| [Notebook](https://github.com/yori-project/yori-notebook-plugin) | Search notes and organise the same notes as cards on a Kanban board. | [`3c5d0f0`](https://github.com/yori-project/yori-notebook-plugin/tree/3c5d0f0ca44106949950744096bf618cb74d9e13) | [v0.4.0](https://github.com/yori-project/yori-notebook-plugin/releases/tag/v0.4.0) · Requires a build with portable panels enabled |

Browse the [source submodules](https://github.com/yori-project/plugins/tree/main/sources)
or [inspect a revision locally](sources/README.md).

## Community plugins

No community plugins are listed yet. [Submit your plugin](CONTRIBUTING.md)
to link your repository here and request a listing in Yori.

## How listings work

To install a listed plugin, open **Extensions → Discover** in Yori and
review its release and permissions. Yori fetches the signed package
identified by the catalogue. It never executes a Git checkout.
Discover uses the published signed catalogue. A merged reference appears
there only after a maintainer publishes the next catalogue generation.
Publish when listings or decisions change. There is no weekly renewal.
Offline clients may miss new blocks until the next successful refresh.

- **Official** means maintained by Yori. It does not imply release approval.
- **Community** identifies a contributed listing. **Approved** applies to a
  specific publisher-signed release after separate review.
- **Blocked** denies that signed release and executable digest, including
  cached installations and direct GitHub URLs. Withdrawal removes approval
  without blocking.

The app fetches public artifacts without disclosing which extensions a
person uses. It verifies the signed list and catalog digest independently
of GitHub. Installation still requires a verified publisher, enforced
isolation and explicit consent, and Developer ID and notarisation for a
native plugin. Permissions start off.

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

Start with [writing a panel](docs/write-a-panel.md) in Rust.
[Portable panels](docs/portable.md) covers publishing and reviewing a Rust
plugin that needs no Apple signing.
