use super::{list::parse_list, ReadResult, reader::Reader};

const CONSTANT_NIL: u8 = 0;
const CONSTANT_BOOLEAN: u8 = 1;
const CONSTANT_NUMBER: u8 = 2;
const CONSTANT_STRING: u8 = 3;
const CONSTANT_IMPORT: u8 = 4;
const CONSTANT_TABLE: u8 = 5;
const CONSTANT_CLOSURE: u8 = 6;
const CONSTANT_VECTOR: u8 = 7;
const CONSTANT_TABLE_WITH_CONSTANTS: u8 = 8;
const CONSTANT_INTEGER: u8 = 9;
const CONSTANT_CLASS_SHAPE: u8 = 10;
const CONSTANT_VECTORD: u8 = 11;

#[derive(Debug)]
pub struct ClassShape {
    pub class_name: usize,
    pub private_instance_props: u8,
    pub private_static_props: u8,
    pub properties: Vec<usize>,
    pub methods: Vec<usize>,
}

#[derive(Debug)]
pub enum Constant {
    Nil,
    Boolean(bool),
    Number(f64),
    String(usize),
    Import(usize),
    Table(Vec<usize>),
    Closure(usize),
    Vector(f32, f32, f32, f32),
    TableWithConstants(Vec<(usize, i32)>),
    Integer(i64),
    ClassShape(ClassShape),
    VectorD(f64, f64, f64, f64),
}

fn parse_class_shape(reader: &mut Reader<'_>) -> ReadResult<ClassShape> {
    let class_name = reader.read_leb128_usize()?;
    let private_instance_props = reader.read_u8()?;
    let private_static_props = reader.read_u8()?;
    // Serialized counts include private members, whose names are not in the stream.
    let property_count = reader.read_leb128_usize()?
        .checked_sub(private_instance_props as usize)
        .ok_or_else(|| reader.error("class shape private property count exceeds total"))?;
    let method_count = reader.read_leb128_usize()?
        .checked_sub(private_static_props as usize)
        .ok_or_else(|| reader.error("class shape private method count exceeds total"))?;
    let properties = reader.read_vec(property_count, |r| r.read_leb128_usize())?;
    let methods = reader.read_vec(method_count, |r| r.read_leb128_usize())?;
    Ok(ClassShape { class_name, private_instance_props, private_static_props, properties, methods })
}

impl Constant {
    pub(crate) fn parse(reader: &mut Reader<'_>) -> ReadResult<Self> {
        let tag = reader.read_u8()?;
        match tag {
            CONSTANT_NIL => Ok(Constant::Nil),
            CONSTANT_BOOLEAN => Ok(Constant::Boolean(reader.read_u8()? != 0)),
            CONSTANT_NUMBER => Ok(Constant::Number(reader.read_f64()?)),
            CONSTANT_STRING => Ok(Constant::String(reader.read_leb128_usize()?)),
            CONSTANT_IMPORT => Ok(Constant::Import(reader.read_u32()? as usize)),
            CONSTANT_TABLE => Ok(Constant::Table(parse_list(reader, |r| r.read_leb128_usize())?)),
            CONSTANT_CLOSURE => Ok(Constant::Closure(reader.read_leb128_usize()?)),
            CONSTANT_VECTOR => Ok(Constant::Vector(
                reader.read_f32()?, reader.read_f32()?, reader.read_f32()?, reader.read_f32()?,
            )),
            CONSTANT_TABLE_WITH_CONSTANTS => {
                let count = reader.read_leb128_usize()?;
                let entries = reader.read_vec(count, |r| Ok((r.read_leb128_usize()?, r.read_i32()?)))?;
                Ok(Constant::TableWithConstants(entries))
            }
            CONSTANT_INTEGER => {
                let sign_flag = reader.read_u8()?;
                let magnitude = reader.read_leb128_u64()?;
                let value = if sign_flag != 0 {
                    (!magnitude).wrapping_add(1) as i64
                } else {
                    magnitude as i64
                };
                Ok(Constant::Integer(value))
            }
            CONSTANT_CLASS_SHAPE => Ok(Constant::ClassShape(parse_class_shape(reader)?)),
            CONSTANT_VECTORD => Ok(Constant::VectorD(
                reader.read_f64()?, reader.read_f64()?, reader.read_f64()?, reader.read_f64()?,
            )),
            _ => Err(reader.error("unknown constant type tag")),
        }
    }
}
