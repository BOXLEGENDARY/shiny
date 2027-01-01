mod reader;
pub mod bytecode;
pub mod chunk;
pub mod constant;
pub mod function;
mod list;

use reader::Reader;

pub(crate) use reader::{ReadError, ReadResult};

fn parse_string(reader: &mut Reader<'_>) -> ReadResult<Vec<u8>> {
    let length = reader.read_leb128_usize()?;
    Ok(reader.read_bytes(length)?.to_vec())
}

pub fn deserialize(bytecode: &[u8], encode_key: u8) -> Result<bytecode::Bytecode, String> {
    let mut reader = Reader::new(bytecode);
    bytecode::Bytecode::parse(&mut reader, encode_key).map_err(|err| err.to_string())
}
