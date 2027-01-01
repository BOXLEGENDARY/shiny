use shiny_core::{Arc, Mutex};

use crate::{
    formatter, name_locals::NAME_HINT, Assign, Block, Call, Empty, Global, Index, LValue, Literal,
    LocalRw, RValue, RcLocal, SideEffects, Statement, Table, Traverse,
};

#[derive(Debug, Clone, PartialEq)]
pub struct SetList {
    pub object_local: RcLocal,
    pub index: usize,
    pub values: Vec<RValue>,
    pub tail: Option<RValue>,
}

impl SetList {
    pub fn new(
        object_local: RcLocal,
        index: usize,
        values: Vec<RValue>,
        tail: Option<RValue>,
    ) -> Self {
        Self {
            object_local,
            index,
            values,
            tail,
        }
    }
}

impl LocalRw for SetList {
    fn values_read(&self) -> Vec<&RcLocal> {
        let tail_locals = self
            .tail
            .as_ref()
            .map(|t| t.values_read())
            .unwrap_or_default();
        std::iter::once(&self.object_local)
            .chain(self.values.iter().flat_map(|rvalue| rvalue.values_read()))
            .chain(tail_locals)
            .collect()
    }

    fn values_read_mut(&mut self) -> Vec<&mut RcLocal> {
        let tail_locals = self
            .tail
            .as_mut()
            .map(|t| t.values_read_mut())
            .unwrap_or_default();
        std::iter::once(&mut self.object_local)
            .chain(
                self.values
                    .iter_mut()
                    .flat_map(|rvalue| rvalue.values_read_mut()),
            )
            .chain(tail_locals)
            .collect()
    }
}

impl SideEffects for SetList {
    fn has_side_effects(&self) -> bool {
        self.values
            .iter()
            .chain(self.tail.as_ref())
            .any(|rvalue| rvalue.has_side_effects())
    }
}

impl Traverse for SetList {
    fn rvalues(&self) -> Vec<&RValue> {
        self.values.iter().chain(self.tail.as_ref()).collect()
    }

    fn rvalues_mut(&mut self) -> Vec<&mut RValue> {
        self.values.iter_mut().chain(self.tail.as_mut()).collect()
    }
}

impl std::fmt::Display for SetList {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(
            f,
            "__set_list({}, {}, {{{}}})",
            self.object_local,
            self.index,
            // TODO: bad
            formatter::format_arg_list(
                &self
                    .values
                    .iter()
                    .chain(self.tail.as_ref())
                    .cloned()
                    .collect::<Vec<_>>()
            )
        )
    }
}

/// Replaces the `SetList`s that could not be folded into their table while the
/// code was still in SSA form, typically because a conditional value was
/// computed in between. There is no statement for it in Luau.
pub fn lower_set_lists(block: &mut Block) {
    for statement in &mut block.0 {
        for nested in nested_blocks(statement) {
            lower_set_lists(&mut nested.lock());
        }
    }

    let mut index = 0;
    while index < block.0.len() {
        let Statement::SetList(_) = &block.0[index] else {
            index += 1;
            continue;
        };
        let Statement::SetList(set_list) = std::mem::replace(&mut block.0[index], Empty {}.into())
        else {
            unreachable!()
        };
        match take_constructor(&mut block.0[..index], &set_list) {
            Some(mut table) => {
                table
                    .0
                    .extend(set_list.values.into_iter().map(|value| (None, value)));
                table.0.extend(set_list.tail.map(|tail| (None, tail)));
                block.0[index] = Assign::new(
                    vec![LValue::Local(set_list.object_local)],
                    vec![table.into()],
                )
                .into();
                index += 1;
            }
            None => {
                let statements = store_values(set_list);
                let count = statements.len();
                block.0.splice(index..=index, statements);
                index += count;
            }
        }
    }
}

fn nested_blocks(statement: &Statement) -> Vec<Arc<Mutex<Block>>> {
    match statement {
        Statement::If(s) => vec![s.then_block.clone(), s.else_block.clone()],
        Statement::While(s) => vec![s.block.clone()],
        Statement::Repeat(s) => vec![s.block.clone()],
        Statement::NumericFor(s) => vec![s.block.clone()],
        Statement::GenericFor(s) => vec![s.block.clone()],
        _ => Vec::new(),
    }
}

fn references(statement: &Statement, local: &RcLocal) -> bool {
    statement.values().contains(&local)
        || nested_blocks(statement)
            .iter()
            .any(|block| block.lock().0.iter().any(|s| references(s, local)))
}

/// Removes and returns the constructor of the table that `set_list` fills, if
/// it can be moved down to where the `set_list` is.
fn take_constructor(before: &mut [Statement], set_list: &SetList) -> Option<Table> {
    let object = &set_list.object_local;
    // the closest statement that has anything to do with the table
    let position = before.iter().rposition(|s| references(s, object))?;
    let Statement::Assign(assign) = &before[position] else {
        return None;
    };
    let ([LValue::Local(left)], [RValue::Table(table)]) =
        (assign.left.as_slice(), assign.right.as_slice())
    else {
        return None;
    };
    // only constants may move past other statements
    let is_constant = |value: &RValue| matches!(value, RValue::Literal(_));
    if left != object
        || !table
            .0
            .iter()
            .all(|(key, value)| key.as_ref().is_none_or(is_constant) && is_constant(value))
        || table.0.iter().filter(|(key, _)| key.is_none()).count() + 1 != set_list.index
    {
        return None;
    }
    let table = table.clone();
    before[position] = Empty {}.into();
    Some(table)
}

fn number(value: usize) -> RValue {
    Literal::Number(value as f64).into()
}

fn store_values(set_list: SetList) -> Vec<Statement> {
    let SetList {
        object_local,
        index,
        values,
        tail,
    } = set_list;
    let Some(tail) = tail else {
        if values.is_empty() {
            return Vec::new();
        }
        let targets = (index..index + values.len())
            .map(|key| {
                LValue::Index(Index::new(object_local.clone().into(), number(key)))
            })
            .collect();
        return vec![Assign::new(targets, values).into()];
    };

    // the tail yields a variable number of values
    let packed = RcLocal::default();
    packed.0 .0.lock().0 = Some(format!("{NAME_HINT}packed"));
    let library = |name: &str| -> RValue {
        Index::new(
            Global::new(b"table".to_vec()).into(),
            Literal::String(name.as_bytes().to_vec()).into(),
        )
        .into()
    };
    let arguments = values.into_iter().chain(std::iter::once(tail)).collect();
    vec![
        Assign::new(
            vec![LValue::Local(packed.clone())],
            vec![Call::new(library("pack"), arguments).into()],
        )
        .into(),
        Call::new(
            library("move"),
            vec![
                packed.clone().into(),
                number(1),
                Index::new(packed.into(), Literal::String(b"n".to_vec()).into()).into(),
                number(index),
                object_local.into(),
            ],
        )
        .into(),
    ]
}
