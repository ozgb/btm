//! The parsed TDF files (`specs/engine.md`, 4.10).
use crate::block::{given, head};
use crate::fail::fail;
use crate::number::{read_double, read_int};
use crate::text::{bytes, copy, len};
use btm_abi::{record, Array, Field, Pod, Record, Text};
use core::marker::PhantomData;

#[link(wasm_import_module = "files")]
unsafe extern "C" {
    #[link_name = "LengthByName"]
    safe fn length_by_name(path: Text) -> u32;
    /// Writes up to `size` bytes to `buffer`.
    #[link_name = "ReadAt"]
    fn read_at(path: Text, buffer: u32, position: u32, size: u32) -> u32;
}

/// The linear address of a record, 0 for none.
#[repr(transparent)]
pub struct Link<R> {
    address: u32,
    record: PhantomData<R>,
}

impl<R> Clone for Link<R> {
    fn clone(&self) -> Self {
        *self
    }
}

impl<R> Copy for Link<R> {}

// SAFETY: a transparent `u32`.
unsafe impl<R> Pod for Link<R> {}

impl<R: Record> Link<R> {
    pub fn to(record: Option<R>) -> Self {
        Link { address: record.map_or(0, R::addr), record: PhantomData }
    }

    pub fn target(self) -> Option<R> {
        // SAFETY: the fields that hold a link are null or good, and the address of 0 is taken out.
        given(unsafe { R::at(self.address) })
    }
}

record! {
    /// A `TdfFileLayout`, in the caller's memory.
    pub struct TdfFile: 12 {
        root: Link<Node> = 0,
        current: Link<Node> = 4,
        flags: u32 = 8,
    }

    /// A TDF record: an allocation that its name follows, with a NUL. The host numbers the records of a replay by the first two words
    /// (`rec#N`), and reads nothing else of the layout.
    pub struct Node: 24 {
        first_child: Link<Node> = 0,
        next: Link<Node> = 4,
        fields: Link<Entry> = 8,
        parent: Link<Node> = 12,
        last_child: Link<Node> = 16,
        name_len: u32 = 20,
    }

    /// A field of a TDF record: an allocation that its name and its value follow, each with a NUL.
    pub struct Entry: 12 {
        next: Link<Entry> = 0,
        name_len: u32 = 4,
        value_len: u32 = 8,
    }
}

/// Allocates a record and the texts after it, each with a NUL.
fn new_record<R: Record>(texts: &[&[u8]]) -> R {
    let texts_size: u32 = texts.iter().map(|text| text.len() as u32 + 1).sum();
    let address = head().alloc(R::SIZE + texts_size);
    let mut at = address + R::SIZE;
    for text in texts {
        // SAFETY: the allocation has room for the texts, and nothing refers to it yet. Its bytes are 0.
        at = unsafe { copy(text.as_ptr() as u32, at, text.len() as u32) } + 1;
    }
    // SAFETY: the allocation has room for the record.
    unsafe { R::at(address) }
}

/// The text of `len` bytes at `offset` in the allocation of a record.
fn text_in<R: Record>(record: &R, offset: u32, len: u32) -> &[u8] {
    // SAFETY: the texts of a record are not written after `new_record`, and the callers keep none past the record's end.
    unsafe { core::slice::from_raw_parts((record.addr() + offset) as *const u8, len as usize) }
}

impl Entry {
    fn new(next: Link<Entry>, name: &[u8], value: &[u8]) -> Self {
        let entry: Entry = new_record(&[name, value]);
        entry.next().set(next);
        entry.name_len().set(name.len() as u32);
        entry.value_len().set(value.len() as u32);
        entry
    }

    fn name(&self) -> &[u8] {
        text_in(self, Self::SIZE, self.name_len().get())
    }

    fn value(&self) -> &[u8] {
        text_in(self, Self::SIZE + self.name_len().get() + 1, self.value_len().get())
    }
}

impl Node {
    /// A new record, the last child of its parent.
    fn new(name: &[u8], parent: Option<Node>) -> Self {
        let node: Node = new_record(&[name]);
        node.parent().set(Link::to(parent));
        node.name_len().set(name.len() as u32);
        if let Some(parent) = parent {
            let link = parent.last_child().get().target().map_or(parent.first_child(), Node::next);
            link.set(Link::to(Some(node)));
            parent.last_child().set(Link::to(Some(node)));
        }
        node
    }

    fn name(&self) -> &[u8] {
        text_in(self, Self::SIZE, self.name_len().get())
    }

    /// The link to the first field whose name is this one without case, or the one at the end of the fields.
    fn find(self, name: &[u8]) -> Field<Link<Entry>> {
        let mut link = self.fields();
        while let Some(entry) = link.get().target() {
            if entry.name().eq_ignore_ascii_case(name) {
                break;
            }
            link = entry.next();
        }
        link
    }

    /// Keeps a field by the rule of "What a record keeps".
    fn keep(self, name: &[u8], value: &[u8]) {
        let link = self.find(name);
        let same_name = link.get().target().filter(|entry| entry.name() == name);
        let next = same_name.map_or(link.get(), |entry| entry.next().get());
        link.set(Link::to(Some(Entry::new(next, name, value))));
        if let Some(replaced) = same_name {
            head().free(replaced.addr());
        }
    }

    /// Frees the record, the records inside it and the fields of all.
    fn free(self) {
        let mut node = self;
        loop {
            if let Some(child) = node.first_child().get().target() {
                node = child;
                continue;
            }
            let (next, parent) = (node.next().get().target(), node.parent().get().target());
            let mut entry = node.fields().get().target();
            while let Some(freed) = entry {
                entry = freed.next().get().target();
                head().free(freed.addr());
            }
            head().free(node.addr());
            if node.addr() == self.addr() {
                return;
            }
            node = match (next, parent) {
                (Some(next), _) => next,
                (None, Some(parent)) => {
                    parent.first_child().set(Link::to(None));
                    parent
                }
                (None, None) => return,
            };
        }
    }
}

const fn is_blank(byte: u8) -> bool {
    matches!(byte, b' ' | b'\t' | b'\r' | b'\n')
}

fn trim_start(mut text: &[u8]) -> &[u8] {
    while let [first, rest @ ..] = text {
        if !is_blank(*first) {
            break;
        }
        text = rest;
    }
    text
}

fn trim(text: &[u8]) -> &[u8] {
    let mut text = trim_start(text);
    while let [rest @ .., last] = text {
        if !is_blank(*last) {
            break;
        }
        text = rest;
    }
    text
}

/// The text before the first `mark`, and the text after it.
fn split_at_mark(text: &[u8], mark: u8) -> Option<(&[u8], &[u8])> {
    let place = text.iter().position(|&byte| byte == mark)?;
    Some((&text[..place], &text[place + 1..]))
}

/// Every comment becomes spaces, in one pass from the start.
fn blank_comments(mut text: &mut [u8]) {
    while let Some(start) = text.windows(2).position(|pair| matches!(pair, [b'/', b'/' | b'*'])) {
        let comment = &mut text[start..];
        let end = if comment[1] == b'/' {
            comment.iter().position(|&byte| byte == b'\n')
        } else {
            comment[2..].windows(2).position(|pair| matches!(pair, [b'*', b'/'])).map(|place| place + 4)
        };
        let (comment, rest) = comment.split_at_mut(end.unwrap_or(comment.len()));
        comment.fill(b' ');
        text = rest;
    }
}

/// Ends the run with the parse error of a text.
fn fail_to_parse(cause: &[u8], node: Node, path: Text) -> ! {
    // SAFETY: nothing writes to the path before the run ends.
    let parts: [&[u8]; 6] = [b"Parse error in .TDF File! ", cause, b" - name = '", node.name(), b"' from file ", unsafe { bytes(path) }];
    let size = parts.iter().map(|part| part.len()).sum::<usize>();
    // A path is too long for a message on the stack.
    let message = head().alloc(size as u32);
    let mut at = message;
    for part in parts {
        // SAFETY: the allocation has room for the parts.
        at = unsafe { copy(part.as_ptr() as u32, at, part.len() as u32) };
    }
    // SAFETY: the bytes of the message.
    fail(unsafe { core::slice::from_raw_parts(message as *const u8, size) })
}

/// The root record of a text. A text that doesn't parse ends the run.
fn parse(text: &mut [u8], path: Text) -> Node {
    blank_comments(text);
    let root = Node::new(b"root", None);
    let mut node = root;
    let mut text = &*text;
    loop {
        text = trim_start(text);
        let parent = node.parent().get().target();
        match (text, parent) {
            ([] | [b'}', ..], None) => return root,
            ([], Some(_)) => fail_to_parse(b"Unexpected end of file", node, path),
            ([b'}', rest @ ..], Some(parent)) => {
                node = parent;
                text = rest;
            }
            ([b'[', rest @ ..], _) => {
                let Some((name, rest)) = split_at_mark(rest, b']') else { fail_to_parse(b"Record name - ']' not found", node, path) };
                let [b'{', body @ ..] = trim_start(rest) else { fail_to_parse(b"Record - '{' not found", node, path) };
                node = Node::new(trim(name), Some(node));
                text = body;
            }
            _ => {
                let Some((name, rest)) = split_at_mark(text, b'=') else { fail_to_parse(b"Data field - '=' not found", node, path) };
                let Some((value, rest)) = split_at_mark(rest, b';') else { fail_to_parse(b"Data field - ';' not found", node, path) };
                node.keep(trim(name), trim(value));
                text = rest;
            }
        }
    }
}

impl TdfFile {
    fn hold(self, root: Option<Node>) {
        self.root().set(Link::to(root));
        self.current().set(Link::to(None));
        self.flags().set(0);
    }
}

#[no_mangle]
pub extern "C" fn TdfFile_Construct(file: TdfFile) {
    file.hold(None);
}

#[no_mangle]
pub extern "C" fn TdfFile_Destruct(file: TdfFile) {
    if let Some(root) = file.root().get().target() {
        root.free();
    }
    file.hold(None);
}

#[no_mangle]
pub extern "C" fn TdfFile_LoadFile(file: TdfFile, path: Text) -> u32 {
    let size = length_by_name(path);
    if size == 0 {
        return 0;
    }
    let buffer = head().alloc(size.saturating_add(1));
    // SAFETY: the buffer has room for the file.
    if unsafe { read_at(path, buffer, 0, size) } == 0 {
        head().free(buffer);
        return 0;
    }
    // SAFETY: the bytes of the buffer, which nothing else refers to until it is freed.
    let text = unsafe { core::slice::from_raw_parts_mut(buffer as *mut u8, size as usize) };
    let end = text.iter().position(|&byte| byte == 0).unwrap_or(text.len());
    let root = parse(&mut text[..end], path);
    head().free(buffer);
    if let Some(old) = file.root().get().target() {
        old.free();
    }
    file.hold(Some(root));
    1
}

#[no_mangle]
pub extern "C" fn TdfFile_SelectRecord(file: TdfFile, name: Text) -> u32 {
    // SAFETY: the slot writes only the file.
    let name = unsafe { bytes(name) };
    let from = file.current().get().target().or(file.root().get().target());
    let mut found = from.and_then(|node| node.first_child().get().target());
    while let Some(node) = found.filter(|node| !node.name().eq_ignore_ascii_case(name)) {
        found = node.next().get().target();
    }
    file.current().set(Link::to(found));
    found.is_some() as u32
}

/// The field that a lookup of a key finds.
fn look_up(node: Node, key: Text) -> Option<Entry> {
    // SAFETY: nothing is written before the result of `bytes` is dropped.
    node.find(unsafe { bytes(key) }).get().target()
}

#[no_mangle]
pub extern "C" fn TdfRecord_GetFieldInt(node: Node, key: Text, default: i32) -> i32 {
    look_up(node, key).map_or(default, |entry| read_int(entry.value()))
}

#[no_mangle]
pub extern "C" fn TdfRecord_GetFieldDouble(node: Node, key: Text, default: f64) -> f64 {
    look_up(node, key).map_or(default, |entry| read_double(entry.value()))
}

/// `to` has room for `size` bytes, at least 1, and for `default`, which may be null.
#[no_mangle]
pub extern "C" fn TdfRecord_GetFieldString(node: Node, to: u32, key: Text, size: u32, default: Text) -> u32 {
    let Some(entry) = look_up(node, key) else {
        if let Some(default) = given(default) {
            // SAFETY: the caller's buffer has room for the text and its NUL.
            unsafe { copy(default.addr(), to, len(default) + 1) };
        }
        return 0;
    };
    let value = entry.value();
    let value_len = (value.len() as u32).min(size - 1);
    // SAFETY: the caller's buffer, of `size` bytes.
    unsafe {
        copy(value.as_ptr() as u32, to, value_len);
        Array::<u8>::at(to).nth(value_len).set(0);
    }
    1
}

#[no_mangle]
pub extern "C" fn TdfFile_SelectRecordAt(file: TdfFile, index: i32) -> u32 {
    let from = file.current().get().target().or(file.root().get().target());
    let mut found = from.and_then(|node| node.first_child().get().target());
    let mut left = index;
    while left > 0 && found.is_some() {
        found = found.and_then(|node| node.next().get().target());
        left -= 1;
    }
    if index < 0 {
        found = None;
    }
    file.current().set(Link::to(found));
    found.is_some() as u32
}
