//! The end of a run, and the messages built for it.
use core::arch::wasm32::unreachable;

#[link(wasm_import_module = "engine_host")]
unsafe extern "C" {
    #[link_name = "Fail"]
    fn host_fail(text: *const u8, len: usize);
    #[link_name = "Log"]
    fn host_log(text: *const u8, len: usize);
    #[link_name = "TestMode"]
    safe fn test_mode() -> i32;
}

/// Ends the run with a message.
pub fn fail(message: &[u8]) -> ! {
    // SAFETY: the host reads the message within the call.
    unsafe {
        host_log(message.as_ptr(), message.len());
        host_fail(message.as_ptr(), message.len());
    }
    // The host does not return from `Fail`.
    unreachable()
}

pub fn is_test_mode() -> bool {
    test_mode() != 0
}

/// A message built from texts and numbers. What doesn't fit is left out.
pub struct Message {
    text: [u8; 192],
    len: usize,
}

impl Message {
    pub const fn new() -> Self {
        Message { text: [0; 192], len: 0 }
    }

    pub fn text(&mut self, text: &[u8]) -> &mut Self {
        let room = &mut self.text[self.len..];
        let len = text.len().min(room.len());
        room[..len].copy_from_slice(&text[..len]);
        self.len += len;
        self
    }

    pub fn decimal(&mut self, number: u32) -> &mut Self {
        self.number(number, 10)
    }

    pub fn hexadecimal(&mut self, number: u32) -> &mut Self {
        self.number(number, 16)
    }

    fn number(&mut self, number: u32, radix: u32) -> &mut Self {
        let mut place = 1;
        while number / place >= radix {
            place *= radix;
        }
        while place > 0 {
            self.text(&[b"0123456789abcdef"[(number / place % radix) as usize]]);
            place /= radix;
        }
        self
    }

    pub fn fail(&self) -> ! {
        fail(&self.text[..self.len])
    }
}
