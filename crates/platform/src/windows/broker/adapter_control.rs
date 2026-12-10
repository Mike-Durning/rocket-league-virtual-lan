use super::*;
pub(super) fn virtual_octet(id: &str) -> u8 {
    id.as_bytes()
        .iter()
        .fold(0u8, |a, b| a.wrapping_mul(31).wrapping_add(*b))
}
pub(super) fn set_media(handle: Handle, connected: bool) -> Result<()> {
    let mut value = connected as u32;
    let mut returned = 0;
    // SAFETY: Event and OVERLAPPED remain owned until the synchronous control completion finishes.
    unsafe {
        let event = CreateEventW(ptr::null(), 1, 0, ptr::null());
        ensure!(!event.is_null(), "Cannot create driver event");
        let mut ov = Overlapped {
            event,
            ..Default::default()
        };
        let mut ok = DeviceIoControl(
            handle,
            0x00220018,
            (&mut value as *mut u32).cast(),
            4,
            ptr::null_mut(),
            0,
            &mut returned,
            &mut ov,
        );
        if ok == 0 && GetLastError() == 997 {
            ok = GetOverlappedResult(handle, &mut ov, &mut returned, 1);
        }
        CloseHandle(event);
        ensure!(ok != 0, "Cannot update TAP media status");
    }
    Ok(())
}
