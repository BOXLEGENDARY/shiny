#![feature(deref_patterns)]

use formatter::Formatter;

use std::{
    fmt,
    ops::{Deref, DerefMut},
};

mod assign;
mod binary;
mod r#break;
mod call;
mod close;
mod closure;
mod r#continue;
mod r#for;
pub mod formatter;
mod global;
mod goto;
mod r#if;
mod index;
mod literal;
mod local;
//mod name_gen;
pub mod local_declarations;
pub mod name_locals;
mod repeat;
pub mod replace_locals;
mod r#return;
mod set_list;
mod side_effects;
mod table;
mod traverse;
pub mod type_system;
mod unary;
mod vararg;
mod r#while;

pub use assign::*;
pub use binary::*;
pub use call::*;
pub use close::*;
pub use closure::*;
pub use global::*;
pub use goto::*;
pub use index::*;
pub use literal::*;
pub use local::*;
pub use r#break::*;
pub use r#continue::*;
pub use r#for::*;
pub use r#if::*;
pub use r#return::*;
pub use r#while::*;
pub use repeat::*;
pub use set_list::*;
pub use side_effects::*;
pub use table::*;
pub use traverse::*;
use type_system::{Type, TypeSystem};
pub use unary::*;
pub use vararg::*;

pub trait Reduce {
    fn reduce(self) -> RValue;
    fn reduce_condition(self) -> RValue;
}

#[derive(Debug, Clone, PartialEq)]
pub enum Select {
    VarArg(VarArg),
    Call(Call),
    MethodCall(MethodCall),
}

impl fmt::Display for Select {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            Select::VarArg(var_arg) => write!(f, "{}", var_arg),
            Select::Call(call) => write!(f, "{}", call),
            Select::MethodCall(method_call) => write!(f, "{}", method_call),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum RValue {
    Local(RcLocal),
    Global(Global),
    Call(Call),
    MethodCall(MethodCall),
    VarArg(VarArg),
    Table(Table),
    Literal(Literal),
    Index(Index),
    Unary(Unary),
    Binary(Binary),
    Closure(Closure),
    Select(Select),
}

impl type_system::Infer for RValue {
    fn infer<'a: 'b, 'b>(&'a mut self, system: &mut TypeSystem<'b>) -> Type {
        match self {
            RValue::Local(local) => local.infer(system),
            RValue::Global(_) => Type::Any,
            RValue::Call(_) => Type::Any,
            //RValue::Table(table) => table.infer(system),
            RValue::Literal(literal) => literal.infer(system),
            RValue::Index(_) => Type::Any,
            RValue::Unary(_) => Type::Any,
            RValue::Binary(_) => Type::Any,
            RValue::Closure(closure) => closure.infer(system),
            _ => Type::VarArg,
        }
    }
}

impl<'a: 'b, 'b> Reduce for RValue {
    fn reduce(self) -> RValue {
        match self {
            Self::Unary(unary) => unary.reduce(),
            Self::Binary(binary) => binary.reduce(),
            Self::Literal(literal) => literal.reduce(),
            Self::Table(table) => table.reduce(),
            Self::Closure(closure) => closure.reduce(),
            other => other,
        }
    }

    fn reduce_condition(self) -> RValue {
        match self {
            Self::Unary(unary) => unary.reduce_condition(),
            Self::Binary(binary) => binary.reduce_condition(),
            Self::Literal(literal) => literal.reduce_condition(),
            Self::Table(table) => table.reduce_condition(),
            Self::Closure(closure) => closure.reduce_condition(),
            other => other,
        }
    }
}

impl RValue {
    pub fn precedence(&self) -> usize {
        match self {
            Self::Binary(binary) => binary.precedence(),
            Self::Unary(unary) => unary.precedence(),
            RValue::Literal(Literal::Number(n)) if n.is_finite() && n.is_sign_negative() => {
                return 7;
            }
            _ => 9,
        }
    }

    pub fn into_lvalue(self) -> Option<LValue> {
        match self {
            Self::Local(local) => Some(LValue::Local(local)),
            Self::Global(global) => Some(LValue::Global(global)),
            Self::Index(index) => Some(LValue::Index(index)),
            _ => None,
        }
    }
}

impl fmt::Display for RValue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            RValue::Local(local) => write!(f, "{}", local),
            RValue::Global(global) => write!(f, "{}", global),
            RValue::Literal(literal) => write!(f, "{}", literal),
            RValue::Call(call) => write!(f, "{}", call),
            RValue::MethodCall(method_call) => write!(f, "{}", method_call),
            RValue::VarArg(var_arg) => write!(f, "{}", var_arg),
            RValue::Table(table) => write!(f, "{}", table),
            RValue::Index(index) => write!(f, "{}", index),
            RValue::Unary(unary) => write!(f, "{}", unary),
            RValue::Binary(binary) => write!(f, "{}", binary),
            RValue::Closure(closure) => write!(f, "{}", closure),
            RValue::Select(select) => write!(f, "{}", select),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum LValue {
    Local(RcLocal),
    Global(Global),
    Index(Index),
}


impl fmt::Display for LValue {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            LValue::Local(local) => write!(f, "{}", local),
            LValue::Global(global) => write!(f, "{}", global),
            LValue::Index(index) => write!(f, "{}", index),
        }
    }
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Comment {
    pub text: String,
}

impl Comment {
    pub fn new(text: String) -> Self {
        Self { text }
    }
}

impl Traverse for Comment {}

impl SideEffects for Comment {}

impl LocalRw for Comment {}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Empty(Empty),
    Call(Call),
    MethodCall(MethodCall),
    Assign(Assign),
    If(If),
    Goto(Goto),
    Label(Label),
    While(While),
    Repeat(Repeat),
    NumForInit(NumForInit),
    NumForNext(NumForNext),
    NumericFor(NumericFor),
    GenericForInit(GenericForInit),
    GenericForNext(GenericForNext),
    GenericFor(GenericFor),
    Return(Return),
    Continue(Continue),
    Break(Break),
    Close(Close),
    SetList(SetList),
    Comment(Comment),
}

#[derive(Debug, PartialEq, Eq, Clone)]
pub struct Empty {}

impl SideEffects for Empty {}

impl LocalRw for Empty {}

impl Traverse for Empty {}

impl fmt::Display for Empty {
    fn fmt(&self, _: &mut fmt::Formatter) -> fmt::Result {
        Ok(())
    }
}

impl fmt::Display for Comment {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        write!(f, "-- {}", self.text)
    }
}


// Shiny-owned enum accessors. These intentionally expose only the variants
// used by compiler passes, instead of generating a large blanket API.
impl Select {
    pub fn as_method_call(&self) -> Option<&MethodCall> { if let Self::MethodCall(v) = self { Some(v) } else { None } }
}

impl RValue {
    pub fn as_local(&self) -> Option<&RcLocal> { if let Self::Local(v) = self { Some(v) } else { None } }
    pub fn as_closure(&self) -> Option<&Closure> { if let Self::Closure(v) = self { Some(v) } else { None } }
    pub fn as_closure_mut(&mut self) -> Option<&mut Closure> { if let Self::Closure(v) = self { Some(v) } else { None } }
    pub fn as_binary(&self) -> Option<&Binary> { if let Self::Binary(v) = self { Some(v) } else { None } }
    pub fn as_index(&self) -> Option<&Index> { if let Self::Index(v) = self { Some(v) } else { None } }
    pub fn as_literal(&self) -> Option<&Literal> { if let Self::Literal(v) = self { Some(v) } else { None } }
    pub fn as_table(&self) -> Option<&Table> { if let Self::Table(v) = self { Some(v) } else { None } }
    pub fn as_table_mut(&mut self) -> Option<&mut Table> { if let Self::Table(v) = self { Some(v) } else { None } }
    pub fn as_unary(&self) -> Option<&Unary> { if let Self::Unary(v) = self { Some(v) } else { None } }
    pub fn into_local(self) -> Option<RcLocal> { if let Self::Local(v) = self { Some(v) } else { None } }
    pub fn into_index(self) -> Option<Index> { if let Self::Index(v) = self { Some(v) } else { None } }
}

impl LValue {
    pub fn as_local(&self) -> Option<&RcLocal> { if let Self::Local(v) = self { Some(v) } else { None } }
    pub fn as_local_mut(&mut self) -> Option<&mut RcLocal> { if let Self::Local(v) = self { Some(v) } else { None } }
    pub fn as_global(&self) -> Option<&Global> { if let Self::Global(v) = self { Some(v) } else { None } }
    pub fn as_index(&self) -> Option<&Index> { if let Self::Index(v) = self { Some(v) } else { None } }
    pub fn into_index(self) -> Option<Index> { if let Self::Index(v) = self { Some(v) } else { None } }
}

impl Statement {
    pub fn as_assign(&self) -> Option<&Assign> { if let Self::Assign(v) = self { Some(v) } else { None } }
    pub fn as_assign_mut(&mut self) -> Option<&mut Assign> { if let Self::Assign(v) = self { Some(v) } else { None } }
    pub fn as_comment(&self) -> Option<&Comment> { if let Self::Comment(v) = self { Some(v) } else { None } }
    pub fn as_empty(&self) -> Option<&Empty> { if let Self::Empty(v) = self { Some(v) } else { None } }
    pub fn as_generic_for_init(&self) -> Option<&GenericForInit> { if let Self::GenericForInit(v) = self { Some(v) } else { None } }
    pub fn as_generic_for_init_mut(&mut self) -> Option<&mut GenericForInit> { if let Self::GenericForInit(v) = self { Some(v) } else { None } }
    pub fn as_if(&self) -> Option<&If> { if let Self::If(v) = self { Some(v) } else { None } }
    pub fn as_if_mut(&mut self) -> Option<&mut If> { if let Self::If(v) = self { Some(v) } else { None } }
    pub fn as_label(&self) -> Option<&Label> { if let Self::Label(v) = self { Some(v) } else { None } }
    pub fn as_num_for_init(&self) -> Option<&NumForInit> { if let Self::NumForInit(v) = self { Some(v) } else { None } }
    pub fn as_return(&self) -> Option<&Return> { if let Self::Return(v) = self { Some(v) } else { None } }
    pub fn into_assign(self) -> Option<Assign> { if let Self::Assign(v) = self { Some(v) } else { None } }
    pub fn into_generic_for_init(self) -> Option<GenericForInit> { if let Self::GenericForInit(v) = self { Some(v) } else { None } }
    pub fn into_if(self) -> Option<If> { if let Self::If(v) = self { Some(v) } else { None } }
    pub fn into_num_for_init(self) -> Option<NumForInit> { if let Self::NumForInit(v) = self { Some(v) } else { None } }
    pub fn into_set_list(self) -> Option<SetList> { if let Self::SetList(v) = self { Some(v) } else { None } }
}

macro_rules! impl_local_rw_dispatch {
    ($type:ty { $($variant:ident),+ $(,)? }) => {
        impl LocalRw for $type {
            fn values_read(&self) -> Vec<&RcLocal> { match self { $(Self::$variant(v) => v.values_read(),)+ } }
            fn values_read_mut(&mut self) -> Vec<&mut RcLocal> { match self { $(Self::$variant(v) => v.values_read_mut(),)+ } }
            fn values_written(&self) -> Vec<&RcLocal> { match self { $(Self::$variant(v) => v.values_written(),)+ } }
            fn values_written_mut(&mut self) -> Vec<&mut RcLocal> { match self { $(Self::$variant(v) => v.values_written_mut(),)+ } }
        }
    };
}
macro_rules! impl_side_effects_dispatch {
    ($type:ty { $($variant:ident),+ $(,)? }) => {
        impl SideEffects for $type {
            fn has_side_effects(&self) -> bool { match self { $(Self::$variant(v) => v.has_side_effects(),)+ } }
        }
    };
}
macro_rules! impl_traverse_dispatch {
    ($type:ty { $($variant:ident),+ $(,)? }) => {
        impl Traverse for $type {
            fn lvalues_mut(&mut self) -> Vec<&mut LValue> { match self { $(Self::$variant(v) => v.lvalues_mut(),)+ } }
            fn rvalues_mut(&mut self) -> Vec<&mut RValue> { match self { $(Self::$variant(v) => v.rvalues_mut(),)+ } }
            fn rvalues(&self) -> Vec<&RValue> { match self { $(Self::$variant(v) => v.rvalues(),)+ } }
        }
    };
}

macro_rules! impl_variant_from {
    ($enum_name:ty, $variant:ident, $inner:ty) => {
        impl From<$inner> for $enum_name {
            fn from(value: $inner) -> Self { Self::$variant(value) }
        }
    };
}

impl_variant_from!(Select, VarArg, VarArg);
impl_variant_from!(Select, Call, Call);
impl_variant_from!(Select, MethodCall, MethodCall);

impl_variant_from!(RValue, Local, RcLocal);
impl_variant_from!(RValue, Global, Global);
impl_variant_from!(RValue, Call, Call);
impl_variant_from!(RValue, MethodCall, MethodCall);
impl_variant_from!(RValue, VarArg, VarArg);
impl_variant_from!(RValue, Table, Table);
impl_variant_from!(RValue, Literal, Literal);
impl_variant_from!(RValue, Index, Index);
impl_variant_from!(RValue, Unary, Unary);
impl_variant_from!(RValue, Binary, Binary);
impl_variant_from!(RValue, Closure, Closure);
impl_variant_from!(RValue, Select, Select);

impl_variant_from!(LValue, Local, RcLocal);
impl_variant_from!(LValue, Global, Global);
impl_variant_from!(LValue, Index, Index);

impl_variant_from!(Statement, Empty, Empty);
impl_variant_from!(Statement, Call, Call);
impl_variant_from!(Statement, MethodCall, MethodCall);
impl_variant_from!(Statement, Assign, Assign);
impl_variant_from!(Statement, If, If);
impl_variant_from!(Statement, Goto, Goto);
impl_variant_from!(Statement, Label, Label);
impl_variant_from!(Statement, While, While);
impl_variant_from!(Statement, Repeat, Repeat);
impl_variant_from!(Statement, NumForInit, NumForInit);
impl_variant_from!(Statement, NumForNext, NumForNext);
impl_variant_from!(Statement, NumericFor, NumericFor);
impl_variant_from!(Statement, GenericForInit, GenericForInit);
impl_variant_from!(Statement, GenericForNext, GenericForNext);
impl_variant_from!(Statement, GenericFor, GenericFor);
impl_variant_from!(Statement, Return, Return);
impl_variant_from!(Statement, Continue, Continue);
impl_variant_from!(Statement, Break, Break);
impl_variant_from!(Statement, Close, Close);
impl_variant_from!(Statement, SetList, SetList);
impl_variant_from!(Statement, Comment, Comment);

impl_local_rw_dispatch!(Select { VarArg, Call, MethodCall });
impl_side_effects_dispatch!(Select { VarArg, Call, MethodCall });
impl_traverse_dispatch!(Select { VarArg, Call, MethodCall });

impl_local_rw_dispatch!(RValue { Local, Global, Call, MethodCall, VarArg, Table, Literal, Index, Unary, Binary, Closure, Select });
impl_side_effects_dispatch!(RValue { Local, Global, Call, MethodCall, VarArg, Table, Literal, Index, Unary, Binary, Closure, Select });
impl_traverse_dispatch!(RValue { Local, Global, Call, MethodCall, VarArg, Table, Literal, Index, Unary, Binary, Closure, Select });

// `LValue` cannot use the dispatch macro: a local in assignment position is
// *written*, while `RcLocal`'s own `LocalRw` impl reports it as read.
impl LocalRw for LValue {
    fn values_read(&self) -> Vec<&RcLocal> {
        match self {
            LValue::Local(_) => Vec::new(),
            LValue::Global(global) => global.values_read(),
            LValue::Index(index) => index.values_read(),
        }
    }

    fn values_read_mut(&mut self) -> Vec<&mut RcLocal> {
        match self {
            LValue::Local(_) => Vec::new(),
            LValue::Global(global) => global.values_read_mut(),
            LValue::Index(index) => index.values_read_mut(),
        }
    }

    fn values_written(&self) -> Vec<&RcLocal> {
        match self {
            LValue::Local(local) => vec![local],
            LValue::Global(global) => global.values_written(),
            LValue::Index(index) => index.values_written(),
        }
    }

    fn values_written_mut(&mut self) -> Vec<&mut RcLocal> {
        match self {
            LValue::Local(local) => vec![local],
            LValue::Global(global) => global.values_written_mut(),
            LValue::Index(index) => index.values_written_mut(),
        }
    }
}
impl_side_effects_dispatch!(LValue { Local, Global, Index });
impl_traverse_dispatch!(LValue { Local, Global, Index });

impl_local_rw_dispatch!(Statement { Empty, Call, MethodCall, Assign, If, Goto, Label, While, Repeat, NumForInit, NumForNext, NumericFor, GenericForInit, GenericForNext, GenericFor, Return, Continue, Break, Close, SetList, Comment });
impl_side_effects_dispatch!(Statement { Empty, Call, MethodCall, Assign, If, Goto, Label, While, Repeat, NumForInit, NumForNext, NumericFor, GenericForInit, GenericForNext, GenericFor, Return, Continue, Break, Close, SetList, Comment });
impl_traverse_dispatch!(Statement { Empty, Call, MethodCall, Assign, If, Goto, Label, While, Repeat, NumForInit, NumForNext, NumericFor, GenericForInit, GenericForNext, GenericFor, Return, Continue, Break, Close, SetList, Comment });

impl fmt::Display for Statement {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            // TODO: STYLE: order in same order as `Statement` enum
            Statement::Call(call) => write!(f, "{}", call),
            Statement::MethodCall(method_call) => write!(f, "{}", method_call),
            Statement::Assign(assign) => write!(f, "{}", assign),
            // TODO: STYLE: replace all `if_` with `r#if`, etc
            Statement::If(if_) => write!(f, "{}", if_),
            Statement::Goto(goto) => write!(f, "{}", goto),
            Statement::Label(label) => write!(f, "{}", label),
            Statement::While(while_) => write!(f, "{}", while_),
            Statement::Repeat(repeat) => write!(f, "{}", repeat),
            Statement::NumForInit(num_for_init) => write!(f, "{}", num_for_init),
            Statement::NumForNext(num_for_next) => write!(f, "{}", num_for_next),
            Statement::NumericFor(numeric_for) => write!(f, "{}", numeric_for),
            Statement::GenericForInit(generic_for_init) => write!(f, "{}", generic_for_init),
            Statement::GenericForNext(generic_for_next) => write!(f, "{}", generic_for_next),
            Statement::GenericFor(generic_for) => write!(f, "{}", generic_for),
            Statement::Return(return_) => write!(f, "{}", return_),
            Statement::Continue(continue_) => write!(f, "{}", continue_),
            Statement::Break(break_) => write!(f, "{}", break_),
            Statement::Comment(comment) => write!(f, "{}", comment),
            Statement::SetList(setlist) => write!(f, "{}", setlist),
            Statement::Close(close) => write!(f, "{}", close),
            Statement::Empty(empty) => write!(f, "{}", empty),
        }
    }
}

#[derive(Debug, PartialEq, Clone, Default)]
pub struct Block(pub Vec<Statement>);

impl From<Vec<Statement>> for Block { fn from(value: Vec<Statement>) -> Self { Self(value) } }

// rust-analyzer doesnt like derive_more :/
impl Deref for Block {
    type Target = Vec<Statement>;

    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl DerefMut for Block {
    fn deref_mut(&mut self) -> &mut Self::Target {
        &mut self.0
    }
}

impl fmt::Display for Block {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        Formatter::format(self, f, Default::default())
    }
}
