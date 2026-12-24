//! Words that nobody can guess.

use std::{
    fs::File,
    io::{self, Read},
};

pub fn new() -> io::Result<String> {
    /// Easy to read and type.
    const LETTERS: &[u8; 32] = b"abcdefghijkmnpqrstuvwxyz23456789";
    let mut bytes = [0; 16];
    File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    let letters = bytes.iter().map(|byte| LETTERS[usize::from(byte % 32)]);
    Ok(letters.map(char::from).collect())
}
