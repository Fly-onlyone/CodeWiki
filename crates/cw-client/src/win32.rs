//! The Win32 calls of the client, its only `unsafe` code: ending the process
//! of a backend that hung and that no running program started
//! ([`crate::local`]).

#![allow(unsafe_code)]

use windows_sys::Win32::Foundation::{CloseHandle, HANDLE, WAIT_OBJECT_0};
use windows_sys::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    PROCESS_TERMINATE, QueryFullProcessImageNameW, TerminateProcess, WaitForSingleObject,
};

/// How long [`end_process_of`] waits for an ended process to be gone.
const END_WAIT_MS: u32 = 5_000;

/// A process handle, closed when dropped.
struct Process(HANDLE);

impl Drop for Process {
    fn drop(&mut self) {
        // SAFETY: the handle came from `OpenProcess`, is not null, and is
        // closed once, here.
        unsafe { CloseHandle(self.0) };
    }
}

/// End the process `pid` when its program's file is named `program`,
/// without regard to case, and wait a few seconds for it to be gone. False
/// when the process cannot be opened (it ended, or it is not this user's),
/// runs another program, or could not be ended.
pub(crate) fn end_process_of(pid: u32, program: &str) -> bool {
    let access = PROCESS_TERMINATE | PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE;
    // SAFETY: plain values; the handle returned is checked for null below.
    let handle = unsafe { OpenProcess(access, 0, pid) };
    if handle.is_null() {
        return false;
    }
    let process = Process(handle);
    let Some(file) = image_file(&process) else {
        return false;
    };
    let named = std::path::Path::new(&file)
        .file_name()
        .is_some_and(|name| name.to_string_lossy().eq_ignore_ascii_case(program));
    if !named {
        return false;
    }
    // SAFETY: the handle is open with PROCESS_TERMINATE.
    if unsafe { TerminateProcess(process.0, 1) } == 0 {
        return false;
    }
    // SAFETY: the handle is open with PROCESS_SYNCHRONIZE.
    unsafe { WaitForSingleObject(process.0, END_WAIT_MS) == WAIT_OBJECT_0 }
}

/// The full path of the program `process` runs.
fn image_file(process: &Process) -> Option<String> {
    let mut buffer = vec![0u16; 32_768];
    let mut size = u32::try_from(buffer.len()).ok()?;
    // SAFETY: the handle is open with PROCESS_QUERY_LIMITED_INFORMATION;
    // `buffer` holds `size` wide characters and outlives the call, which
    // writes at most that many and puts the count it wrote in `size`.
    let done = unsafe {
        QueryFullProcessImageNameW(
            process.0,
            PROCESS_NAME_WIN32,
            buffer.as_mut_ptr(),
            &mut size,
        )
    };
    if done == 0 {
        return None;
    }
    buffer.truncate(usize::try_from(size).ok()?);
    Some(String::from_utf16_lossy(&buffer))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::{Command, Stdio};

    #[test]
    fn only_a_process_of_the_named_program_is_ended() {
        let mut child = Command::new("ping")
            .args(["-n", "30", "127.0.0.1"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()
            .unwrap();
        let pid = child.id();
        // Another program's process stays.
        assert!(!end_process_of(pid, "codelore.exe"));
        assert!(matches!(child.try_wait(), Ok(None)));
        assert!(end_process_of(pid, "PING.EXE"));
        assert!(child.try_wait().unwrap().is_some());
    }
}
