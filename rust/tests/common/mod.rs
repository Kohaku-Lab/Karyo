//! Plain words as contents, for tests.
#![allow(dead_code)]

pub mod course;

use karyo::creature::core::Texts;
use karyo::creature::vocab::{Content, Packer, Reader};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Text(pub String);

impl Content for Text {
    /// What begins with a star stands by itself.
    fn append(&mut self, more: Self) -> Result<(), Self> {
        if self.0.starts_with('*') || more.0.starts_with('*') {
            return Err(more);
        }
        self.0 += &more.0;
        Ok(())
    }

    fn headed(&self, head: &str) -> Self {
        Text(format!("{head} {}", self.0))
    }

    fn pack(&self, to: &mut Vec<u8>) {
        Packer(to).str(&self.0);
    }

    fn unpack(from: &[u8]) -> Option<Self> {
        Reader(from).str().map(text)
    }
}

pub fn text(said: &str) -> Text {
    Text(said.to_string())
}

pub fn words() -> Texts<Text> {
    Texts {
        background_text: text("goes on"),
        stopped_text: text("stopped"),
        halfway_text: text("halfway"),
        lost_text: text("cut off"),
    }
}

/// Numbers that are the same for the same seed.
pub struct Dice(u64);

impl Dice {
    pub fn new(seed: u64) -> Self {
        Dice(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1)
    }

    pub fn roll(&mut self, sides: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % sides
    }

    pub fn one_in(&mut self, sides: u64) -> bool {
        self.roll(sides) == 0
    }

    pub fn of<T: Copy>(&mut self, all: &[T]) -> T {
        all[self.roll(all.len() as u64) as usize]
    }
}
