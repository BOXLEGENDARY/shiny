//! Small, allocation-conscious binary reader for Shiny's Luau bytecode format.
//!
//! This replaces the generic parser-combinator dependency for the binary format
//! we actually consume. All reads are bounds checked and errors carry an offset.
use std::fmt;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ReadError {
    pub offset: usize,
    pub message: &'static str,
}

impl ReadError {
    pub(crate) fn new(offset: usize, message: &'static str) -> Self {
        Self { offset, message }
    }
}

impl fmt::Display for ReadError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} at byte offset {}", self.message, self.offset)
    }
}

impl std::error::Error for ReadError {}

pub(crate) type ReadResult<T> = Result<T, ReadError>;

pub(crate) struct Reader<'a> {
    bytes: &'a [u8],
    offset: usize,
}

impl<'a> Reader<'a> {
    pub(crate) fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, offset: 0 }
    }

    pub(crate) fn offset(&self) -> usize {
        self.offset
    }

    pub(crate) fn remaining(&self) -> usize {
        self.bytes.len().saturating_sub(self.offset)
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.remaining() == 0
    }

    pub(crate) fn error(&self, message: &'static str) -> ReadError {
        ReadError::new(self.offset, message)
    }

    pub(crate) fn read_u8(&mut self) -> ReadResult<u8> {
        let value = *self.bytes.get(self.offset).ok_or_else(|| self.error("unexpected end of bytecode"))?;
        self.offset += 1;
        Ok(value)
    }

    pub(crate) fn read_bytes(&mut self, length: usize) -> ReadResult<&'a [u8]> {
        let end = self.offset.checked_add(length).ok_or_else(|| self.error("byte range overflow"))?;
        let value = self.bytes.get(self.offset..end).ok_or_else(|| self.error("truncated byte sequence"))?;
        self.offset = end;
        Ok(value)
    }

    pub(crate) fn read_subreader(&mut self, length: usize) -> ReadResult<Reader<'a>> {
        Ok(Reader::new(self.read_bytes(length)?))
    }

    pub(crate) fn skip(&mut self, length: usize) -> ReadResult<()> {
        self.read_bytes(length).map(|_| ())
    }

    pub(crate) fn read_u32(&mut self) -> ReadResult<u32> {
        let bytes: [u8; 4] = self.read_bytes(4)?.try_into().expect("fixed-width slice");
        Ok(u32::from_le_bytes(bytes))
    }

    pub(crate) fn read_i32(&mut self) -> ReadResult<i32> {
        let bytes: [u8; 4] = self.read_bytes(4)?.try_into().expect("fixed-width slice");
        Ok(i32::from_le_bytes(bytes))
    }

    pub(crate) fn read_f32(&mut self) -> ReadResult<f32> {
        let bytes: [u8; 4] = self.read_bytes(4)?.try_into().expect("fixed-width slice");
        Ok(f32::from_le_bytes(bytes))
    }

    pub(crate) fn read_f64(&mut self) -> ReadResult<f64> {
        let bytes: [u8; 8] = self.read_bytes(8)?.try_into().expect("fixed-width slice");
        Ok(f64::from_le_bytes(bytes))
    }

    /// Read an unsigned LEB128 integer, rejecting overflow and unterminated values.
    pub(crate) fn read_leb128_u64(&mut self) -> ReadResult<u64> {
        let start = self.offset;
        let mut value = 0u64;
        for shift in (0..=63).step_by(7) {
            let byte = self.read_u8()?;
            if shift == 63 && (byte & 0xfe) != 0 {
                return Err(ReadError::new(start, "LEB128 integer overflow"));
            }
            value |= ((byte & 0x7f) as u64) << shift;
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(ReadError::new(start, "LEB128 integer overflow"))
    }

    pub(crate) fn read_leb128_usize(&mut self) -> ReadResult<usize> {
        usize::try_from(self.read_leb128_u64()?)
            .map_err(|_| self.error("LEB128 value does not fit in usize"))
    }

    pub(crate) fn read_vec<T>(
        &mut self,
        count: usize,
        mut parse: impl FnMut(&mut Reader<'a>) -> ReadResult<T>,
    ) -> ReadResult<Vec<T>> {
        // A hard upper bound prevents malformed lengths from causing excessive
        // allocation before the byte stream is validated.
        const MAX_DECODED_ITEMS: usize = 16 * 1024 * 1024;
        if count > MAX_DECODED_ITEMS {
            return Err(self.error("decoded item count exceeds safety limit"));
        }
        let mut items = Vec::new();
        items.try_reserve(count).map_err(|_| self.error("unable to reserve decoded items"))?;
        for _ in 0..count {
            items.push(parse(self)?);
        }
        Ok(items)
    }

    pub(crate) fn read_list<T>(
        &mut self,
        parse: impl FnMut(&mut Reader<'a>) -> ReadResult<T>,
    ) -> ReadResult<Vec<T>> {
        let count = self.read_leb128_usize()?;
        self.read_vec(count, parse)
    }
}


#[cfg(test)]
mod tests {
    use super::Reader;

    #[test]
    fn reads_little_endian_primitives() {
        let bytes = [0x78, 0x56, 0x34, 0x12];
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_u32().unwrap(), 0x1234_5678);
        assert!(reader.is_empty());
    }

    #[test]
    fn reads_leb128_boundaries() {
        let bytes = [0x00, 0x7f, 0x80, 0x01, 0xff, 0xff, 0xff, 0xff, 0x0f];
        let mut reader = Reader::new(&bytes);
        assert_eq!(reader.read_leb128_u64().unwrap(), 0);
        assert_eq!(reader.read_leb128_u64().unwrap(), 127);
        assert_eq!(reader.read_leb128_u64().unwrap(), 128);
        assert_eq!(reader.read_leb128_u64().unwrap(), u32::MAX as u64);
    }

    #[test]
    fn rejects_truncated_and_overflowing_values() {
        let mut truncated = Reader::new(&[0x80]);
        assert!(truncated.read_leb128_u64().is_err());

        let mut overflow = Reader::new(&[0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff, 0x02]);
        assert!(overflow.read_leb128_u64().is_err());
    }

    #[test]
    fn rejects_out_of_bounds_slices() {
        let mut reader = Reader::new(&[1, 2, 3]);
        assert!(reader.read_bytes(4).is_err());
        assert_eq!(reader.offset(), 0);
    }
}
