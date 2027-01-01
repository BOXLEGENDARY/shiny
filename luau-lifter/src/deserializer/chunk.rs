use super::{function::Function, list::parse_list, parse_string, ReadResult, reader::Reader};

#[derive(Debug)]
pub struct Chunk {
    pub string_table: Vec<Vec<u8>>,
    pub functions: Vec<Function>,
    pub main: usize,
}

fn skip_userdata_type_map(reader: &mut Reader<'_>) -> ReadResult<()> {
    loop {
        let type_id = reader.read_u8()?;
        if type_id == 0 {
            return Ok(());
        }
        let _type_name = reader.read_leb128_usize()?;
    }
}

fn parse_functions(reader: &mut Reader<'_>, encode_key: u8, version: u8) -> ReadResult<Vec<Function>> {
    let count = reader.read_leb128_usize()?;
    reader.read_vec(count, |reader| {
        if version >= 12 {
            let proto_size = reader.read_leb128_usize()?;
            let mut proto = reader.read_subreader(proto_size)?;
            let function = Function::parse(&mut proto, encode_key, version)?;
            if !proto.is_empty() {
                return Err(proto.error("unexpected trailing data in function prototype"));
            }
            Ok(function)
        } else {
            Function::parse(reader, encode_key, version)
        }
    })
}

impl Chunk {
    pub(crate) fn parse(reader: &mut Reader<'_>, encode_key: u8, version: u8) -> ReadResult<Self> {
        let types_version = if version >= 4 { reader.read_u8()? } else { 0 };
        if types_version > 3 {
            return Err(reader.error("unsupported type information version"));
        }

        let string_table = parse_list(reader, parse_string)?;
        if types_version == 3 {
            skip_userdata_type_map(reader)?;
        }

        let functions = parse_functions(reader, encode_key, version)?;
        let main = reader.read_leb128_usize()?;
        if main >= functions.len() {
            return Err(reader.error("main function index is out of range"));
        }

        Ok(Self { string_table, functions, main })
    }
}
