use crate::{Block, RcLocal};
use shiny_core::Itertools;
use std::{
    borrow::Cow,
    collections::{BTreeMap, BTreeSet},
    fmt::{Display, Formatter},
};

#[derive(Debug, PartialEq, Eq, PartialOrd, Ord, Clone)]
pub enum Type {
    Any,
    Nil,
    Boolean,
    Number,
    String,
    Table {
        indexer: Box<(Type, Type)>,
        fields: BTreeMap<String, Type>,
    },
    Function(Vec<Type>, Vec<Type>),
    Optional(Box<Type>),
    Union(BTreeSet<Type>),
    Intersection(BTreeSet<Type>),
    VarArg,
    Vector,
}

impl Type {
    pub fn is_subtype_of(&self, t: &Self) -> bool {
        if matches!(t, Self::Any) || self == t {
            return true;
        }

        match (self, t) {
            (
                Self::Table {
                    indexer: source_indexer,
                    fields: source_fields,
                },
                Self::Table {
                    indexer: target_indexer,
                    fields: target_fields,
                },
            ) => {
                source_indexer.0.is_subtype_of(&target_indexer.0)
                    && source_indexer.1.is_subtype_of(&target_indexer.1)
                    && target_fields.iter().all(|(name, target_type)| {
                        source_fields
                            .get(name)
                            .is_some_and(|source_type| source_type.is_subtype_of(target_type))
                    })
            }
            (Self::Union(source), Self::Union(target)) => source.iter().all(|source_type| {
                target
                    .iter()
                    .any(|target_type| source_type.is_subtype_of(target_type))
            }),
            (Self::Union(source), target) => {
                source.iter().all(|source_type| source_type.is_subtype_of(target))
            }
            (source, Self::Union(target)) => target
                .iter()
                .any(|target_type| source.is_subtype_of(target_type)),
            _ => false,
        }
    }

    pub fn precedence(&self) -> usize {
        match self {
            Self::Any => 0,
            Self::Nil => 0,
            Self::Boolean => 0,
            Self::Number => 0,
            Self::String => 0,
            Self::Table { .. } => 1,
            Self::Function(_, _) => 1,
            Self::Optional(_) => 0,
            Self::Union(_) => 2,
            Self::Intersection(_) => 2,
            Self::VarArg => 0,
            Self::Vector => 0,
        }
    }
}

impl Display for Type {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}",
            match self {
                Type::Any => Cow::Borrowed("any"),
                Type::Nil => Cow::Borrowed("nil"),
                Type::Boolean => Cow::Borrowed("boolean"),
                Type::Number => Cow::Borrowed("number"),
                Type::String => Cow::Borrowed("string"),
                Type::Table { indexer, fields } => {
                    let (indexer_type, element_type) = indexer.as_ref();

                    Cow::Owned(format!(
                        "{{{}{}{}}}",
                        if indexer_type == &Type::Number && fields.is_empty() {
                            element_type.to_string()
                        } else {
                            format!("[{}]: {}", indexer_type, element_type)
                        },
                        (!fields.is_empty()).then_some(", ").unwrap_or_default(),
                        fields
                            .iter()
                            .map(|(field, r#type)| { format!("{}: {}", field, r#type) })
                            .join(", ")
                    ))
                }
                Type::Function(domain, codomain) => Cow::Owned(format!(
                    "({}) -> {}",
                    domain.iter().join(", "),
                    if (codomain.len() == 1 && self.precedence() >= codomain[0].precedence())
                        || codomain.len() > 1
                    {
                        format!("({})", codomain.iter().join(", "))
                    } else {
                        codomain.iter().join(", ")
                    }
                )),
                Type::Optional(r#type) => Cow::Owned(format!("{}?", r#type)),
                Type::Union(types) => {
                    Cow::Owned(types.iter().join(" | "))
                }
                Type::Intersection(types) => {
                    Cow::Owned(types.iter().join(" & "))
                }
                Type::VarArg => Cow::Borrowed("..."),
                Type::Vector => Cow::Borrowed("vector"),
            }
        )
    }
}

pub struct TypeSystem<'a> {
    // TODO: use hash map?
    annotations: BTreeMap<&'a RcLocal, &'a mut Type>,
}

impl<'a> TypeSystem<'a> {
    pub fn analyze(block: &'a mut Block) {
        let mut system = Self {
            annotations: BTreeMap::new(),
        };

        system.analyze_block(block);
    }

    pub fn analyze_block(&mut self, _block: &'a mut Block) -> Vec<Type> {
        todo!()
        // let mut return_values = Vec::new();

        // for statement in &mut block.0 {
        //     match statement {
        //         /*Statement::Assign(assign) => {
        //             for ((lvalue, annotation), rvalue) in
        //                 assign.left.iter_mut().zip(assign.right.iter_mut())
        //             {
        //                 let r#type = rvalue.infer(self);

        //                 if let LValue::Local(local) = lvalue {
        //                     if let Some(annotation) = self.annotations.get_mut(local) {
        //                         if let Type::Union(types) = annotation {
        //                             types.insert(r#type);
        //                         } else {
        //                             let mut types = BTreeSet::new();

        //                             types.insert(annotation.clone());
        //                             types.insert(r#type);

        //                             **annotation = Type::Union(types);
        //                         }
        //                     } else {
        //                         *annotation = Some(r#type);
        //                         self.annotations.insert(local, annotation.as_mut().unwrap());
        //                     }
        //                 }
        //             }
        //         }*/
        //         Statement::If(r#if) => {
        //             self.analyze_block(&mut r#if.then_block);
        //             self.analyze_block(&mut r#if.else_block);
        //         }
        //         // TODO: repeat and for loops
        //         Statement::While(r#while) => {
        //             self.analyze_block(&mut r#while.block.lock());
        //         }
        //         Statement::Return(r#return) => {
        //             return_values.extend(r#return.values.iter_mut().map(|v| v.infer(self)));
        //         }
        //         // TODO: numericfor, genericfor
        //         _ => {}
        //     }
        // }

        // return_values
    }

    pub fn type_of(&self, local: &RcLocal) -> &Type {
        self.annotations
            .get(local)
            .map(|t| t as &Type)
            .unwrap_or(&Type::Any)
    }
}

pub trait Infer {
    fn infer<'a: 'b, 'b>(&'a mut self, system: &mut TypeSystem<'b>) -> Type;
}


#[cfg(test)]
mod tests {
    use super::Type;
    use std::collections::{BTreeMap, BTreeSet};

    #[test]
    fn primitive_type_is_a_subtype_of_itself() {
        assert!(Type::Number.is_subtype_of(&Type::Number));
        assert!(!Type::Number.is_subtype_of(&Type::String));
    }

    #[test]
    fn union_subtyping_checks_every_source_variant() {
        let source = Type::Union(BTreeSet::from([Type::Number, Type::Nil]));
        let target = Type::Union(BTreeSet::from([Type::Any]));
        assert!(source.is_subtype_of(&target));

        let incomplete_target = Type::Union(BTreeSet::from([Type::Number]));
        assert!(!source.is_subtype_of(&incomplete_target));
    }

    #[test]
    fn table_subtyping_rejects_missing_required_fields_without_panicking() {
        let source = Type::Table {
            indexer: Box::new((Type::Any, Type::Any)),
            fields: BTreeMap::new(),
        };
        let target = Type::Table {
            indexer: Box::new((Type::Any, Type::Any)),
            fields: BTreeMap::from([("Name".to_owned(), Type::String)]),
        };
        assert!(!source.is_subtype_of(&target));
    }
}
