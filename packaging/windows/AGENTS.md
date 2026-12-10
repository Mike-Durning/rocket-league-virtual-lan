# Windows Installer authoring

Follow the [parent guidance](../AGENTS.md). Companion.wxs owns the stable per-user upgrade family and registration. xtask generates the deterministic file/component list from the signed release bundle or the explicit development inputs. Keep installation passive and preserve data profiles on removal.

`qualification.example.json` and `release-input.example.json` are maintained packaging inputs. The package builder copies them into the output alongside the guides. Use the [per-user MSI procedure](../../docs/BUILDING.md#per-user-msi). The fixture package should report x64 and the current-user install scope.
