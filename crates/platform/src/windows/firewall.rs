use anyhow::Result;
use windows::{
    Win32::{Foundation::VARIANT_TRUE, NetworkManagement::WindowsFirewall::*, System::Com::*},
    core::BSTR,
};
pub fn allow_game(game_exe: &std::path::Path, octet: u8) -> Result<()> {
    // SAFETY: COM objects are local to this initialized broker thread; only app-owned rules are changed.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
        let rules = policy.Rules()?;
        let rule: INetFwRule = CoCreateInstance(&NetFwRule, None, CLSCTX_INPROC_SERVER)?;
        let _ = rules.Remove(&BSTR::from("RLLanCompanion.Session"));
        rule.SetName(&BSTR::from("RLLanCompanion.Session"))?;
        rule.SetApplicationName(&BSTR::from(game_exe.to_string_lossy().as_ref()))?;
        rule.SetProtocol(17)?;
        rule.SetLocalPorts(&BSTR::from("1024-65535"))?;
        rule.SetRemoteAddresses(&BSTR::from(format!("10.203.{octet}.0/24")))?;
        rule.SetDirection(NET_FW_RULE_DIR_IN)?;
        rule.SetAction(NET_FW_ACTION_ALLOW)?;
        rule.SetEnabled(VARIANT_TRUE)?;
        rules.Add(&rule)?;
    }
    Ok(())
}
pub fn clear() -> Result<()> {
    // SAFETY: Delete only this application's named session rule.
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let policy: INetFwPolicy2 = CoCreateInstance(&NetFwPolicy2, None, CLSCTX_INPROC_SERVER)?;
        let _ = policy
            .Rules()?
            .Remove(&BSTR::from("RLLanCompanion.Session"));
    }
    Ok(())
}
