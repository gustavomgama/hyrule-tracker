pub trait Mem {
    fn read(&self, addr: u64, len: usize) -> Option<Vec<u8>>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Region {
    pub base: u64,
    pub size: u64,
    pub kind: u32,
}

pub trait GameProcess: Mem + Send {
    fn pid(&self) -> u32;
    fn regions(&self) -> Vec<Region>;
    fn alive(&self) -> bool;
    fn image_path(&self) -> Option<String> {
        None
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum OpenError {
    Unavailable,
    Failed(String),
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::os::windows::process::CommandExt;
    use windows_sys::Win32::Foundation::{CloseHandle, HANDLE};
    use windows_sys::Win32::System::Diagnostics::Debug::ReadProcessMemory;
    use windows_sys::Win32::System::Memory::{VirtualQueryEx, MEMORY_BASIC_INFORMATION};
    use windows_sys::Win32::System::Threading::{
        GetExitCodeProcess, OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_VM_READ,
    };

    use super::{GameProcess, Mem, OpenError, Region};

    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    const STILL_ACTIVE: u32 = 259;
    const MEM_COMMIT: u32 = 0x1000;
    const PAGE_GUARD: u32 = 0x100;
    const PAGE_NOACCESS: u32 = 0x01;

    pub fn memory_access() -> bool {
        true
    }

    pub fn find_processes(image: &str) -> Vec<u32> {
        let filter = format!("IMAGENAME eq {image}");
        let out = std::process::Command::new("tasklist.exe")
            .args(["/FI", &filter, "/FO", "CSV", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output();
        match out {
            Ok(out) => super::csv_pids(&String::from_utf8_lossy(&out.stdout)),
            Err(_) => Vec::new(),
        }
    }

    pub struct WindowsProcess {
        handle: HANDLE,
        pid: u32,
    }

    unsafe impl Send for WindowsProcess {}

    impl Drop for WindowsProcess {
        fn drop(&mut self) {
            unsafe { CloseHandle(self.handle) };
        }
    }

    impl Mem for WindowsProcess {
        fn read(&self, addr: u64, len: usize) -> Option<Vec<u8>> {
            if len == 0 {
                return Some(Vec::new());
            }
            let mut buf = vec![0u8; len];
            let mut got = 0usize;
            let ok = unsafe {
                ReadProcessMemory(
                    self.handle,
                    addr as *const c_void,
                    buf.as_mut_ptr() as *mut c_void,
                    len,
                    &mut got,
                )
            };
            if ok == 0 {
                return None;
            }
            buf.truncate(got.min(len));
            Some(buf)
        }
    }

    impl GameProcess for WindowsProcess {
        fn pid(&self) -> u32 {
            self.pid
        }

        fn regions(&self) -> Vec<Region> {
            let mut out = Vec::new();
            let mut addr = 0u64;
            let mut info = unsafe { std::mem::zeroed::<MEMORY_BASIC_INFORMATION>() };
            let size = std::mem::size_of::<MEMORY_BASIC_INFORMATION>();
            while unsafe { VirtualQueryEx(self.handle, addr as *const c_void, &mut info, size) }
                == size
            {
                let base = info.BaseAddress as u64;
                let len = info.RegionSize as u64;
                if len == 0 {
                    break;
                }
                let protect = info.Protect;
                if info.State == MEM_COMMIT
                    && protect != 0
                    && protect & PAGE_NOACCESS == 0
                    && protect & PAGE_GUARD == 0
                {
                    out.push(Region {
                        base,
                        size: len,
                        kind: info.Type,
                    });
                }
                addr = base.saturating_add(len);
                if addr == 0 {
                    break;
                }
            }
            out
        }

        fn alive(&self) -> bool {
            let mut code = 0u32;
            (unsafe { GetExitCodeProcess(self.handle, &mut code) }) != 0 && code == STILL_ACTIVE
        }

        fn image_path(&self) -> Option<String> {
            let mut buf = vec![0u16; 32768];
            let mut size = buf.len() as u32;
            let ok = unsafe {
                QueryFullProcessImageNameW(
                    self.handle,
                    PROCESS_NAME_WIN32,
                    buf.as_mut_ptr(),
                    &mut size,
                )
            };
            if ok == 0 {
                return None;
            }
            String::from_utf16(buf.get(..size as usize)?).ok()
        }
    }

    pub fn open_process(pid: u32) -> Result<Box<dyn GameProcess>, OpenError> {
        let handle =
            unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_VM_READ, 0, pid) };
        if handle.is_null() {
            return Err(OpenError::Failed(format!(
                "Couldn't open process {pid} for reading"
            )));
        }
        Ok(Box::new(WindowsProcess { handle, pid }))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::OpenError;

    pub fn memory_access() -> bool {
        false
    }

    pub fn find_processes(_image: &str) -> Vec<u32> {
        Vec::new()
    }

    pub fn open_process(_pid: u32) -> Result<Box<dyn super::GameProcess>, OpenError> {
        Err(OpenError::Unavailable)
    }
}

pub use platform::{find_processes, memory_access, open_process};

pub fn csv_pids(out: &str) -> Vec<u32> {
    out.lines()
        .filter_map(|line| line.split('"').nth(3))
        .filter_map(|pid| pid.trim().parse().ok())
        .collect()
}
