# Windows Installer payload

Follow the [parent guidance](../AGENTS.md). Generate stable per-user component identities from the upgrade family and relative payload path. Escape text for WiX source. No installer action invokes the driver, service, network or game.

Use the [per-user MSI procedure](../../../docs/BUILDING.md#per-user-msi). The fixture package should report x64 and the current-user install scope.
