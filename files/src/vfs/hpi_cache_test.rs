//! The decoded chunks an archive keeps (`hpi::ChunkCache`).

#![allow(
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

use std::sync::Arc;

use super::hpi::{HpiRecord, HPI_CHUNK_SIZE, KEPT_CHUNKS};
use super::hpi_write::ArchiveFile;
use super::provider_index::EntrySource;
use super::test_support::{authored_archive, u32_at, write_file, CountingReader, TempDir};
use super::{Archive, ArchiveOptions, GameFiles, ReadOutcome};

const CHUNK: usize = HPI_CHUNK_SIZE as usize;

/// Bytes that differ from place to place, and that `seed` tells apart.
fn bytes(len: usize, seed: u8) -> Vec<u8> {
    (0..len)
        .map(|i| (i as u32).wrapping_mul(2_654_435_761).to_le_bytes()[3] ^ seed)
        .collect()
}

fn open(data: Vec<u8>) -> (Archive, Arc<CountingReader>) {
    let size = data.len() as u64;
    let reader = CountingReader::new(data);
    let archive = Archive::new(
        "kept.hpi",
        Arc::clone(&reader),
        size,
        ArchiveOptions::default(),
    )
    .unwrap();
    reader.reset();
    (archive, reader)
}

fn record(archive: &Archive, name: &str) -> HpiRecord {
    match archive.lookup(name.as_bytes()).unwrap().source {
        EntrySource::Record(record) => record,
        _ => panic!("{name} is not a file of the archive"),
    }
}

fn read(archive: &Archive, record: HpiRecord, at: usize, len: usize) -> Vec<u8> {
    archive
        .read_record_range(record, at as u64, Some(len))
        .unwrap()
}

#[test]
fn a_file_read_in_pieces_is_the_file_and_is_decoded_once() {
    // The last chunk is longer than a piece, so no one piece takes it whole.
    let data = bytes(3 * CHUNK + 5000, 0);
    let (archive, reader) = open(authored_archive(
        &[ArchiveFile::new("large.bin", &data)],
        true,
    ));
    let large = record(&archive, "large.bin");
    // Pieces of this length cross every chunk's end somewhere inside a piece.
    let pieces = || {
        let mut got = Vec::new();
        while got.len() < data.len() {
            got.extend(read(&archive, large, got.len(), 997));
        }
        got
    };
    assert!(pieces() == data, "pieces of the file differ from it");
    reader.reset();
    assert!(pieces() == data, "kept chunks differ from the file");
    assert_eq!(reader.calls(), 0, "a kept chunk was read again");
    for (at, len) in [
        (CHUNK - 1, 2),
        (CHUNK, 1),
        (CHUNK - 3, CHUNK + 6),
        (3 * CHUNK + 4999, 9),
    ] {
        let end = (at + len).min(data.len());
        assert!(
            read(&archive, large, at, len) == data[at..end],
            "{at} {len}"
        );
    }
    // A range that reaches past what is kept goes to the archive for the rest.
    let (fresh, _) = open(authored_archive(
        &[ArchiveFile::new("large.bin", &data)],
        true,
    ));
    let large = record(&fresh, "large.bin");
    assert!(read(&fresh, large, 10, 10) == data[10..20]);
    assert!(read(&fresh, large, 10, 2 * CHUNK + 100) == data[10..2 * CHUNK + 110]);
}

#[test]
fn a_chunk_that_fails_to_decode_fails_again() {
    let data = bytes(2 * CHUNK, 0);
    let mut archive_bytes = authored_archive(&[ArchiveFile::new("large.bin", &data)], true);
    let (archive, _) = open(archive_bytes.clone());
    let table = record(&archive, "large.bin").data_offset as usize;
    // The table's two words, the first chunk, then the second.
    let second = table + 8 + u32_at(&archive_bytes, table);
    assert_eq!(&archive_bytes[second..second + 4], b"SQSH");
    archive_bytes[second + 15] ^= 1; // the checksum
    let (archive, _) = open(archive_bytes);
    let large = record(&archive, "large.bin");
    assert!(read(&archive, large, 0, 16) == data[..16]);
    for _ in 0..2 {
        for (at, len) in [(CHUNK, 16), (CHUNK - 8, 16)] {
            let got = archive.read_record_range(large, at as u64, Some(len));
            assert!(
                got.as_ref().is_err_and(|e| e.is_malformed_archive()),
                "{at}: {got:?}"
            );
        }
    }
    assert_eq!(archive.chunks.kept().0, 1);
}

#[test]
fn a_read_of_a_whole_file_keeps_nothing() {
    let data = bytes(2 * CHUNK + 19, 0);
    let (archive, _) = open(authored_archive(
        &[ArchiveFile::new("large.bin", &data)],
        true,
    ));
    let large = record(&archive, "large.bin");
    assert!(archive.read_record_range(large, 0, None).unwrap() == data);
    assert_eq!(archive.chunks.kept(), (0, 0));
}

#[test]
fn the_chunks_kept_are_bounded_and_the_least_used_goes_first() {
    let names: Vec<String> = (0..KEPT_CHUNKS + 8).map(|i| format!("f{i}")).collect();
    let files: Vec<ArchiveFile> = names
        .iter()
        .enumerate()
        .map(|(i, name)| ArchiveFile::new(name, bytes(CHUNK, i as u8)))
        .collect();
    let (archive, reader) = open(authored_archive(&files, true));
    for (i, name) in names.iter().enumerate() {
        let got = read(&archive, record(&archive, name), 1, 4);
        assert!(got == bytes(CHUNK, i as u8)[1..5], "{name}");
        // The first file is used all along, so it stays.
        read(&archive, record(&archive, "f0"), 9, 4);
    }
    assert_eq!(
        archive.chunks.kept(),
        (KEPT_CHUNKS, KEPT_CHUNKS * CHUNK),
        "chunks kept, and their bytes"
    );
    reader.reset();
    read(&archive, record(&archive, "f0"), 9, 4);
    assert_eq!(reader.calls(), 0, "the chunk in use was dropped");
    read(&archive, record(&archive, "f1"), 9, 4);
    assert!(reader.calls() > 0, "an unused chunk was kept");
}

#[test]
fn mounted_archives_share_the_chunks_and_keep_them_apart() {
    let dir = TempDir::new();
    // Two archives of one layout: their records have the same offsets and sizes.
    let (one, two) = (bytes(1000, 1), bytes(1000, 2));
    write_file(
        dir.join("a.ufo"),
        authored_archive(&[ArchiveFile::new("one", &one)], true),
    );
    write_file(
        dir.join("b.ufo"),
        authored_archive(&[ArchiveFile::new("two", &two)], true),
    );
    let mut files = GameFiles::new(dir.path());
    files.mount();
    for _ in 0..2 {
        for (name, data) in [(&b"one"[..], &one), (b"two", &two)] {
            let handle = files.open(name).unwrap();
            assert!(files.read(handle, 7) == ReadOutcome::Bytes(data[..7].to_vec()));
            files.close(handle);
        }
    }
    // The one cache of the namespace has both.
    assert_eq!(files.chunks.kept().0, 2);
}
