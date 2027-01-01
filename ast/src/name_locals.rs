use shiny_core::FxHashSet;
use shiny_core::Arc;

use crate::{Block, LValue, Literal, RValue, RcLocal, Statement, Traverse, Upvalue};

/// Marks a local name that should be used instead of a numbered one.
pub const NAME_HINT: char = '%';

struct Namer {
    rename: bool,
    counter: usize,
    upvalues: FxHashSet<RcLocal>,
    used_names: FxHashSet<String>,
}

impl Namer {
    fn name_local(&mut self, prefix: &str, local: &RcLocal, preferred: Option<&str>) {
        let mut lock = local.0 .0.lock();
        let hint = lock
            .0
            .as_deref()
            .and_then(|name| name.strip_prefix(NAME_HINT))
            .map(str::to_string);
        let preferred = preferred.or(hint.as_deref());
        if self.rename || lock.0.is_none() {
            // Locals that are never read do not need a descriptive identifier.
            if Arc::strong_count(&local.0 .0) == 1 && !self.used_names.contains("_") {
                lock.0 = Some("_".to_string());
            } else {
                let candidate = if let Some(base) = preferred {
                    let mut candidate = base.to_string();
                    let mut suffix = 2usize;
                    while self.used_names.contains(&candidate) {
                        candidate = format!("{base}{suffix}");
                        suffix += 1;
                    }
                    candidate
                } else {
                    let prefix = prefix.to_string()
                        + if self.upvalues.contains(local) { "_u_" } else { "" };
                    loop {
                        let name = format!("{}{}", prefix, self.counter);
                        self.counter += 1;
                        if !self.used_names.contains(&name) {
                            break name;
                        }
                    }
                };
                self.used_names.insert(candidate.clone());
                lock.0 = Some(candidate);
            }
        } else if let Some(existing) = &lock.0 {
            self.used_names.insert(existing.clone());
        }
    }

    fn name_locals(&mut self, block: &mut Block) {
        for statement in &mut block.0 {
            // Traverse closures before naming statements in this block. This keeps
            // captured locals connected to the same RcLocal identifiers.
            statement.post_traverse_values(&mut |value| -> Option<()> {
                if let shiny_core::Either::Right(RValue::Closure(closure)) = value {
                    let mut function = closure.function.lock();
                    for param in &function.parameters {
                        self.name_local("p", param, None);
                    }
                    self.name_locals(&mut function.body);
                };
                None
            });

            match statement {
                Statement::Assign(assign) if assign.prefix => {
                    let preferred_names = assign.right.iter().map(service_local_name).collect::<Vec<_>>();
                    for (index, lvalue) in assign.left.iter().enumerate() {
                        if let Some(local) = lvalue.as_local() {
                            self.name_local(
                                "v",
                                local,
                                preferred_names.get(index).and_then(Option::as_deref),
                            );
                        }
                    }
                }
                Statement::If(r#if) => {
                    self.name_locals(&mut r#if.then_block.lock());
                    self.name_locals(&mut r#if.else_block.lock());
                }
                Statement::While(r#while) => {
                    self.name_locals(&mut r#while.block.lock());
                }
                Statement::Repeat(repeat) => {
                    self.name_locals(&mut repeat.block.lock());
                }
                Statement::NumericFor(numeric_for) => {
                    self.name_local("v", &numeric_for.counter, None);
                    self.name_locals(&mut numeric_for.block.lock());
                }
                Statement::GenericFor(generic_for) => {
                    for res_local in &generic_for.res_locals {
                        self.name_local("v", res_local, None);
                    }
                    self.name_locals(&mut generic_for.block.lock());
                }
                _ => {}
            }
        }
    }

    // Also reserves the names of globals, which a local must not shadow.
    // TODO: does this need to be mut?
    fn find_upvalues(&mut self, block: &mut Block) {
        for statement in &mut block.0 {
            statement.post_traverse_values(&mut |value| -> Option<()> {
                let global = match &value {
                    shiny_core::Either::Left(LValue::Global(global)) => Some(global),
                    shiny_core::Either::Right(RValue::Global(global)) => Some(global),
                    _ => None,
                };
                if let Some(global) = global {
                    self.used_names
                        .insert(String::from_utf8_lossy(&global.0).into_owned());
                }
                if let shiny_core::Either::Right(RValue::Closure(closure)) = value {
                    self.upvalues.extend(
                        closure
                            .upvalues
                            .iter()
                            .map(|u| match u {
                                Upvalue::Copy(l) | Upvalue::Ref(l) => l,
                            })
                            .cloned(),
                    );
                    self.find_upvalues(&mut closure.function.lock().body);
                };
                None
            });
            match statement {
                Statement::If(r#if) => {
                    self.find_upvalues(&mut r#if.then_block.lock());
                    self.find_upvalues(&mut r#if.else_block.lock());
                }
                Statement::While(r#while) => {
                    self.find_upvalues(&mut r#while.block.lock());
                }
                Statement::Repeat(repeat) => {
                    self.find_upvalues(&mut repeat.block.lock());
                }
                Statement::NumericFor(numeric_for) => {
                    self.find_upvalues(&mut numeric_for.block.lock());
                }
                Statement::GenericFor(generic_for) => {
                    self.find_upvalues(&mut generic_for.block.lock());
                }
                _ => {}
            }
        }
    }
}

fn service_local_name(value: &RValue) -> Option<String> {
    let method_call = match value {
        RValue::MethodCall(call) => call,
        RValue::Select(select) => select.as_method_call()?,
        _ => return None,
    };

    if method_call.method != "GetService"
        || !matches!(method_call.value.as_ref(), RValue::Global(global) if global.0.as_slice() == b"game")
    {
        return None;
    }

    let [RValue::Literal(Literal::String(service_name))] = method_call.arguments.as_slice() else {
        return None;
    };

    let raw_name = String::from_utf8_lossy(service_name);
    let mut identifier = String::new();
    for ch in raw_name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '_' {
            identifier.push(ch);
        }
    }
    if identifier.is_empty() {
        identifier.push_str("Game");
    }
    if identifier.as_bytes()[0].is_ascii_digit() {
        identifier.insert(0, '_');
    }

    Some(identifier)
}

pub fn name_locals(block: &mut Block, rename: bool) {
    let mut namer = Namer {
        rename,
        counter: 1,
        upvalues: FxHashSet::default(),
        used_names: FxHashSet::default(),
    };
    namer.find_upvalues(block);
    namer.name_locals(block);
}
