use super::{ReadResult, reader::Reader};
use super::chunk::Chunk;

pub const BYTECODE_VERSION_MIN: u8 = 3;
pub const BYTECODE_VERSION_MAX: u8 = 14;
pub const BYTECODE_VERSION_TARGET: u8 = 14;

#[derive(Debug)]
pub enum Bytecode {
    Error(String),
    Chunk(Chunk),
}

impl Bytecode {
    pub(crate) fn parse(reader: &mut Reader<'_>, encode_key: u8) -> ReadResult<Bytecode> {
        let version = reader.read_u8()?;
        match version {
            0 => {
                let message = String::from_utf8_lossy(reader.read_bytes(reader.remaining())?).into_owned();
                Ok(Bytecode::Error(message))
            }
            BYTECODE_VERSION_MIN..=BYTECODE_VERSION_MAX => {
                Ok(Bytecode::Chunk(Chunk::parse(reader, encode_key, version)?))
            }
            _ => Ok(Bytecode::Error(format!(
                "unsupported Luau bytecode version {version}; supported versions are {BYTECODE_VERSION_MIN}..={BYTECODE_VERSION_MAX}"
            ))),
        }
    }
}
