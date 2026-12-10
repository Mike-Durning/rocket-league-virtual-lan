use std::ffi::c_void;
pub type Handle = *mut c_void;
#[repr(C)]
#[derive(Default)]
pub struct Overlapped {
    pub internal: usize,
    pub internal_high: usize,
    pub offset: u32,
    pub offset_high: u32,
    pub event: Handle,
}
#[repr(C)]
pub struct SecurityAttributes {
    pub length: u32,
    pub descriptor: Handle,
    pub inherit: i32,
}
#[repr(C)]
pub struct Blob {
    pub size: u32,
    pub data: *mut u8,
}
#[link(name = "kernel32")]
unsafe extern "system" {
    pub fn CreateMutexW(attrs: *const SecurityAttributes, owner: i32, name: *const u16) -> Handle;
    pub fn GetCurrentProcess() -> Handle;
    pub fn GetLastError() -> u32;
    pub fn CloseHandle(h: Handle) -> i32;
    pub fn OpenProcess(access: u32, inherit: i32, pid: u32) -> Handle;
    pub fn QueryFullProcessImageNameW(h: Handle, flags: u32, name: *mut u16, size: *mut u32)
    -> i32;
    pub fn GetExitCodeProcess(h: Handle, code: *mut u32) -> i32;
    pub fn DuplicateHandle(
        source: Handle,
        h: Handle,
        target: Handle,
        out: *mut Handle,
        access: u32,
        inherit: i32,
        options: u32,
    ) -> i32;
    pub fn LocalFree(p: Handle) -> Handle;
    pub fn FlushFileBuffers(h: Handle) -> i32;
    pub fn CreateEventW(
        attrs: *const SecurityAttributes,
        manual: i32,
        initial: i32,
        name: *const u16,
    ) -> Handle;
    pub fn GetOverlappedResult(
        h: Handle,
        overlapped: *mut Overlapped,
        bytes: *mut u32,
        wait: i32,
    ) -> i32;
    pub fn ReadFile(
        h: Handle,
        buffer: *mut u8,
        len: u32,
        read: *mut u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    pub fn WriteFile(
        h: Handle,
        buffer: *const u8,
        len: u32,
        written: *mut u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    pub fn DeviceIoControl(
        h: Handle,
        code: u32,
        input: *const c_void,
        input_len: u32,
        output: *mut c_void,
        output_len: u32,
        returned: *mut u32,
        overlapped: *mut Overlapped,
    ) -> i32;
    pub fn CreateIoCompletionPort(
        file: Handle,
        existing: Handle,
        key: usize,
        threads: u32,
    ) -> Handle;
    pub fn GetQueuedCompletionStatus(
        port: Handle,
        bytes: *mut u32,
        key: *mut usize,
        overlapped: *mut *mut Overlapped,
        timeout: u32,
    ) -> i32;
    pub fn PostQueuedCompletionStatus(
        port: Handle,
        bytes: u32,
        key: usize,
        overlapped: *const Overlapped,
    ) -> i32;
    pub fn CancelIoEx(file: Handle, overlapped: *const Overlapped) -> i32;
    pub fn CreateNamedPipeW(
        name: *const u16,
        mode: u32,
        pipe_mode: u32,
        max: u32,
        out_size: u32,
        in_size: u32,
        timeout: u32,
        security: *const SecurityAttributes,
    ) -> Handle;
    pub fn ConnectNamedPipe(pipe: Handle, overlapped: *mut Overlapped) -> i32;
    pub fn DisconnectNamedPipe(pipe: Handle) -> i32;
    pub fn GetNamedPipeServerProcessId(pipe: Handle, pid: *mut u32) -> i32;
    pub fn GetNamedPipeClientProcessId(pipe: Handle, pid: *mut u32) -> i32;
}
#[link(name = "advapi32")]
unsafe extern "system" {
    pub fn OpenProcessToken(h: Handle, access: u32, token: *mut Handle) -> i32;
    pub fn GetTokenInformation(
        token: Handle,
        class: u32,
        buffer: Handle,
        len: u32,
        required: *mut u32,
    ) -> i32;
    pub fn ConvertSidToStringSidW(sid: Handle, out: *mut *mut u16) -> i32;
    pub fn ConvertStringSecurityDescriptorToSecurityDescriptorW(
        text: *const u16,
        revision: u32,
        out: *mut Handle,
        size: *mut u32,
    ) -> i32;
    pub fn SetFileSecurityW(path: *const u16, info: u32, descriptor: Handle) -> i32;
}
#[link(name = "crypt32")]
unsafe extern "system" {
    pub fn CryptProtectData(
        input: *const Blob,
        description: *const u16,
        entropy: *const Blob,
        reserved: Handle,
        prompt: Handle,
        flags: u32,
        out: *mut Blob,
    ) -> i32;
    pub fn CryptUnprotectData(
        input: *const Blob,
        description: *mut *mut u16,
        entropy: *const Blob,
        reserved: Handle,
        prompt: Handle,
        flags: u32,
        out: *mut Blob,
    ) -> i32;
}
#[link(name = "bcrypt")]
unsafe extern "system" {
    pub fn BCryptGenRandom(algorithm: Handle, buffer: *mut u8, len: u32, flags: u32) -> i32;
}
pub fn wide(value: &str) -> Vec<u16> {
    value.encode_utf16().chain(Some(0)).collect()
}
pub fn error() -> anyhow::Error {
    std::io::Error::last_os_error().into()
}
