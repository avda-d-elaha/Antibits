/// Native Windows Single-Instance named mutex (`Local\Antibits_Desktop_SingleInstance_v1`).
/// Strictly prevents a second Antibits desktop instance from launching simultaneously and
/// brings the existing primary Antibits window back to the foreground.
pub struct SingleInstanceGuard {
    #[cfg(target_os = "windows")]
    handle: *mut std::ffi::c_void,
    already_running: bool,
}

unsafe impl Send for SingleInstanceGuard {}
unsafe impl Sync for SingleInstanceGuard {}

impl SingleInstanceGuard {
    pub fn acquire() -> Self {
        #[cfg(target_os = "windows")]
        {
            use std::ffi::c_void;
            use std::ptr;

            #[link(name = "kernel32")]
            extern "system" {
                fn CreateMutexW(
                    lp_mutex_attributes: *mut c_void,
                    b_initial_owner: i32,
                    lp_name: *const u16,
                ) -> *mut c_void;
                fn GetLastError() -> u32;
            }

            const ERROR_ALREADY_EXISTS: u32 = 183;
            let name: Vec<u16> = "Local\\Antibits_Desktop_SingleInstance_v1\0"
                .encode_utf16()
                .collect();

            let (handle, already_running) = unsafe {
                let h = CreateMutexW(ptr::null_mut(), 0, name.as_ptr());
                let err = GetLastError();
                (h, !h.is_null() && err == ERROR_ALREADY_EXISTS)
            };

            Self {
                handle,
                already_running,
            }
        }
        #[cfg(not(target_os = "windows"))]
        {
            Self {
                already_running: false,
            }
        }
    }

    pub fn is_secondary_instance(&self) -> bool {
        self.already_running
    }

    /// Restores and focuses the already-running primary Antibits window before the
    /// blocked secondary process exits cleanly.
    pub fn focus_existing_window(&self) {
        #[cfg(target_os = "windows")]
        {
            use std::ffi::c_void;
            use std::ptr;

            #[link(name = "user32")]
            extern "system" {
                fn FindWindowW(
                    lp_class_name: *const u16,
                    lp_window_name: *const u16,
                ) -> *mut c_void;
                fn ShowWindow(h_wnd: *mut c_void, n_cmd_show: i32) -> i32;
                fn SetForegroundWindow(h_wnd: *mut c_void) -> i32;
            }

            const SW_RESTORE: i32 = 9;
            let title: Vec<u16> = "Antibits\0".encode_utf16().collect();
            unsafe {
                let hwnd = FindWindowW(ptr::null(), title.as_ptr());
                if !hwnd.is_null() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                }
            }
        }
    }
}

impl Drop for SingleInstanceGuard {
    fn drop(&mut self) {
        #[cfg(target_os = "windows")]
        {
            use std::ffi::c_void;
            #[link(name = "kernel32")]
            extern "system" {
                fn CloseHandle(h_object: *mut c_void) -> i32;
            }
            if !self.handle.is_null() {
                unsafe {
                    let _ = CloseHandle(self.handle);
                }
                self.handle = std::ptr::null_mut();
            }
        }
    }
}
