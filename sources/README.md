# Plugin sources

Each Git submodule points to the exact source revision selected for
review. Open its folder on GitHub to inspect that commit in the plugin’s
own repository. The plugin name in the [directory](../README.md) links
to its current development branch.

To inspect Notebook locally, run these commands from the registry root.

```sh
git submodule update --init -- sources/notebook
git -C sources/notebook log -1 --oneline
```

## Add a source

Use a public HTTPS GitHub repository and a reviewed commit. Add it at
`sources/<plugin-id>` with `git submodule add`, check out the reviewed
commit in that folder and stage the folder and `.gitmodules`. Link the
repository and pinned source from the directory. When updating, review
the change from the previous pin and check the release build's commit.

The registry validator and signing jobs leave submodules uninitialised.
Source review grants no permissions. Installation requires a separate
[release reference](../CONTRIBUTING.md) and an explicit decision in Yori.
