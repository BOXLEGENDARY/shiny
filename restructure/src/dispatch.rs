use ast::{LocalRw, Reduce, SideEffects};
use cfg::function::Function;
use shiny_core::{Arc, FxHashMap, FxHashSet, IndexMap, IndexSet, Mutex};
use shiny_graph::{algo::dominators::simple_fast, stable_graph::NodeIndex};

/// Exit code of a `break` out of a `for` body. Jump targets count up from it.
const BREAK_CODE: usize = 1;

/// A way out of the region being generated (the function or a `for` body).
#[derive(Clone, PartialEq, Eq, Hash)]
enum Exit {
    /// Falls off the end of the region.
    End,
    /// `break` out of the `for` loop whose body is the region.
    Break,
    /// Jump to a block of an enclosing region.
    Outer(NodeIndex),
}

#[derive(Clone)]
enum Tail {
    Jump(usize),
    Branch(ast::RValue, Box<Node>, Box<Node>),
    Return(ast::Statement),
    Leave(Exit),
    /// Carries on with what follows the enclosing [`Tail::Seq`].
    Fall,
    /// The first node, then the second wherever the first one falls through.
    Seq(Box<Node>, Box<Node>),
}

/// Straight-line statements followed by a transfer of control.
#[derive(Clone)]
struct Node {
    statements: Vec<ast::Statement>,
    tail: Tail,
}

impl Node {
    fn new(statements: Vec<ast::Statement>, tail: Tail) -> Self {
        Self { statements, tail }
    }

    fn empty() -> Self {
        Self::new(Vec::new(), Tail::Leave(Exit::End))
    }

    fn for_each_jump(&mut self, f: &mut impl FnMut(&mut usize)) {
        match &mut self.tail {
            Tail::Jump(target) => f(target),
            Tail::Branch(_, first, second) | Tail::Seq(first, second) => {
                first.for_each_jump(f);
                second.for_each_jump(f);
            }
            Tail::Return(_) | Tail::Leave(_) | Tail::Fall => {}
        }
    }

    /// The jumps after which nothing else of this node would run.
    fn for_each_last_jump(&mut self, f: &mut impl FnMut(&mut Tail)) {
        match &mut self.tail {
            Tail::Jump(_) => f(&mut self.tail),
            Tail::Branch(_, then_node, else_node) => {
                then_node.for_each_last_jump(f);
                else_node.for_each_last_jump(f);
            }
            Tail::Seq(_, second) => second.for_each_last_jump(f),
            Tail::Return(_) | Tail::Leave(_) | Tail::Fall => {}
        }
    }

    fn jumps(&mut self) -> Vec<usize> {
        let mut jumps = Vec::new();
        self.for_each_jump(&mut |target| jumps.push(*target));
        jumps
    }

    /// Whether the node is a short way out that is cheaper to copy than to share.
    fn is_small_exit(&self) -> bool {
        matches!(self.tail, Tail::Return(_) | Tail::Leave(_))
            && self.statements.len() <= 2
            && self.statements.iter().all(is_copyable)
            && !matches!(&self.tail, Tail::Return(statement) if !is_copyable(statement))
    }
}

/// A copy of a statement shares closures with the original, so only plain
/// assignments and returns are copied.
fn is_copyable(statement: &ast::Statement) -> bool {
    fn is_plain(value: &ast::RValue) -> bool {
        matches!(
            value,
            ast::RValue::Local(_) | ast::RValue::Global(_) | ast::RValue::Literal(_)
        )
    }
    match statement {
        ast::Statement::Assign(assign) => {
            assign
                .left
                .iter()
                .all(|left| !matches!(left, ast::LValue::Index(_)))
                && assign.right.iter().all(is_plain)
        }
        ast::Statement::Return(statement) => statement.values.iter().all(is_plain),
        _ => false,
    }
}

fn local_named(name: &str) -> ast::RcLocal {
    let local = ast::RcLocal::default();
    local.0 .0.lock().0 = Some(format!("{}{name}", ast::name_locals::NAME_HINT));
    local
}

fn assign(local: &ast::RcLocal, value: ast::RValue) -> ast::Statement {
    ast::Assign::new(vec![ast::LValue::Local(local.clone())], vec![value]).into()
}

fn number(value: usize) -> ast::RValue {
    ast::Literal::Number(value as f64).into()
}

fn equals(local: &ast::RcLocal, value: usize) -> ast::RValue {
    ast::Binary::new(
        local.clone().into(),
        number(value),
        ast::BinaryOperation::Equal,
    )
    .into()
}

fn block_of(statements: Vec<ast::Statement>) -> ast::Block {
    statements.into()
}

fn nested_blocks(statement: &ast::Statement) -> Vec<Arc<Mutex<ast::Block>>> {
    match statement {
        ast::Statement::If(s) => vec![s.then_block.clone(), s.else_block.clone()],
        ast::Statement::While(s) => vec![s.block.clone()],
        ast::Statement::Repeat(s) => vec![s.block.clone()],
        ast::Statement::NumericFor(s) => vec![s.block.clone()],
        ast::Statement::GenericFor(s) => vec![s.block.clone()],
        _ => Vec::new(),
    }
}

fn referenced_locals(statement: &ast::Statement, locals: &mut FxHashSet<ast::RcLocal>) {
    locals.extend(statement.values().into_iter().cloned());
    for block in nested_blocks(statement) {
        for statement in &block.lock().0 {
            referenced_locals(statement, locals);
        }
    }
}

/// How the states of one dispatch loop use locals.
#[derive(Default)]
struct Usage {
    states: IndexMap<ast::RcLocal, FxHashSet<usize>>,
    written: FxHashSet<ast::RcLocal>,
    // read before being written in some state: the value comes from elsewhere
    exposed: FxHashSet<ast::RcLocal>,
    loop_locals: FxHashSet<ast::RcLocal>,
}

impl Usage {
    fn read(
        &mut self,
        locals: Vec<&ast::RcLocal>,
        state: usize,
        defined: &FxHashSet<ast::RcLocal>,
    ) {
        for local in locals {
            self.states.entry(local.clone()).or_default().insert(state);
            if !defined.contains(local) {
                self.exposed.insert(local.clone());
            }
        }
    }

    fn statements(
        &mut self,
        statements: &[ast::Statement],
        state: usize,
        defined: &mut FxHashSet<ast::RcLocal>,
    ) {
        for statement in statements {
            match statement {
                ast::Statement::NumericFor(s) => {
                    self.loop_locals.insert(s.counter.clone());
                }
                ast::Statement::GenericFor(s) => {
                    self.loop_locals.extend(s.res_locals.iter().cloned());
                }
                _ => {}
            }
            self.read(statement.values_read(), state, defined);
            for block in nested_blocks(statement) {
                self.statements(&block.lock().0, state, &mut defined.clone());
            }
            for local in statement.values_written() {
                self.states.entry(local.clone()).or_default().insert(state);
                self.written.insert(local.clone());
                defined.insert(local.clone());
            }
        }
    }

    fn node(&mut self, node: &Node, state: usize, defined: &mut FxHashSet<ast::RcLocal>) {
        self.statements(&node.statements, state, defined);
        match &node.tail {
            Tail::Branch(condition, then_node, else_node) => {
                self.read(condition.values_read(), state, defined);
                self.node(then_node, state, &mut defined.clone());
                self.node(else_node, state, &mut defined.clone());
            }
            Tail::Return(statement) => self.read(statement.values_read(), state, defined),
            Tail::Seq(first, second) => {
                self.node(first, state, &mut defined.clone());
                self.node(second, state, &mut defined.clone());
            }
            Tail::Jump(_) | Tail::Leave(_) | Tail::Fall => {}
        }
    }
}

struct ForLoop {
    body: NodeIndex,
    exit: NodeIndex,
    /// Blocks of the body, empty when it does nothing but leave the loop.
    blocks: FxHashSet<NodeIndex>,
    /// Block holding the `for` preparation, and the statement itself.
    init: (NodeIndex, ast::Statement),
    next: ast::Statement,
}

struct Dispatcher<'a> {
    function: Function,
    // parameters and upvalues: declared outside the function body
    external: &'a FxHashSet<ast::RcLocal>,
    loops: FxHashMap<NodeIndex, ForLoop>,
    /// The `for` header whose body directly contains each block.
    owners: FxHashMap<NodeIndex, NodeIndex>,
    exit_codes: FxHashMap<NodeIndex, usize>,
    reachable: FxHashSet<NodeIndex>,
}

impl Dispatcher<'_> {
    fn find_loops(&mut self) -> Option<()> {
        let entry = (*self.function.entry())?;
        let dominators = simple_fast(self.function.graph(), entry);
        let reachable = self
            .function
            .graph()
            .node_indices()
            .filter(|&node| dominators.dominators(node).is_some())
            .collect::<Vec<_>>();
        self.reachable = reachable.iter().copied().collect();

        for &header in &reachable {
            let next = match self.function.block(header)?.last() {
                Some(
                    statement @ (ast::Statement::NumForNext(_) | ast::Statement::GenericForNext(_)),
                ) => statement.clone(),
                _ => continue,
            };
            let (then_edge, else_edge) = self.function.conditional_edges(header)?;
            let (body, exit) = (then_edge.target(), else_edge.target());

            let blocks = if body == header || body == exit {
                FxHashSet::default()
            } else {
                reachable
                    .iter()
                    .copied()
                    .filter(|&node| {
                        dominators
                            .dominators(node)
                            .is_some_and(|mut d| d.any(|d| d == body))
                    })
                    .collect::<FxHashSet<_>>()
            };
            // the body has to be a region that is only entered through the header
            if blocks.contains(&header)
                || blocks.contains(&exit)
                || (body != header
                    && body != exit
                    && self
                        .function
                        .predecessor_blocks(body)
                        .any(|p| p != header && !blocks.contains(&p)))
            {
                return None;
            }

            let is_numeric = matches!(next, ast::Statement::NumForNext(_));
            let mut inits = Vec::new();
            for predecessor in self.function.predecessor_blocks(header) {
                if predecessor == header || blocks.contains(&predecessor) {
                    continue;
                }
                let init = self.function.block(predecessor)?.iter().rev().find(|s| {
                    if is_numeric {
                        matches!(s, ast::Statement::NumForInit(_))
                    } else {
                        matches!(s, ast::Statement::GenericForInit(_))
                    }
                });
                if let Some(init) = init {
                    inits.push((predecessor, init.clone()));
                }
            }
            if inits.len() != 1 {
                return None;
            }
            self.loops.insert(
                header,
                ForLoop {
                    body,
                    exit,
                    blocks,
                    init: inits.pop()?,
                    next,
                },
            );
        }

        // bodies nest, so the innermost loop of a block is the smallest one
        for &node in &reachable {
            let owner = self
                .loops
                .iter()
                .filter(|(_, l)| l.blocks.contains(&node))
                .min_by_key(|(_, l)| l.blocks.len())
                .map(|(&header, _)| header);
            if let Some(owner) = owner {
                self.owners.insert(node, owner);
            }
        }
        Some(())
    }

    /// Statements of a loop header that run each time it is reached.
    fn header_statements(&self, header: NodeIndex) -> Vec<ast::Statement> {
        let block = self.function.block(header).unwrap();
        block[..block.len() - 1].to_vec()
    }

    fn exit_code(&mut self, target: NodeIndex) -> usize {
        let next = BREAK_CODE + 1 + self.exit_codes.len();
        *self.exit_codes.entry(target).or_insert(next)
    }

    /// Whether `region` is `outer` or nested inside of it.
    fn encloses(&self, outer: Option<NodeIndex>, mut region: Option<NodeIndex>) -> bool {
        loop {
            if region == outer {
                return true;
            }
            match region {
                Some(header) => region = self.owners.get(&header).copied(),
                None => return false,
            }
        }
    }

    /// The transfer of control along an edge to `target` from the region of
    /// `owner`, whose blocks are numbered by `states`.
    fn edge(
        &self,
        owner: Option<NodeIndex>,
        states: &FxHashMap<NodeIndex, usize>,
        target: NodeIndex,
    ) -> Option<Node> {
        if let Some(header) = owner {
            if target == header {
                // `continue`
                return Some(Node::new(
                    self.header_statements(header),
                    Tail::Leave(Exit::End),
                ));
            }
            if target == self.loops[&header].exit {
                return Some(Node::new(Vec::new(), Tail::Leave(Exit::Break)));
            }
        }
        if let Some(&state) = states.get(&target) {
            return Some(Node::new(Vec::new(), Tail::Jump(state)));
        }
        let region = self.owners.get(&target).copied();
        (region != owner && self.encloses(region, owner))
            .then(|| Node::new(Vec::new(), Tail::Leave(Exit::Outer(target))))
    }

    fn node(
        &mut self,
        owner: Option<NodeIndex>,
        states: &FxHashMap<NodeIndex, usize>,
        node: NodeIndex,
    ) -> Option<Node> {
        let mut statements = self.function.block(node)?.0.clone();
        if self.loops.contains_key(&node) {
            return self.for_node(owner, states, node);
        }
        // preparations become part of their `for` statement
        statements.retain(|s| {
            !matches!(
                s,
                ast::Statement::NumForInit(_) | ast::Statement::GenericForInit(_)
            )
        });

        if let Some((then_edge, else_edge)) = self.function.conditional_edges(node) {
            let (then_target, else_target) = (then_edge.target(), else_edge.target());
            let ast::Statement::If(r#if) = statements.pop()? else {
                return None;
            };
            let then_node = self.edge(owner, states, then_target)?;
            let else_node = self.edge(owner, states, else_target)?;
            return Some(Node::new(
                statements,
                Tail::Branch(r#if.condition, Box::new(then_node), Box::new(else_node)),
            ));
        }

        let mut successors = self.function.successor_blocks(node);
        match (successors.next(), successors.next()) {
            (Some(target), None) => {
                let mut next = self.edge(owner, states, target)?;
                statements.append(&mut next.statements);
                Some(Node::new(statements, next.tail))
            }
            (None, _) => {
                let tail = match statements.pop() {
                    Some(last @ ast::Statement::Return(_)) => Tail::Return(last),
                    last => {
                        statements.extend(last);
                        match owner {
                            // the end of the function, from inside a loop
                            Some(_) => Tail::Return(ast::Return::new(Vec::new()).into()),
                            None => Tail::Leave(Exit::End),
                        }
                    }
                };
                Some(Node::new(statements, tail))
            }
            _ => None,
        }
    }

    fn for_node(
        &mut self,
        owner: Option<NodeIndex>,
        states: &FxHashMap<NodeIndex, usize>,
        header: NodeIndex,
    ) -> Option<Node> {
        let mut statements = self.header_statements(header);
        let exit = self.loops[&header].exit;
        let exit_local = local_named("exit");
        let (body, exits) = self.body(header, &exit_local)?;

        let for_loop = &self.loops[&header];
        let statement = match (&for_loop.init.1, &for_loop.next) {
            (ast::Statement::NumForInit(init), ast::Statement::NumForNext(next)) => {
                ast::NumericFor::new(
                    init.counter.1.clone(),
                    init.limit.1.clone(),
                    init.step.1.clone(),
                    next.counter.0.as_local()?.clone(),
                    block_of(body),
                )
                .into()
            }
            (ast::Statement::GenericForInit(init), ast::Statement::GenericForNext(next)) => {
                ast::GenericFor::new(
                    next.res_locals
                        .iter()
                        .map(|l| l.as_local().cloned())
                        .collect::<Option<Vec<_>>>()?,
                    init.0.right.clone(),
                    block_of(body),
                )
                .into()
            }
            _ => return None,
        };
        if !exits.is_empty() {
            statements.push(assign(&exit_local, ast::Literal::Nil.into()));
        }
        statements.push(statement);

        // carry on to wherever the body wanted to go
        let mut tail = self.edge(owner, states, exit)?;
        let targets = exits
            .iter()
            .filter_map(|e| match e {
                Exit::Outer(target) => Some(*target),
                _ => None,
            })
            .collect::<Vec<_>>();
        for target in targets {
            let code = self.exit_code(target);
            tail = Node::new(
                Vec::new(),
                Tail::Branch(
                    equals(&exit_local, code),
                    Box::new(self.edge(owner, states, target)?),
                    Box::new(tail),
                ),
            );
        }
        statements.append(&mut tail.statements);
        Some(Node::new(statements, tail.tail))
    }

    fn body(
        &mut self,
        header: NodeIndex,
        exit_local: &ast::RcLocal,
    ) -> Option<(Vec<ast::Statement>, IndexSet<Exit>)> {
        let for_loop = &self.loops[&header];
        let (body, exit) = (for_loop.body, for_loop.exit);
        if for_loop.blocks.is_empty() {
            let mut statements = Vec::new();
            if body == header {
                statements = self.header_statements(header);
            } else if body == exit {
                statements.push(ast::Break {}.into());
            }
            return Some((statements, IndexSet::new()));
        }
        self.region(Some(header), body, Some(exit_local))
    }

    /// Generates the statements of a region and the ways it is left other than
    /// by reaching its end.
    fn region(
        &mut self,
        owner: Option<NodeIndex>,
        entry: NodeIndex,
        exit_local: Option<&ast::RcLocal>,
    ) -> Option<(Vec<ast::Statement>, IndexSet<Exit>)> {
        // the blocks of this region, without those of nested loop bodies
        let mut members = vec![entry];
        members.extend(self.function.graph().node_indices().filter(|&node| {
            node != entry
                && self.owners.get(&node).copied() == owner
                && self.reachable.contains(&node)
        }));
        let states = members
            .iter()
            .enumerate()
            .map(|(index, &node)| (node, index))
            .collect::<FxHashMap<_, _>>();
        let mut nodes = Vec::with_capacity(members.len());
        for &node in &members {
            nodes.push(self.node(owner, &states, node)?);
        }

        let entry = simplify(&mut nodes);
        // number the remaining states in the order they are first reached
        let mut order = IndexSet::new();
        order.insert(entry);
        let mut next = 0;
        while next < order.len() {
            let state = order[next];
            for target in nodes[state].jumps() {
                order.insert(target);
            }
            next += 1;
        }
        let dispatch = order.len() > 1 || !nodes[entry].jumps().is_empty();

        let mut declared = Vec::new();
        if dispatch {
            let used_outside = self.used_outside(owner);
            let mut usage = Usage::default();
            for (number, &state) in order.iter().enumerate() {
                usage.node(&nodes[state], number, &mut FxHashSet::default());
            }
            declared = usage
                .states
                .iter()
                .filter(|&(local, states)| {
                    usage.written.contains(local)
                        && (states.len() > 1 || usage.exposed.contains(local))
                        && !usage.loop_locals.contains(local)
                        && !self.external.contains(local)
                        && !used_outside.contains(local)
                })
                .map(|(local, _)| local.clone())
                .collect();
        }

        let numbers = order
            .iter()
            .enumerate()
            .map(|(number, &state)| (state, number))
            .collect::<FxHashMap<_, _>>();
        let state_local = local_named("state");
        let mut emit = Emit {
            dispatcher: self,
            numbers: &numbers,
            dispatch,
            state_local: &state_local,
            exit_local,
            exits: IndexSet::new(),
            followed: false,
        };

        if !dispatch {
            let node = std::mem::replace(&mut nodes[entry], Node::empty());
            let statements = emit.node(node);
            return Some((statements, emit.exits));
        }

        let mut states = ast::Block::default();
        for (number, &state) in order.iter().enumerate() {
            let node = std::mem::replace(&mut nodes[state], Node::empty());
            states.0.push(
                ast::If::new(
                    equals(&state_local, number),
                    block_of(emit.node(node)),
                    ast::Block::default(),
                )
                .into(),
            );
        }
        let exits = emit.exits;

        let mut output = Vec::new();
        if !declared.is_empty() {
            let mut declaration = ast::Assign::new(
                declared.into_iter().map(ast::LValue::Local).collect(),
                Vec::new(),
            );
            declaration.prefix = true;
            output.push(declaration.into());
        }
        output.push(
            ast::Comment::new("Shiny cannot understand control flow.".to_string())
                .into(),
        );
        output.push(assign(&state_local, number(0)));
        output.push(ast::While::new(ast::Literal::Boolean(true).into(), states).into());
        if let Some(exit_local) = exit_local
            && !exits.is_empty()
        {
            output.push(
                ast::If::new(
                    exit_local.clone().into(),
                    block_of(vec![ast::Break {}.into()]),
                    ast::Block::default(),
                )
                .into(),
            );
        }
        Some((output, exits))
    }

    /// Locals that are also referenced outside of the body of `owner`.
    fn used_outside(&self, owner: Option<NodeIndex>) -> FxHashSet<ast::RcLocal> {
        let mut locals = FxHashSet::default();
        let Some(header) = owner else {
            return locals;
        };
        let blocks = &self.loops[&header].blocks;
        for (node, block) in self.function.blocks() {
            if !blocks.contains(&node) {
                for statement in &block.0 {
                    referenced_locals(statement, &mut locals);
                }
            }
        }
        locals
    }
}

/// Threads empty jumps, copies small exits and nests every block that has only
/// one predecessor into it. Returns the entry block.
fn simplify(nodes: &mut [Node]) -> usize {
    fn thread(nodes: &[Node], mut state: usize) -> usize {
        let mut seen = FxHashSet::default();
        while let Tail::Jump(next) = nodes[state].tail
            && nodes[state].statements.is_empty()
            && seen.insert(state)
        {
            state = next;
        }
        state
    }
    let targets = (0..nodes.len())
        .map(|state| thread(nodes, state))
        .collect::<Vec<_>>();
    let entry = targets[0];
    for node in nodes.iter_mut() {
        node.for_each_jump(&mut |target| *target = targets[*target]);
    }

    fn copy_exits(node: &mut Node, nodes: &[Node]) {
        match &mut node.tail {
            Tail::Jump(target) if nodes[*target].is_small_exit() => {
                let exit = nodes[*target].clone();
                node.statements.extend(exit.statements);
                node.tail = exit.tail;
            }
            Tail::Branch(_, first, second) | Tail::Seq(first, second) => {
                copy_exits(first, nodes);
                copy_exits(second, nodes);
            }
            _ => {}
        }
    }
    let originals = nodes.to_vec();
    for node in nodes.iter_mut() {
        copy_exits(node, &originals);
    }

    let mut predecessors = vec![0usize; nodes.len()];
    let mut order = vec![entry];
    let mut seen = FxHashSet::default();
    seen.insert(entry);
    let mut next = 0;
    while next < order.len() {
        for target in nodes[order[next]].jumps() {
            predecessors[target] += 1;
            if seen.insert(target) {
                order.push(target);
            }
        }
        next += 1;
    }

    fn nest(node: &mut Node, nodes: &mut [Node], predecessors: &[usize], entry: usize) {
        while let Tail::Jump(target) = node.tail
            && target != entry
            && predecessors[target] == 1
        {
            let next = std::mem::replace(&mut nodes[target], Node::empty());
            node.statements.extend(next.statements);
            node.tail = next.tail;
        }
        if let Tail::Branch(_, first, second) | Tail::Seq(first, second) = &mut node.tail {
            nest(first, nodes, predecessors, entry);
            nest(second, nodes, predecessors, entry);
        }
    }
    let roots = order
        .into_iter()
        .filter(|&state| state == entry || predecessors[state] > 1)
        .collect::<Vec<_>>();
    for &state in &roots {
        let mut node = std::mem::replace(&mut nodes[state], Node::empty());
        nest(&mut node, nodes, &predecessors, entry);
        nodes[state] = node;
    }

    // A join that is only reached from the branches of one `if` can simply
    // follow that `if`, without becoming a state.
    let mut consumed = FxHashSet::default();
    let mut changed = true;
    while changed {
        changed = false;
        for &state in &roots {
            if consumed.contains(&state) {
                continue;
            }
            let mut node = std::mem::replace(&mut nodes[state], Node::empty());
            // the `if` that the node ends with
            let mut last = &mut node;
            while matches!(last.tail, Tail::Seq(..)) {
                let Tail::Seq(_, second) = &mut last.tail else {
                    unreachable!()
                };
                last = second;
            }
            if matches!(last.tail, Tail::Branch(..)) {
                let mut arrivals = IndexMap::<usize, usize>::new();
                last.for_each_last_jump(&mut |tail| {
                    let Tail::Jump(target) = tail else {
                        unreachable!()
                    };
                    *arrivals.entry(*target).or_default() += 1;
                });
                let join = arrivals
                    .iter()
                    .find(|&(&target, &count)| {
                        target != entry && target != state && count == predecessors[target]
                    })
                    .map(|(&target, _)| target);
                if let Some(join) = join {
                    let mut branch = Node::new(Vec::new(), std::mem::replace(&mut last.tail, Tail::Fall));
                    branch.for_each_last_jump(&mut |tail| {
                        if matches!(tail, Tail::Jump(target) if *target == join) {
                            *tail = Tail::Fall;
                        }
                    });
                    let next = std::mem::replace(&mut nodes[join], Node::empty());
                    last.tail = Tail::Seq(Box::new(branch), Box::new(next));
                    consumed.insert(join);
                    changed = true;
                }
            }
            nodes[state] = node;
        }
    }
    entry
}

struct Emit<'a, 'b> {
    /// Set while generating code that something else follows, so that leaving
    /// the region needs a statement even without a dispatch loop.
    followed: bool,
    dispatcher: &'a mut Dispatcher<'b>,
    numbers: &'a FxHashMap<usize, usize>,
    dispatch: bool,
    state_local: &'a ast::RcLocal,
    exit_local: Option<&'a ast::RcLocal>,
    exits: IndexSet<Exit>,
}

impl Emit<'_, '_> {
    fn node(&mut self, node: Node) -> Vec<ast::Statement> {
        let mut statements = node.statements;
        match node.tail {
            Tail::Jump(target) => {
                statements.push(assign(self.state_local, number(self.numbers[&target])));
                statements.push(ast::Continue {}.into());
            }
            Tail::Branch(condition, then_node, else_node) => {
                let then_block = self.node(*then_node);
                let else_block = self.node(*else_node);
                // an empty `if` is only needed for its condition's side effects
                if then_block.is_empty() && else_block.is_empty() && !condition.has_side_effects() {
                    return statements;
                }
                let (condition, then_block, else_block) =
                    if then_block.is_empty() && !else_block.is_empty() {
                        let condition = ast::Unary::new(condition, ast::UnaryOperation::Not)
                            .reduce_condition();
                        (condition, else_block, then_block)
                    } else {
                        (condition, then_block, else_block)
                    };
                statements.push(
                    ast::If::new(condition, block_of(then_block), block_of(else_block)).into(),
                );
            }
            Tail::Return(statement) => statements.push(statement),
            Tail::Fall => {}
            Tail::Seq(first, second) => {
                let followed = std::mem::replace(&mut self.followed, true);
                statements.extend(self.node(*first));
                self.followed = followed;
                statements.extend(self.node(*second));
            }
            Tail::Leave(Exit::End) => {
                if self.dispatch {
                    statements.push(ast::Break {}.into());
                } else if self.followed {
                    statements.push(match self.exit_local {
                        Some(_) => ast::Continue {}.into(),
                        None => ast::Return::new(Vec::new()).into(),
                    });
                }
                // otherwise falling through does the same
            }
            Tail::Leave(exit) => {
                let code = match exit {
                    Exit::Outer(target) => self.dispatcher.exit_code(target),
                    _ => BREAK_CODE,
                };
                if self.dispatch || exit != Exit::Break {
                    if let Some(exit_local) = self.exit_local {
                        statements.push(assign(exit_local, number(code)));
                    }
                    self.exits.insert(exit);
                }
                statements.push(ast::Break {}.into());
            }
        }
        statements
    }
}

/// Copies a function that has not been structured yet, so that structuring one
/// copy leaves the other untouched.
pub(crate) fn duplicate(function: &Function) -> Function {
    let mut copy = function.clone();
    for block in copy.blocks_mut() {
        for statement in &mut block.0 {
            if let ast::Statement::If(r#if) = statement {
                let then_block = r#if.then_block.lock().clone();
                let else_block = r#if.else_block.lock().clone();
                r#if.then_block = Arc::new(Mutex::new(then_block));
                r#if.else_block = Arc::new(Mutex::new(else_block));
            }
        }
    }
    copy
}

/// Generates a function body with a dispatch loop where its control flow joins.
/// Returns `None` for `for` loops that don't have the shape compilers emit.
pub(crate) fn dispatch(
    function: Function,
    external: &FxHashSet<ast::RcLocal>,
) -> Option<ast::Block> {
    let entry = (*function.entry())?;
    let mut dispatcher = Dispatcher {
        function,
        external,
        loops: Default::default(),
        owners: Default::default(),
        exit_codes: Default::default(),
        reachable: Default::default(),
    };
    dispatcher.find_loops()?;
    if dispatcher.owners.contains_key(&entry) {
        return None;
    }
    let (statements, _) = dispatcher.region(None, entry, None)?;
    Some(block_of(statements))
}
