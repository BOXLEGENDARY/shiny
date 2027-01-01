use super::{ReadResult, reader::Reader};

pub(crate) fn parse_list<'a, T>(
    reader: &mut Reader<'a>,
    parser: impl FnMut(&mut Reader<'a>) -> ReadResult<T>,
) -> ReadResult<Vec<T>> {
    reader.read_list(parser)
}

pub(crate) fn parse_list_len<'a, T>(
    reader: &mut Reader<'a>,
    parser: impl FnMut(&mut Reader<'a>) -> ReadResult<T>,
    length: usize,
) -> ReadResult<Vec<T>> {
    reader.read_vec(length, parser)
}
