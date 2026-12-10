use super::native::*;
use anyhow::{Result, ensure};
use std::{path::Path, ptr};
pub fn current_sid() -> Result<String> {
    // SAFETY: The current-process pseudo-handle is always valid in this process.
    process_sid(unsafe { GetCurrentProcess() })
}
pub(super) fn process_sid(process: Handle) -> Result<String> {
    // SAFETY: Token and SID buffers are owned for the duration of each Windows API call.
    unsafe {
        let mut token = ptr::null_mut();
        ensure!(
            OpenProcessToken(process, 8, &mut token) != 0,
            "Cannot open process token"
        );
        let mut required = 0;
        GetTokenInformation(token, 1, ptr::null_mut(), 0, &mut required);
        let mut buffer = vec![0usize; (required as usize).div_ceil(std::mem::size_of::<usize>())];
        let ok = GetTokenInformation(
            token,
            1,
            buffer.as_mut_ptr().cast(),
            required,
            &mut required,
        );
        CloseHandle(token);
        ensure!(ok != 0, "Cannot read process SID");
        let sid = *(buffer.as_ptr() as *const Handle);
        let mut text = ptr::null_mut();
        ensure!(
            ConvertSidToStringSidW(sid, &mut text) != 0,
            "Cannot format process SID"
        );
        let mut length = 0;
        while *text.add(length) != 0 {
            length += 1;
        }
        let out = String::from_utf16_lossy(std::slice::from_raw_parts(text, length));
        LocalFree(text.cast());
        Ok(out)
    }
}
pub fn protect_directory(path: &Path) -> Result<()> {
    let mut descriptor = ptr::null_mut();
    let sddl = wide("D:P(A;OICI;FA;;;SY)(A;OICI;FA;;;BA)(A;OICI;FRFX;;;AU)");
    // SAFETY: Windows allocates the descriptor; it is freed after the path ACL call.
    unsafe {
        ensure!(
            ConvertStringSecurityDescriptorToSecurityDescriptorW(
                sddl.as_ptr(),
                1,
                &mut descriptor,
                ptr::null_mut()
            ) != 0,
            "Invalid ACL"
        );
        let ok = SetFileSecurityW(
            wide(&path.to_string_lossy()).as_ptr(),
            0x80000004,
            descriptor,
        );
        LocalFree(descriptor);
        ensure!(ok != 0, "Cannot protect installation directory");
    }
    Ok(())
}
pub fn random_seed() -> Result<[u8; 32]> {
    let mut seed = [0; 32];
    // SAFETY: The output buffer is exactly 32 writable bytes; system RNG is selected.
    unsafe {
        ensure!(
            BCryptGenRandom(ptr::null_mut(), seed.as_mut_ptr(), 32, 2) >= 0,
            "System RNG failed"
        );
    }
    Ok(seed)
}
pub fn protect(data: &[u8]) -> Result<Vec<u8>> {
    crypt(data, true)
}
pub fn unprotect(data: &[u8]) -> Result<Vec<u8>> {
    crypt(data, false)
}
fn crypt(data: &[u8], encrypt: bool) -> Result<Vec<u8>> {
    let input = Blob {
        size: data.len().try_into()?,
        data: data.as_ptr() as *mut u8,
    };
    let mut output = Blob {
        size: 0,
        data: ptr::null_mut(),
    };
    // SAFETY: DPAPI borrows input and allocates output; copy then release with LocalFree.
    unsafe {
        let ok = if encrypt {
            CryptProtectData(
                &input,
                ptr::null(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                1,
                &mut output,
            )
        } else {
            CryptUnprotectData(
                &input,
                ptr::null_mut(),
                ptr::null(),
                ptr::null_mut(),
                ptr::null_mut(),
                1,
                &mut output,
            )
        };
        if ok == 0 {
            return Err(error());
        }
        let bytes = std::slice::from_raw_parts(output.data, output.size as usize).to_vec();
        LocalFree(output.data.cast());
        Ok(bytes)
    }
}
