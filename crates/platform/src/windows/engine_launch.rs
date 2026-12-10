use anyhow::{Result, ensure};
use windows::{
    Win32::System::{
        JobObjects::{
            IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
            JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
            QueryInformationJobObject,
        },
        Threading::GetCurrentProcess,
    },
    core::BOOL,
};

/// A stdio host can own a kill-on-close Job. Inheriting it would destroy already
/// accepted work on host exit. A restricted host must start the engine independently.
pub(crate) fn allow_inherited_job() -> Result<()> {
    let mut in_job = BOOL::default();
    let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
    // SAFETY: Query only the current process and its enclosing job. The output buffer
    // matches the requested information class and stays live until the query returns.
    unsafe {
        IsProcessInJob(GetCurrentProcess(), None, &mut in_job)?;
        if in_job.as_bool() {
            QueryInformationJobObject(
                None,
                JobObjectExtendedLimitInformation,
                (&mut limits as *mut JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                size_of_val(&limits) as u32,
                None,
            )?;
            ensure!(
                !limits
                    .BasicLimitInformation
                    .LimitFlags
                    .contains(JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE),
                "This host forbids independent processes. Start rl-engine from the desktop or a separate terminal."
            );
        }
    }
    Ok(())
}

use std::{
    ffi::OsStr,
    os::windows::{
        ffi::OsStrExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
        process::ExitStatusExt,
    },
    path::Path,
    process::ExitStatus,
};
use windows::{
    Win32::{
        Foundation::{ERROR_ACCESS_DENIED, HANDLE, STILL_ACTIVE},
        System::Threading::{
            CREATE_BREAKAWAY_FROM_JOB, CREATE_NEW_PROCESS_GROUP, CREATE_NO_WINDOW, CreateProcessW,
            GetExitCodeProcess, PROCESS_CREATION_FLAGS, PROCESS_INFORMATION, STARTUPINFOW,
        },
    },
    core::{PCWSTR, PWSTR},
};

pub(crate) struct EngineProcess(OwnedHandle);
impl EngineProcess {
    pub(crate) fn try_wait(&self) -> Result<Option<ExitStatus>> {
        let mut code = 0;
        // SAFETY: The owned handle remains open during the query.
        unsafe {
            GetExitCodeProcess(HANDLE(self.0.as_raw_handle()), &mut code)?;
        }
        Ok((code != STILL_ACTIVE.0 as u32).then(|| ExitStatus::from_raw(code)))
    }
}

fn quoted_path(path: &OsStr) -> Result<Vec<u16>> {
    let units: Vec<_> = path.encode_wide().collect();
    ensure!(
        !units.contains(&0) && !units.contains(&34),
        "Invalid Windows path"
    );
    let trailing = units.iter().rev().take_while(|u| **u == 92).count();
    let mut quoted = vec![34];
    quoted.extend(units);
    quoted.extend(std::iter::repeat_n(92, trailing));
    quoted.push(34);
    Ok(quoted)
}

pub(crate) fn spawn(binary: &Path, profile: &Path) -> Result<EngineProcess> {
    let mut image: Vec<_> = binary.as_os_str().encode_wide().collect();
    let mut args = quoted_path(binary.as_os_str())?;
    args.extend(" --profile ".encode_utf16());
    args.extend(quoted_path(profile.as_os_str())?);
    args.push(0);
    image.push(0);
    let create = |extra: PROCESS_CREATION_FLAGS| -> windows::core::Result<EngineProcess> {
        let mut command = args.clone();
        let start = STARTUPINFOW {
            cb: size_of::<STARTUPINFOW>() as u32,
            ..Default::default()
        };
        let mut child = PROCESS_INFORMATION::default();
        // SAFETY: Both wide strings are terminated. No handles, including the agent's
        // stdio pipes, are inherited. Windows initializes both owned handles on success.
        unsafe {
            CreateProcessW(
                PCWSTR(image.as_ptr()),
                Some(PWSTR(command.as_mut_ptr())),
                None,
                None,
                false,
                CREATE_NEW_PROCESS_GROUP | CREATE_NO_WINDOW | extra,
                None,
                PCWSTR::null(),
                &start,
                &mut child,
            )?;
            let _thread = OwnedHandle::from_raw_handle(child.hThread.0);
            Ok(EngineProcess(OwnedHandle::from_raw_handle(
                child.hProcess.0,
            )))
        }
    };
    match create(CREATE_BREAKAWAY_FROM_JOB) {
        Ok(child) => Ok(child),
        Err(e) if e.code() == ERROR_ACCESS_DENIED.to_hresult() => {
            allow_inherited_job()?;
            Ok(create(PROCESS_CREATION_FLAGS::default())?)
        }
        Err(e) => Err(e.into()),
    }
}
