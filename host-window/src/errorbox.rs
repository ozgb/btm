//! A message box for an error that ends the program, for a player who sees no terminal.

/// Shows `text` in a box above every window and waits until it is closed. Only Windows has one; elsewhere this does nothing.
pub fn show(title: &str, text: &str) {
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        const MB_ICONERROR: u32 = 0x10;
        const MB_SETFOREGROUND: u32 = 0x1_0000;
        const MB_TOPMOST: u32 = 0x4_0000;
        #[link(name = "user32")]
        extern "system" {
            fn MessageBoxW(owner: *mut c_void, text: *const u16, caption: *const u16, kind: u32) -> i32;
        }
        let wide = |s: &str| s.encode_utf16().chain([0]).collect::<Vec<u16>>();
        let (text, title) = (wide(text), wide(title));
        // SAFETY: both strings end in a NUL and live until the call returns; there is no owner window
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), MB_ICONERROR | MB_SETFOREGROUND | MB_TOPMOST) };
    }
    #[cfg(not(windows))]
    let _ = (title, text);
}
