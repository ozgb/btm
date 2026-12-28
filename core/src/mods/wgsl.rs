//! What a mod's WGSL file draws. The host's renderer checks the file; this only tells the two kinds of file apart before it does.

/// Whether a file draws shapes (`specs/client-lua.md`, section 4.16): it has a function `corner` or `paint`, and none is called `effect`.
pub fn draws_shapes(file: &[u8]) -> bool {
    // as the renderer reads it
    let file = file.strip_prefix(b"\xef\xbb\xbf").unwrap_or(file);
    let (mut found, mut at, mut after_fn) = (false, 0, false);
    while at < file.len() {
        let rest = &file[at..];
        let length = rest.iter().position(|b| !(b.is_ascii_alphanumeric() || *b == b'_' || *b >= 0x80)).unwrap_or(rest.len());
        if length > 0 {
            let word = &rest[..length];
            match word {
                b"effect" if after_fn => return false,
                b"corner" | b"paint" if after_fn => found = true,
                _ => {}
            }
            after_fn = word == b"fn";
            at += length;
        } else if rest.starts_with(b"//") {
            at += rest.iter().position(|b| *b == b'\n').unwrap_or(rest.len());
        } else if rest.starts_with(b"/*") {
            at += comment(rest);
        } else {
            after_fn &= rest[0].is_ascii_whitespace();
            at += 1;
        }
    }
    found
}

/// The length of the block comment that the text starts with. One can have others in it.
fn comment(text: &[u8]) -> usize {
    let (mut at, mut depth) = (2, 1);
    while depth > 0 && at < text.len() {
        let step = match &text[at..] {
            [b'/', b'*', ..] => 1,
            [b'*', b'/', ..] => -1,
            _ => 0,
        };
        depth += step;
        at += if step == 0 { 1 } else { 2 };
    }
    at
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_of_shapes_is_told_from_an_effect() {
        let shapes = |text: &str| draws_shapes(text.as_bytes());
        assert!(shapes("fn corner(shape: i32, corner: i32) -> BtmCorner {}\nfn paint(p: BtmPoint) -> vec4<f32> {}"));
        assert!(shapes("fn/* a /* b */ fn effect() */corner(){}") && shapes("// fn effect\nfn\n// so\npaint(p"));
        // an effect may have a function of that name, and a word of it is none
        assert!(!shapes("\u{feff}fn effect() {} fn paint() {}") && shapes("\u{feff}fn paint() {}"));
        assert!(!shapes("fn corner() {} fn effect(at: vec2<f32>) {}") && !shapes("fn effect() {} fn paint() {}"));
        assert!(!shapes("fn corners() {} fn my_paint() {} let paint = 1; fn(paint)") && !shapes("// fn paint()") && !shapes("/* fn paint()") && !shapes(""));
    }
}
