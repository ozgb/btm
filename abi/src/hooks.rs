use crate::{Field, Word};

/// The test of `specs/hooks.md`, section 4.1: whether `hook` is to be raised for `subject`, of which there are `range`. A subject
/// out of the range has no bit, and the hook is raised for it.
///
/// # Safety
/// `words` holds the address of the hook words: a count, the hooks' active words, and at the count the addresses of their bitsets.
#[inline]
pub unsafe fn hook_wanted(words: &Word, hook: u32, subject: i32, range: u32) -> bool {
    let words = words.get();
    let word = |index: u32| Field::<u32>::at(words + 4 * index).get();
    if word(hook) == 0 {
        return false;
    }
    let subject = subject as u32;
    if subject >= range {
        return true;
    }
    let bits = word(word(0) + hook);
    Field::<u8>::at(bits + subject / 8).get() >> (subject % 8) & 1 != 0
}
