use super::{constant::Constant, list::parse_list_len, ReadResult, reader::Reader};
use crate::{instruction::*, op_code::OpCode};

#[derive(Debug)]
pub struct Function {
    pub max_stack_size: u8,
    pub num_parameters: u8,
    pub num_upvalues: u8,
    pub is_vararg: bool,
    pub instructions: Vec<Instruction>,
    pub constants: Vec<Constant>,
    pub functions: Vec<usize>,
    pub line_defined: usize,
    pub function_name: usize,
    pub line_gap_log2: Option<u8>,
    pub line_info_delta: Option<Vec<u8>>,
    pub abs_line_info_delta: Option<Vec<u32>>,
}

impl Function {
    fn parse_instructions(words: &[u32], encode_key: u8, offset: usize) -> Result<Vec<Instruction>, super::ReadError> {
        let mut instructions = Vec::with_capacity(words.len());
        let mut pc = 0usize;
        while pc < words.len() {
            let instruction = Instruction::parse(words[pc], encode_key)
                .map_err(|_| super::ReadError::new(offset + pc * 4, "unknown Luau opcode"))?;
            let opcode = match instruction {
                Instruction::BC { op_code, .. } | Instruction::AD { op_code, .. } | Instruction::E { op_code, .. } => op_code,
            };
            let has_aux = matches!(
                opcode,
                OpCode::LOP_GETGLOBAL | OpCode::LOP_SETGLOBAL | OpCode::LOP_GETIMPORT
                    | OpCode::LOP_GETTABLEKS | OpCode::LOP_SETTABLEKS | OpCode::LOP_NAMECALL
                    | OpCode::LOP_JUMPIFEQ | OpCode::LOP_JUMPIFLE | OpCode::LOP_JUMPIFLT
                    | OpCode::LOP_JUMPIFNOTEQ | OpCode::LOP_JUMPIFNOTLE | OpCode::LOP_JUMPIFNOTLT
                    | OpCode::LOP_NEWTABLE | OpCode::LOP_SETLIST | OpCode::LOP_FORGLOOP
                    | OpCode::LOP_LOADKX | OpCode::LOP_FASTCALL2 | OpCode::LOP_FASTCALL2K
                    | OpCode::LOP_FASTCALL3 | OpCode::LOP_JUMPXEQKNIL | OpCode::LOP_JUMPXEQKB
                    | OpCode::LOP_JUMPXEQKN | OpCode::LOP_JUMPXEQKS | OpCode::LOP_GETUDATAKS
                    | OpCode::LOP_SETUDATAKS | OpCode::LOP_NAMECALLUDATA | OpCode::LOP_NEWCLASSMEMBER
                    | OpCode::LOP_CALLFB | OpCode::LOP_CMPPROTO
            );
            if has_aux {
                let aux = *words.get(pc + 1).ok_or_else(|| super::ReadError::new(offset + pc * 4, "missing auxiliary instruction word"))?;
                pc += 2;
                match instruction {
                    Instruction::BC { op_code, a, b, c, .. } => instructions.push(Instruction::BC { op_code, a, b, c, aux }),
                    Instruction::AD { op_code, a, d, .. } => instructions.push(Instruction::AD { op_code, a, d, aux }),
                    Instruction::E { .. } => return Err(super::ReadError::new(offset + pc * 4, "auxiliary word attached to E-format opcode")),
                }
                // Keep word offsets stable because jump offsets are measured in words.
                instructions.push(Instruction::BC { op_code: OpCode::LOP_NOP, a: 0, b: 0, c: 0, aux: 0 });
            } else {
                instructions.push(instruction);
                pc += 1;
            }
        }
        Ok(instructions)
    }

    fn skip_feedback_slots(reader: &mut Reader<'_>) -> ReadResult<()> {
        let count = reader.read_leb128_usize()?;
        for _ in 0..count {
            let kind = reader.read_u8()?;
            if kind > 1 {
                return Err(reader.error("invalid feedback slot kind"));
            }
            let _payload = reader.read_leb128_usize()?;
        }
        Ok(())
    }

    pub(crate) fn parse(reader: &mut Reader<'_>, encode_key: u8, version: u8) -> ReadResult<Self> {
        let max_stack_size = reader.read_u8()?;
        let num_parameters = reader.read_u8()?;
        let num_upvalues = reader.read_u8()?;
        let is_vararg = reader.read_u8()? != 0;
        let flags = if version >= 4 {
            let flags = reader.read_u8()?;
            let type_info_size = reader.read_leb128_usize()?;
            reader.skip(type_info_size)?;
            flags
        } else { 0 };

        let instruction_offset = reader.offset();
        let words = reader.read_list(|r| r.read_u32())?;
        let instructions = Self::parse_instructions(&words, encode_key, instruction_offset)?;
        let constants = reader.read_list(Constant::parse)?;
        let functions = reader.read_list(|r| r.read_leb128_usize())?;
        let line_defined = reader.read_leb128_usize()?;
        let function_name = reader.read_leb128_usize()?;
        let has_line_info = reader.read_u8()? != 0;
        let line_gap_log2 = if has_line_info { Some(reader.read_u8()?) } else { None };
        let line_info_delta = if has_line_info {
            Some(parse_list_len(reader, |r| r.read_u8(), words.len())?)
        } else { None };
        let abs_line_info_delta = if has_line_info {
            let count = if words.is_empty() { 0 } else {
                let shift = line_gap_log2.expect("present with line info");
                if shift >= usize::BITS as u8 { return Err(reader.error("line info gap shift is too large")); }
                ((words.len() - 1) >> shift) + 1
            };
            Some(parse_list_len(reader, |r| r.read_u32(), count)?)
        } else { None };

        let has_debug_info = reader.read_u8()? != 0;
        if has_debug_info {
            let local_count = reader.read_leb128_usize()?;
            for _ in 0..local_count {
                let _name_index = reader.read_leb128_usize()?;
                let _start_pc = reader.read_leb128_usize()?;
                let _end_pc = reader.read_leb128_usize()?;
                let _register = reader.read_u8()?;
            }
            let upvalue_count = reader.read_leb128_usize()?;
            for _ in 0..upvalue_count { let _name_index = reader.read_leb128_usize()?; }
        }

        if version >= 11 { Self::skip_feedback_slots(reader)?; }
        if version >= 12 && flags & (1 << 3) != 0 { let _inlining_cost = reader.read_leb128_u64()?; }

        Ok(Self {
            max_stack_size, num_parameters, num_upvalues, is_vararg,
            instructions, constants, functions, line_defined, function_name,
            line_gap_log2, line_info_delta, abs_line_info_delta,
        })
    }
}
