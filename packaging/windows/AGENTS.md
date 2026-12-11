# Windows Installer authoring

Follow the [parent guidance](../AGENTS.md). Companion.wxs owns the stable per-user upgrade family and registration. xtask generates the deterministic file/component list from the signed release bundle or the explicit development inputs. Keep installation passive and preserve data profiles on removal.

`package.ps1` owns the committed source snapshot, staged signing and verified output. `verify-package.ps1` checks the Windows Installer tables, Authenticode, extracted cabinet bytes and TAP catalog membership. Signed qualification builds use the production upgrade family and dedicated test trust material. The isolated unsigned fixture has its own family for current-user installation checks.

`qualification.example.json` and `release-input.example.json` are maintained packaging inputs. The package builder copies them into the output alongside the guides. Use the [per-user MSI procedure](../../docs/BUILDING.md#per-user-msi). The fixture package should report x64 and the current-user install scope.

The private test worktree uses PrivateTest with the authorized Launcher certificate and the Companion publisher key. It uses a version below 0.1.0, separate output, manual delivery, and the same installer identity as stable. Publication keeps the test tag and assets marked as a prerelease. The subsequent production manifest must use a higher sequence.
