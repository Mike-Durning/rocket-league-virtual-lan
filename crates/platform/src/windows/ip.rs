use anyhow::{Result, ensure};
use windows::{
    Win32::{
        NetworkManagement::{IpHelper::*, Ndis::NET_LUID_LH},
        Networking::WinSock::*,
    },
    core::GUID,
};
pub fn configure(guid: &str, octet: u8, slot: u8) -> Result<()> {
    ensure!(slot < 8, "Invalid room slot");
    let guid = GUID::from_u128(uuid::Uuid::parse_str(guid.trim_matches(['{', '}']))?.as_u128());
    // SAFETY: Rows are initialized by Windows before setting their address/interface fields.
    unsafe {
        let mut luid = NET_LUID_LH::default();
        ConvertInterfaceGuidToLuid(&guid, &mut luid).ok()?;
        super::route_conflicts::check(luid, octet)?;
        let mut row = MIB_UNICASTIPADDRESS_ROW::default();
        InitializeUnicastIpAddressEntry(&mut row);
        row.InterfaceLuid = luid;
        row.OnLinkPrefixLength = 24;
        row.ValidLifetime = u32::MAX;
        row.PreferredLifetime = u32::MAX;
        row.DadState = IpDadStatePreferred;
        row.Address.Ipv4 = SOCKADDR_IN {
            sin_family: AF_INET,
            sin_port: 0,
            sin_addr: IN_ADDR {
                S_un: IN_ADDR_0 {
                    S_addr: u32::from_ne_bytes([10, 203, octet, slot + 1]),
                },
            },
            sin_zero: [0; 8],
        };
        let result = CreateUnicastIpAddressEntry(&row);
        if result.0 != 5010 {
            result.ok()?;
        }
    }
    Ok(())
}
pub fn clear(guid: &str, octet: u8, slot: u8) -> Result<()> {
    let guid = GUID::from_u128(uuid::Uuid::parse_str(guid.trim_matches(['{', '}']))?.as_u128());
    // SAFETY: Only the exact app-assigned virtual address is selected for deletion.
    unsafe {
        let mut luid = NET_LUID_LH::default();
        ConvertInterfaceGuidToLuid(&guid, &mut luid).ok()?;
        let mut row = MIB_UNICASTIPADDRESS_ROW::default();
        InitializeUnicastIpAddressEntry(&mut row);
        row.InterfaceLuid = luid;
        row.OnLinkPrefixLength = 24;
        row.Address.Ipv4 = SOCKADDR_IN {
            sin_family: AF_INET,
            sin_port: 0,
            sin_addr: IN_ADDR {
                S_un: IN_ADDR_0 {
                    S_addr: u32::from_ne_bytes([10, 203, octet, slot + 1]),
                },
            },
            sin_zero: [0; 8],
        };
        let result = DeleteUnicastIpAddressEntry(&row);
        if result.0 != 1168 && result.0 != 2 {
            result.ok()?;
        }
    }
    Ok(())
}
