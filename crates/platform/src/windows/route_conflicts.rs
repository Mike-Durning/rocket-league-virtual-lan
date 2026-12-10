use anyhow::{Result, ensure};
use windows::Win32::{
    NetworkManagement::{IpHelper::*, Ndis::NET_LUID_LH},
    Networking::WinSock::AF_INET,
};
pub(super) fn check(interface: NET_LUID_LH, octet: u8) -> Result<()> {
    // SAFETY: IP Helper allocates the complete table; we bound access by NumEntries and free it once.
    unsafe {
        let mut table = std::ptr::null_mut();
        GetIpForwardTable2(AF_INET, &mut table).ok()?;
        struct Table(*mut MIB_IPFORWARD_TABLE2);
        impl Drop for Table {
            fn drop(&mut self) {
                // SAFETY: This guard uniquely owns the IP Helper allocation.
                unsafe {
                    FreeMibTable(self.0.cast());
                }
            }
        }
        let guard = Table(table);
        let routes =
            std::slice::from_raw_parts((*guard.0).Table.as_ptr(), (*guard.0).NumEntries as usize);
        let address = u32::from_be_bytes([10, 203, octet, 0]);
        for row in routes {
            let prefix = row.DestinationPrefix.PrefixLength;
            if prefix == 0 || row.InterfaceLuid.Value == interface.Value {
                continue;
            }
            if prefix > 32 {
                continue;
            }
            let route = u32::from_be_bytes(
                row.DestinationPrefix
                    .Prefix
                    .Ipv4
                    .sin_addr
                    .S_un
                    .S_addr
                    .to_ne_bytes(),
            );
            let mask = u32::MAX << (32 - prefix.min(24));
            ensure!(
                address & mask != route & mask,
                "The virtual LAN overlaps an existing route (prefix /{prefix}, interface {}). Disconnect the conflicting VPN/network before preparing this room.",
                row.InterfaceIndex
            );
        }
    }
    Ok(())
}
