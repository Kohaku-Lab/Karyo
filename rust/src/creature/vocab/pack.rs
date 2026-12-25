//! MessagePack, as far as rows and doors need it: everything but its kinds of its own. Numbers
//! and lengths are written in the shortest form, so one value has one row of bytes.

/// Writes values, one behind the other.
pub struct Packer<'a>(pub &'a mut Vec<u8>);

impl Packer<'_> {
    pub fn nil(&mut self) {
        self.0.push(0xc0);
    }

    pub fn bool(&mut self, value: bool) {
        self.0.push(0xc2 + value as u8);
    }

    pub fn uint(&mut self, value: u64) {
        let bytes = value.to_be_bytes();
        match value {
            0..=0x7f => self.0.push(value as u8),
            0x80..=0xff => self.0.extend([0xcc, value as u8]),
            0x100..=0xffff => self.mark(0xcd, &bytes[6..]),
            0x1_0000..=0xffff_ffff => self.mark(0xce, &bytes[4..]),
            _ => self.mark(0xcf, &bytes),
        }
    }

    pub fn int(&mut self, value: i64) {
        let bytes = value.to_be_bytes();
        match value {
            0.. => self.uint(value as u64),
            -0x20..0 => self.0.push(value as u8),
            -0x80..-0x20 => self.mark(0xd0, &bytes[7..]),
            -0x8000..-0x80 => self.mark(0xd1, &bytes[6..]),
            -0x8000_0000..-0x8000 => self.mark(0xd2, &bytes[4..]),
            _ => self.mark(0xd3, &bytes),
        }
    }

    pub fn float(&mut self, value: f64) {
        self.mark(0xcb, &value.to_be_bytes());
    }

    pub fn str(&mut self, value: &str) {
        self.head(value.len(), Some((0xa0, 32)), Some(0xd9), 0xda);
        self.0.extend(value.as_bytes());
    }

    pub fn bin(&mut self, value: &[u8]) {
        self.head(value.len(), None, Some(0xc4), 0xc5);
        self.0.extend(value);
    }

    /// `count` values follow.
    pub fn list(&mut self, count: usize) {
        self.head(count, Some((0x90, 16)), None, 0xdc);
    }

    /// `count` pairs of values follow.
    pub fn map(&mut self, count: usize) {
        self.head(count, Some((0x80, 16)), None, 0xde);
    }

    fn mark(&mut self, mark: u8, bytes: &[u8]) {
        self.0.push(mark);
        self.0.extend(bytes);
    }

    /// A length in the shortest form. The mark for four bytes follows that for two.
    fn head(&mut self, length: usize, tiny: Option<(u8, usize)>, one: Option<u8>, two: u8) {
        match (tiny, one) {
            (Some((mark, below)), _) if length < below => self.0.push(mark + length as u8),
            (_, Some(mark)) if length < 0x100 => self.0.extend([mark, length as u8]),
            _ if length < 0x1_0000 => {
                self.0.push(two);
                self.0.extend((length as u16).to_be_bytes());
            }
            _ => {
                self.0.push(two + 1);
                self.0.extend((length as u32).to_be_bytes());
            }
        }
    }
}

/// The next value, or the beginning of it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Value<'a> {
    Nil,
    Bool(bool),
    Uint(u64),
    Int(i64),
    Float(f64),
    Str(&'a str),
    Bin(&'a [u8]),
    /// So many values follow.
    List(usize),
    /// So many pairs of values follow.
    Map(usize),
}

/// Reads values, one behind the other. None: what is there is something else.
#[derive(Clone, Copy)]
pub struct Reader<'a>(pub &'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Option<&'a [u8]> {
        let (taken, rest) = self.0.split_at_checked(count)?;
        self.0 = rest;
        Some(taken)
    }

    fn number(&mut self, bytes: usize) -> Option<u64> {
        Some(
            self.take(bytes)?
                .iter()
                .fold(0, |sum, byte| sum << 8 | *byte as u64),
        )
    }

    /// A length of 1, 2 or 4 bytes, by the distance of the mark from the first of its kind.
    fn length(&mut self, step: u8) -> Option<usize> {
        self.number(1 << step).map(|length| length as usize)
    }

    fn text(&mut self, length: usize) -> Option<Value<'a>> {
        Some(Value::Str(std::str::from_utf8(self.take(length)?).ok()?))
    }

    /// The next value; of a list or a map its beginning.
    pub fn any(&mut self) -> Option<Value<'a>> {
        let mark = self.number(1)? as u8;
        Some(match mark {
            0..=0x7f => Value::Uint(mark as u64),
            0x80..=0x8f => Value::Map((mark & 0x0f) as usize),
            0x90..=0x9f => Value::List((mark & 0x0f) as usize),
            0xa0..=0xbf => return self.text((mark & 0x1f) as usize),
            0xc0 => Value::Nil,
            0xc2 | 0xc3 => Value::Bool(mark == 0xc3),
            0xc4..=0xc6 => {
                let length = self.length(mark - 0xc4)?;
                Value::Bin(self.take(length)?)
            }
            0xca => Value::Float(f32::from_bits(self.number(4)? as u32) as f64),
            0xcb => Value::Float(f64::from_bits(self.number(8)?)),
            0xcc..=0xcf => Value::Uint(self.number(1 << (mark - 0xcc))?),
            0xd0..=0xd3 => {
                // The sign is the first bit of what is there.
                let bytes = 1 << (mark - 0xd0);
                let free = 64 - 8 * bytes;
                Value::Int(((self.number(bytes as usize)? << free) as i64) >> free)
            }
            0xd9..=0xdb => {
                let length = self.length(mark - 0xd9)?;
                return self.text(length);
            }
            0xdc | 0xdd => Value::List(self.length(mark - 0xdb)?),
            0xde | 0xdf => Value::Map(self.length(mark - 0xdd)?),
            0xe0..=0xff => Value::Int(mark as i8 as i64),
            // Kinds of its own, which no row has.
            0xc1 | 0xc7..=0xc9 | 0xd4..=0xd8 => return None,
        })
    }

    /// A counting number, in whatever form its writer has given it.
    pub fn uint(&mut self) -> Option<u64> {
        /// From here on a float does not tell one number from the next.
        const INEXACT: f64 = (1u64 << 53) as f64;
        match self.any()? {
            Value::Uint(value) => Some(value),
            Value::Int(value) => value.try_into().ok(),
            Value::Float(value) if (0.0..INEXACT).contains(&value) && value.fract() == 0.0 => {
                Some(value as u64)
            }
            _ => None,
        }
    }

    pub fn bool(&mut self) -> Option<bool> {
        if let Value::Bool(value) = self.any()? {
            Some(value)
        } else {
            None
        }
    }

    pub fn str(&mut self) -> Option<&'a str> {
        if let Value::Str(value) = self.any()? {
            Some(value)
        } else {
            None
        }
    }

    pub fn list(&mut self) -> Option<usize> {
        if let Value::List(count) = self.any()? {
            Some(count)
        } else {
            None
        }
    }

    pub fn map(&mut self) -> Option<usize> {
        if let Value::Map(count) = self.any()? {
            Some(count)
        } else {
            None
        }
    }

    /// The bytes of the next value, whatever it is.
    pub fn value(&mut self) -> Option<&'a [u8]> {
        let begins = self.0;
        let mut left = 1u64;
        while left > 0 {
            left = left - 1
                + match self.any()? {
                    Value::List(count) => count as u64,
                    Value::Map(count) => 2 * count as u64,
                    _ => 0,
                };
        }
        Some(&begins[..begins.len() - self.0.len()])
    }
}
