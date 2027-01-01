use std::fmt;

use crate::{
    formatter::Formatter, type_system::Infer, LocalRw, Reduce, SideEffects, Traverse, Type,
    TypeSystem,
};

#[derive(Debug, Clone, PartialEq, PartialOrd)]
pub enum Literal {
    Nil,
    Boolean(bool),
    Number(f64),
    Integer(i64),
    String(Vec<u8>),
    Vector(f32, f32, f32),
    VectorD(f64, f64, f64),
}

impl Literal {
    pub fn into_string(self) -> Option<Vec<u8>> { if let Self::String(v) = self { Some(v) } else { None } }
}

impl From<bool> for Literal { fn from(value: bool) -> Self { Self::Boolean(value) } }
impl From<f64> for Literal { fn from(value: f64) -> Self { Self::Number(value) } }
impl From<i64> for Literal { fn from(value: i64) -> Self { Self::Integer(value) } }
impl From<Vec<u8>> for Literal { fn from(value: Vec<u8>) -> Self { Self::String(value) } }
impl From<(f32, f32, f32)> for Literal { fn from((x, y, z): (f32, f32, f32)) -> Self { Self::Vector(x, y, z) } }
impl From<(f64, f64, f64)> for Literal { fn from((x, y, z): (f64, f64, f64)) -> Self { Self::VectorD(x, y, z) } }

impl Reduce for Literal {
    fn reduce(self) -> crate::RValue {
        self.into()
    }

    fn reduce_condition(self) -> crate::RValue {
        Literal::Boolean(match self {
            Literal::Boolean(false) | Literal::Nil => false,
            Literal::Boolean(true)
            | Literal::Number(_)
            | Literal::Integer(_)
            | Literal::String(_)
            | Literal::Vector(..)
            | Literal::VectorD(..) => true,
        })
        .into()
    }
}

impl Infer for Literal {
    fn infer<'a: 'b, 'b>(&'a mut self, _: &mut TypeSystem<'b>) -> Type {
        match self {
            Literal::Nil => Type::Nil,
            Literal::Boolean(_) => Type::Boolean,
            Literal::Number(_) => Type::Number,
            Literal::Integer(_) => Type::Number,
            Literal::String(_) => Type::String,
            Literal::Vector(..) | Literal::VectorD(..) => Type::Vector,
        }
    }
}

impl From<&str> for Literal {
    fn from(value: &str) -> Self {
        Self::String(value.into())
    }
}

impl LocalRw for Literal {}

impl SideEffects for Literal {}

impl Traverse for Literal {}

impl fmt::Display for Literal {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Literal::Nil => write!(f, "nil"),
            Literal::Boolean(value) => write!(f, "{}", value),
            &Literal::Number(value) => {
                debug_assert!(value.is_finite());
                let printed = value.to_string();
                write!(f, "{}", printed.strip_suffix(".0").unwrap_or(&printed))
            }
            &Literal::Integer(value) => write!(f, "{}", value),
            Literal::String(value) => {
                write!(
                    f,
                    "\"{}\"",
                    Formatter::<fmt::Formatter>::escape_string(value)
                )
            }
            Literal::Vector(x, y, z) => write!(f, "Vector3.new({}, {}, {})", x, y, z),
            Literal::VectorD(x, y, z) => write!(f, "Vector3.new({}, {}, {})", x, y, z),
        }
    }
}
