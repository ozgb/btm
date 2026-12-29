//! The list of sounds, whose places are the numbers that the weapons keep.
use super::text::{cut, Bytes};
use super::Loader;
use crate::import::load_slice;
use btm_abi::Pod;

const LONGEST: usize = 32;

#[repr(C)]
#[derive(Clone, Copy)]
struct Sound {
    /// 0 for a sound that only a weapon names.
    name_len: u8,
    file_len: u8,
    name: [u8; LONGEST],
    file: [u8; LONGEST],
    unused: [u8; 2],
}

// SAFETY: bytes.
unsafe impl Pod for Sound {}

impl Sound {
    fn name(&self) -> &[u8] {
        &self.name[..self.name_len as usize]
    }

    fn file(&self) -> &[u8] {
        &self.file[..self.file_len as usize]
    }

    fn set_file(&mut self, file: &[u8]) {
        self.file_len = file.len() as u8;
        self.file[..file.len()].copy_from_slice(file);
    }
}

pub struct Sounds {
    all: &'static mut [Sound],
    count: usize,
}

impl Sounds {
    const MOST: usize = 255;

    pub fn new() -> Self {
        Sounds { all: load_slice(Self::MOST), count: 0 }
    }

    fn used(&self) -> &[Sound] {
        &self.all[..self.count]
    }

    /// Adds a sound, when its name is new.
    fn add(&mut self, name: &[u8], file: &[u8]) {
        let is_known = !name.is_empty() && self.used().iter().any(|sound| sound.name().eq_ignore_ascii_case(name));
        if is_known || self.count >= Self::MOST {
            return;
        }
        let sound = &mut self.all[self.count];
        sound.name_len = name.len() as u8;
        sound.name[..name.len()].copy_from_slice(name);
        sound.set_file(file);
        self.count += 1;
    }

    /// The number of the first sound of this file, which is added when there is none. 0 in a full list.
    fn number(&mut self, file: &[u8]) -> u16 {
        if let Some(number) = self.used().iter().position(|sound| sound.file().eq_ignore_ascii_case(file)) {
            return number as u16;
        }
        if self.count >= Self::MOST {
            return 0;
        }
        self.all[self.count].set_file(file);
        self.count += 1;
        (self.count - 1) as u16
    }
}

impl Loader {
    /// Adds the record's sound to the list.
    pub fn load_sound(&mut self, name: Bytes) {
        if let Some(file) = self.fields.find(b"sound") {
            self.sounds.add(cut(name, LONGEST), cut(file, LONGEST));
        }
    }

    /// The number of the sound that the record's field names.
    pub fn sound_number(&mut self, field: &[u8]) -> u16 {
        const NO_SOUND: u16 = 65535;
        self.fields.find(field).map_or(NO_SOUND, |file| self.sounds.number(cut(file, LONGEST)))
    }
}
