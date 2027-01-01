use std::iter;
use std::{
    borrow::Cow,
    fmt::{self},
};

use shiny_core::Itertools;

use crate::{
    Assign, Binary, BinaryOperation, Block, Call, Closure, GenericFor, If, Index, LValue, Literal,
    MethodCall, NumericFor, RValue, Repeat, Return, Select, Statement, Table, Unary, While,
};

pub enum IndentationMode {
    Spaces(u8),
    Tab,
}

impl IndentationMode {
    pub fn display(&self, out: &mut impl fmt::Write, indentation_level: usize) -> fmt::Result {
        let string = match self {
            Self::Spaces(spaces) => Cow::Owned(" ".repeat(*spaces as usize)),
            Self::Tab => Cow::Borrowed("\u{09}"),
        };
        for _ in 0..indentation_level {
            out.write_str(&string)?;
        }
        Ok(())
    }
}

impl fmt::Display for IndentationMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.display(f, 1)
    }
}

impl Default for IndentationMode {
    fn default() -> Self {
        Self::Tab
    }
}

pub(crate) fn format_arg_list(list: &[RValue]) -> String {
    let mut s = String::new();
    for (index, rvalue) in list.iter().enumerate() {
        if index + 1 == list.len() {
            if matches!(rvalue, RValue::Select(_)) {
                s += &format!("({})", rvalue);
            } else {
                s += &rvalue.to_string();
            }
        } else {
            s += &format!("{}, ", rvalue);
        }
    }
    s
}

pub struct Formatter<'a, W: fmt::Write> {
    pub(crate) indentation_level: usize,
    pub(crate) indentation_mode: IndentationMode,
    pub(crate) output: &'a mut W,
}

impl<'a, W: fmt::Write> Formatter<'a, W> {
    pub fn format(
        main: &Block,
        output: &'a mut W,
        indentation_mode: IndentationMode,
    ) -> fmt::Result {
        let mut formatter = Self {
            indentation_level: 0,
            indentation_mode,
            output,
        };
        formatter.format_block_no_indent(main)
    }

    fn indent(&mut self) -> fmt::Result {
        self.indentation_mode
            .display(&mut self.output, self.indentation_level)
    }

    // (function() end)()
    // (function() end)[1]
    fn should_wrap_left_rvalue(value: &RValue) -> bool {
        !matches!(
            value,
            RValue::Local(_)
                | RValue::Global(_)
                | RValue::Index(_)
                | RValue::Select(Select::Call(_) | Select::MethodCall(_))
        )
    }

    /// Whether the code for a callee or an indexed value starts with `(`, which
    /// Luau could otherwise read as a call of the previous statement.
    fn starts_with_parenthesis(value: &RValue) -> bool {
        Self::should_wrap_left_rvalue(value)
            || match value {
                RValue::Index(index) => Self::starts_with_parenthesis(&index.left),
                RValue::Select(Select::Call(call)) => Self::starts_with_parenthesis(&call.value),
                RValue::Select(Select::MethodCall(call)) => {
                    Self::starts_with_parenthesis(&call.value)
                }
                _ => false,
            }
    }

    fn begins_with_parenthesis(statement: &Statement) -> bool {
        match statement {
            Statement::Assign(Assign {
                left,
                prefix: false,
                ..
            }) => left
                .first()
                .and_then(LValue::as_index)
                .is_some_and(|index| Self::starts_with_parenthesis(&index.left)),
            Statement::Call(Call { value, .. })
            | Statement::MethodCall(MethodCall { value, .. }) => {
                Self::starts_with_parenthesis(value)
            }
            _ => false,
        }
    }

    fn format_block(&mut self, block: &Block) -> fmt::Result {
        self.indentation_level += 1;
        self.format_block_no_indent(block)?;
        self.indentation_level -= 1;
        Ok(())
    }

    fn format_block_no_indent(&mut self, block: &Block) -> fmt::Result {
        for (i, statement) in block.iter().enumerate() {
            if i != 0 {
                writeln!(self.output)?;
            }
            self.format_statement(statement)?;
            // Luau reads a `(` at the start of a line as a call of whatever the
            // previous statement ends with, and allows `;` after any statement.
            if !matches!(statement, Statement::Comment(_) | Statement::Empty(_))
                && block
                    .iter()
                    .skip(i + 1)
                    .find(|s| !matches!(s, Statement::Comment(_) | Statement::Empty(_)))
                    .is_some_and(Self::begins_with_parenthesis)
            {
                write!(self.output, ";")?;
            }
        }
        Ok(())
    }

    fn format_lvalue(&mut self, lvalue: &LValue) -> fmt::Result {
        match lvalue {
            LValue::Index(index) => self.format_index(index),
            _ => write!(self.output, "{}", lvalue),
        }
    }

    // Whether the table can be written with positional items only.
    fn are_table_keys_sequential(table: &Table) -> bool {
        if table.0.iter().all(|(k, _)| k.is_none()) {
            return true;
        }

        // `[1] = a` can only drop its key if it becomes item 1, so there must be
        // no positional items, and a trailing call would expand to all results.
        let keys_are_positions = table.0.iter().enumerate().all(|(i, (k, _))| {
            matches!(k, Some(RValue::Literal(Literal::Number(x))) if *x == (i + 1) as f64)
        });
        let expands = matches!(
            table.0.last(),
            Some((
                _,
                RValue::Call(_) | RValue::MethodCall(_) | RValue::VarArg(_) | RValue::Select(_)
            ))
        );
        keys_are_positions && !expands
    }

    fn contains_table(table: &Table) -> bool {
        table.0.iter().any(|(_, v)| matches!(v, RValue::Table(_x)))
    }

    pub(crate) fn format_table(&mut self, table: &Table) -> fmt::Result {
        let sequential_keys = Self::are_table_keys_sequential(table);
        let should_space = !table.0.is_empty();
        let should_format = !table.0.is_empty() && (!sequential_keys || table.0.len() > 3)
            || Self::contains_table(table);
        write!(self.output, "{{")?;
        if should_format {
            writeln!(self.output)?;
        } else if should_space {
            write!(self.output, " ")?;
        }
        self.indentation_level += 1;
        for (index, (key, value)) in table.0.iter().enumerate() {
            if should_format {
                self.indent()?;
            }
            let is_last = index + 1 == table.0.len();
            if is_last && key.is_none() {
                let wrap = matches!(value, RValue::Select(_));
                if wrap {
                    write!(self.output, "(")?;
                }
                self.format_rvalue(value)?;
                if wrap {
                    write!(self.output, ")")?;
                }
            } else {
                if !sequential_keys {
                    if let Some(key) = key {
                        write!(self.output, "[")?;
                        self.format_rvalue(key)?;
                        write!(self.output, "] = ")?;
                    }
                }
                self.format_rvalue(value)?;
                if !is_last {
                    write!(self.output, ",")?;
                    write!(self.output, "{}", if should_format { "\n" } else { " " })?;
                }
            }
        }
        self.indentation_level -= 1;
        if should_format {
            writeln!(self.output)?;
            self.indent()?;
        } else if should_space {
            write!(self.output, " ")?;
        }
        write!(self.output, "}}")
    }

    pub(crate) fn format_unary(&mut self, unary: &Unary) -> fmt::Result {
        write!(self.output, "{}", unary.operation)?;
        let wrap = unary.group();
        if wrap {
            write!(self.output, "(")?;
        }
        self.format_rvalue(&unary.value)?;
        if wrap {
            write!(self.output, ")")?;
        }
        Ok(())
    }

    pub(crate) fn format_binary(&mut self, binary: &Binary) -> fmt::Result {
        let parentheses = |f: &mut Self, wrap: bool, rvalue: &RValue| -> fmt::Result {
            if wrap {
                write!(f.output, "(")?;
            }
            f.format_rvalue(rvalue)?;
            if wrap {
                write!(f.output, ")")?;
            }
            Ok(())
        };

        parentheses(self, binary.left_group(), &binary.left)?;
        write!(self.output, " {} ", binary.operation)?;
        parentheses(self, binary.right_group(), &binary.right)
    }

    fn format_closure_parameters(&mut self, closure: &Closure) -> fmt::Result {
        let function = closure.function.lock();
        write!(
            self.output,
            "{}",
            if function.is_variadic {
                function
                    .parameters
                    .iter()
                    .map(|x| x.to_string())
                    .chain(std::iter::once("...".into()))
                    .join(", ")
            } else {
                function.parameters.iter().join(", ")
            }
        )
    }

    fn format_function_name(&mut self, closure: &Closure) -> fmt::Result {
        let function = closure.function.lock();
        let Some(name) = &function.name else {
            return Ok(());
        };
        let name = name
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect::<String>();
        if function.body.is_empty() {
            // `end` follows on the same line, so a line comment would eat it
            write!(self.output, " --[[ name: {} ]]", name.replace(']', ")"))
        } else {
            write!(self.output, " -- name: {}", name)
        }
    }

    fn format_closure_body(&mut self, closure: &Closure) -> fmt::Result {
        let function = closure.function.lock();
        if !function.body.is_empty() {
            writeln!(self.output)?;
            self.indentation_level += 1;
            // if closure.name.is_some() {
            //     self.indent()?;
            //     writeln!(self.output, "-- function name: {}", closure.name.as_ref().unwrap())?;
            // }
            // if closure.line_defined.is_some() {
            //     self.indent()?;
            //     writeln!(self.output, "-- line defined: {}", closure.line_defined.as_ref().unwrap())?;
            // }
            if !closure.upvalues.is_empty() {
                self.indent()?;
                write!(self.output, "-- upvalues: ")?;
                let mut it = closure.upvalues.iter().peekable();
                while let Some(uv) = it.next() {
                    match uv {
                        crate::Upvalue::Copy(copy) => {
                            write!(self.output, "(copy) {}", copy)?;
                        }
                        crate::Upvalue::Ref(lref) => {
                            write!(self.output, "(ref) {}", lref)?;
                        }
                    }
                    if it.peek().is_some() {
                        write!(self.output, ", ")?;
                    }
                }
                writeln!(self.output)?;
            }
            self.indentation_level -= 1;

            self.format_block(&function.body)?;
            writeln!(self.output)?;
            self.indent()
        } else {
            write!(self.output, " ")
        }
    }

	pub(crate) fn format_closure(&mut self, closure: &Closure) -> fmt::Result {
		write!(self.output, "function(")?;
		self.format_closure_parameters(closure)?;
		write!(self.output, ")")?;
		self.format_function_name(closure)?;
		self.format_closure_body(closure)?;
		write!(self.output, "end")
	}

	fn format_named_function(&mut self, name: &LValue, closure: &Closure) -> fmt::Result {
		write!(self.output, "function {}(", name)?;
		self.format_closure_parameters(closure)?;
		write!(self.output, ")")?;
		self.format_function_name(closure)?;
		self.format_closure_body(closure)?;
		write!(self.output, "end")
	}

    fn format_rvalue(&mut self, rvalue: &RValue) -> fmt::Result {
        match rvalue {
            RValue::Select(Select::Call(call)) | RValue::Call(call) => self.format_call(call),
            RValue::Select(Select::MethodCall(method_call)) | RValue::MethodCall(method_call) => {
                self.format_method_call(method_call)
            }
            RValue::Table(table) => self.format_table(table),
            RValue::Index(index) => self.format_index(index),
            RValue::Unary(unary) => self.format_unary(unary),
            RValue::Binary(binary) => self.format_binary(binary),
            RValue::Closure(closure) => self.format_closure(closure),
            RValue::Literal(Literal::Number(n)) if n.is_infinite() => {
                // TODO: only insert parentheses when necessary
                write!(self.output, "(")?;
                self.format_binary(&Binary::new(
                    Literal::Number(if n.is_sign_positive() { 1.0 } else { -1.0 }).into(),
                    Literal::Number(0.0).into(),
                    BinaryOperation::Div,
                ))?;
                write!(self.output, ")")
            }
            RValue::Literal(Literal::Number(n)) if n.is_nan() => {
                // TODO: check that nan is appropriate for platform
                // assert_eq!(n.to_bits(), 0x7ff8000000000000);
                // TODO: only insert parentheses when necessary
                write!(self.output, "(")?;
                self.format_binary(&Binary::new(
                    Literal::Number(0.0).into(),
                    Literal::Number(0.0).into(),
                    BinaryOperation::Div,
                ))?;
                write!(self.output, ")")
            }
            _ => write!(self.output, "{}", rvalue),
        }
    }

    fn format_arg_list(&mut self, list: &[RValue]) -> fmt::Result {
        for (index, rvalue) in list.iter().enumerate() {
            if index + 1 == list.len() {
                let wrap = matches!(rvalue, RValue::Select(_));
                if wrap {
                    write!(self.output, "(")?;
                }
                self.format_rvalue(rvalue)?;
                if wrap {
                    write!(self.output, ")")?;
                }
            } else {
                self.format_rvalue(rvalue)?;
                write!(self.output, ", ")?;
            }
        }
        Ok(())
    }
    pub(crate) fn is_valid_name(name: &[u8]) -> bool {
        if name.is_empty()
            || !name
            .iter()
            .enumerate()
            .all(|(i, &c)| (i != 0 && c.is_ascii_digit()) || c.is_ascii_alphabetic() || c == b'_')
        {
            return false;
        }
        // TODO: Consider adding "goto" to reserved keywords
        const RESERVED_KEYWORDS: &[&str] = &[
            "and", "break", "do", "else", "elseif", "end", "false", "for", "function", "if", "in",
            "local", "nil", "not", "or", "repeat", "return", "then", "true", "until", "while",
        ];

        let name_str = std::str::from_utf8(name).unwrap_or("");
        if RESERVED_KEYWORDS.contains(&name_str) {
            return false;
        }
        return true;
    }

    // TODO: PERF: Cow like from_utf8_lossy
    pub(crate) fn escape_string(string: &[u8]) -> Cow<'_, str> {
        let mut owned: Option<String> = None;
        let mut iter = string.iter().enumerate().peekable();
        while let Some((i, &c)) = iter.next() {
            if c == b' ' || (c.is_ascii_graphic() && c != b'\\' && c != b'\'' && c != b'\"') {
                if let Some(owned) = &mut owned {
                    owned.push(c as char);
                }
            } else {
                if owned.is_none() {
                    // TODO: PERF: unchecked?
                    owned = Some(std::str::from_utf8(&string[..i]).unwrap().to_string());
                    // TODO: do we want to be multiplying by 2 here?
                    // TODO: PERF: String::with_capacity + push_str to avoid an allocation
                    owned.as_mut().unwrap().reserve((string.len() - i) * 2);
                }
                let owned = owned.as_mut().unwrap();
                match c {
                    b'\n' => owned.push_str(r"\n"),
                    b'\r' => owned.push_str(r"\r"),
                    b'\t' => owned.push_str(r"\t"),
                    b'\"' => owned.push_str(r#"\""#),
                    b'\'' => owned.push_str(r"\'"),
                    b'\\' => owned.push_str(r"\\"),
                    12 => owned.push_str(r"\f"),
                    _ => {
                        let printed = c.to_string();
                        owned.push('\\');
                        if printed.len() != 3
                            && let Some((_, next)) = iter.peek()
                            && next.is_ascii_digit()
                        {
                            owned.extend(iter::repeat('0').take(3 - printed.len()));
                        }
                        owned.push_str(&printed);
                    }
                };
            }
        }
        if let Some(owned) = owned {
            owned.into()
        } else {
            // TODO: PERF: unchecked?
            std::str::from_utf8(string).unwrap().into()
        }
    }

    pub(crate) fn format_index(&mut self, index: &Index) -> fmt::Result {
        let wrap = Self::should_wrap_left_rvalue(&index.left);
        if wrap {
            write!(self.output, "(")?;
        }
        self.format_rvalue(&index.left)?;
        if wrap {
            write!(self.output, ")")?;
        }

        match index.right.as_ref() {
            RValue::Literal(super::Literal::String(field)) if Self::is_valid_name(field) => {
                write!(self.output, ".{}", std::str::from_utf8(field).unwrap())
            }
            _ => {
                write!(self.output, "[")?;
                self.format_rvalue(&index.right)?;
                write!(self.output, "]")
            }
        }
    }

    pub(crate) fn format_call(&mut self, call: &Call) -> fmt::Result {
        let wrap = Self::should_wrap_left_rvalue(&call.value);
        if wrap {
            write!(self.output, "(")?;
        }
        self.format_rvalue(&call.value)?;
        if wrap {
            write!(self.output, ")")?;
        }

        write!(self.output, "(")?;
        self.format_arg_list(&call.arguments)?;
        write!(self.output, ")")
    }

    pub(crate) fn format_method_call(&mut self, method_call: &MethodCall) -> fmt::Result {
        // `obj:with space()` is not Luau. Compilers only use `:` with real names,
        // but obfuscated bytecode may not.
        if !Self::is_valid_name(method_call.method.as_bytes()) {
            let object = (*method_call.value).clone();
            let key = Literal::String(method_call.method.clone().into_bytes());
            let mut arguments = vec![object.clone()];
            arguments.extend(method_call.arguments.iter().cloned());
            let callee = Index::new(object, key.into());
            return self.format_call(&Call::new(callee.into(), arguments));
        }
        let wrap = Self::should_wrap_left_rvalue(&method_call.value);
        if wrap {
            write!(self.output, "(")?;
        }
        self.format_rvalue(&method_call.value)?;
        if wrap {
            write!(self.output, ")")?;
        }

        write!(self.output, ":{}", method_call.method)?;

        write!(self.output, "(")?;
        self.format_arg_list(&method_call.arguments)?;
        write!(self.output, ")")
    }

    pub(crate) fn format_if(&mut self, r#if: &If) -> fmt::Result {
        write!(self.output, "if ")?;

        self.format_rvalue(&r#if.condition)?;

        writeln!(self.output, " then")?;

        let then_block = r#if.then_block.lock();
        if !then_block.is_empty() {
            self.format_block(&then_block)?;
            writeln!(self.output)?;
        }

        let else_block = r#if.else_block.lock();
        if !else_block.is_empty() {
            self.indent()?;
            if let Some(else_if) = else_block.iter().exactly_one().ok().and_then(|s| s.as_if()) {
                write!(self.output, "else")?;
                return self.format_if(else_if);
            }
            writeln!(self.output, "else")?;
            self.format_block(&else_block)?;
            writeln!(self.output)?;
        }

        self.indent()?;
        write!(self.output, "end")
    }

    pub(crate) fn format_assign(&mut self, assign: &Assign) -> fmt::Result {
        if assign.prefix {
            write!(self.output, "local ")?;
        }

        if assign.left.len() == 1
            && assign.right.len() == 1
            && let RValue::Closure(closure) = &assign.right[0]
        {
            let left = &assign.left[0];
            if assign.prefix || left.as_global().is_some() || {
                if let LValue::Index(index) = &left {
                    let mut index = index;
                    let mut valid = true;
                    loop {
                        if let deref!(RValue::Literal(Literal::String(key))) = &index.right
                            && Self::is_valid_name(key)
                        {
                            match index.left {
                                deref!(RValue::Index(ref i)) => {
                                    index = i;
                                    continue;
                                }
                                deref!(RValue::Global(_)) | deref!(RValue::Local(_)) => {}
                                _ => valid = false,
                            }
                        } else {
                            valid = false;
                        }
                        break;
                    }
                    valid
                } else {
                    false
                }
            } {
                return self.format_named_function(left, closure);
            }
        }

        for (i, lvalue) in assign.left.iter().enumerate() {
            if i != 0 {
                write!(self.output, ", ")?;
            }
            self.format_lvalue(lvalue)?;
        }

        if !assign.right.is_empty() {
            write!(self.output, " = ")?;
        } else {
            assert!(assign.prefix);
        }

        // TODO: REFACTOR: move to format_rvalue_list function
        for (i, rvalue) in assign.right.iter().enumerate() {
            if i != 0 {
                write!(self.output, ", ")?;
            }
            self.format_rvalue(rvalue)?;
        }

        if assign.parallel {
            write!(self.output, " -- parallel")?;
        }

        Ok(())
    }

    pub(crate) fn format_while(&mut self, r#while: &While) -> fmt::Result {
        write!(self.output, "while ")?;

        self.format_rvalue(&r#while.condition)?;

        writeln!(self.output, " do")?;

        self.format_block(&r#while.block.lock())?;
        writeln!(self.output)?;
        self.indent()?;
        write!(self.output, "end")
    }

    pub(crate) fn format_repeat(&mut self, r#repeat: &Repeat) -> fmt::Result {
        writeln!(self.output, "repeat")?;
        self.format_block(&repeat.block.lock())?;
        writeln!(self.output)?;
        self.indent()?;

        write!(self.output, "until ")?;

        self.format_rvalue(&repeat.condition)
    }

    pub(crate) fn format_numeric_for(&mut self, numeric_for: &NumericFor) -> fmt::Result {
        write!(self.output, "for {} = ", numeric_for.counter)?;
        self.format_rvalue(&numeric_for.initial)?;
        write!(self.output, ", ")?;
        self.format_rvalue(&numeric_for.limit)?;
        let skip_step = if let RValue::Literal(Literal::Number(n)) = numeric_for.step {
            n == 1.0
        } else {
            false
        };
        if !skip_step {
            write!(self.output, ", ")?;
            self.format_rvalue(&numeric_for.step)?;
        }
        writeln!(self.output, " do")?;
        self.format_block(&numeric_for.block.lock())?;
        writeln!(self.output)?;
        self.indent()?;
        write!(self.output, "end")
    }

    pub(crate) fn format_generic_for(&mut self, generic_for: &GenericFor) -> fmt::Result {
        write!(
            self.output,
            "for {} in ",
            generic_for.res_locals.iter().join(", ")
        )?;
        for (i, rvalue) in generic_for
            .right
            .iter()
            .enumerate()
            .rev()
            .skip_while(|(i, v)| *i != 0 && matches!(v, RValue::Literal(Literal::Nil)))
            .map(|(_, x)| x)
            .collect_vec()
            .iter()
            .rev()
            .enumerate()
        {
            if i != 0 {
                write!(self.output, ", ")?;
            }
            self.format_rvalue(rvalue)?;
        }
        writeln!(self.output, " do")?;
        self.format_block(&generic_for.block.lock())?;
        writeln!(self.output)?;
        self.indent()?;
        write!(self.output, "end")
    }

    pub(crate) fn format_return(&mut self, r#return: &Return) -> fmt::Result {
        write!(self.output, "return")?;
        for (i, rvalue) in r#return.values.iter().enumerate() {
            if i == 0 {
                write!(self.output, " ")?;
            } else {
                write!(self.output, ", ")?;
            }
            self.format_rvalue(rvalue)?;
        }

        Ok(())
    }

    fn format_statement(&mut self, statement: &Statement) -> fmt::Result {
        self.indent()?;

        match statement {
            Statement::Assign(assign) => self.format_assign(assign),
            Statement::If(r#if) => self.format_if(r#if),
            Statement::While(r#while) => self.format_while(r#while),
            Statement::Repeat(repeat) => self.format_repeat(repeat),
            Statement::NumericFor(numeric_for) => self.format_numeric_for(numeric_for),
            Statement::GenericFor(generic_for) => self.format_generic_for(generic_for),
            Statement::Call(call) => self.format_call(call),
            Statement::MethodCall(method_call) => self.format_method_call(method_call),
            Statement::Return(r#return) => self.format_return(r#return),
            _ => write!(self.output, "{}", statement),
        }
    }
}
