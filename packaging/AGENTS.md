# Windows client packaging

Follow the [parent guidance](../AGENTS.md). Build the current-user x64 MSI through xtask. The MSI supplies the client executables, Start menu shortcut, invitation URI and Windows Installer registration. Driver, service and firewall operations belong exclusively to explicit game integration setup.

Use the [per-user MSI procedure](../docs/BUILDING.md#per-user-msi). The fixture package should report x64 and the current-user install scope.
