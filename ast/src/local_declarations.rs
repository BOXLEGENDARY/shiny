use std::collections::BTreeMap;

use shiny_core::VecIntersect;
use shiny_core::ByAddress;
use shiny_core::{IndexMap, IndexSet};
use shiny_core::Itertools;
use shiny_core::Mutex;
use shiny_graph::{
    algo::dominators::simple_fast,
    prelude::{DiGraph, NodeIndex},
    Direction,
};
use shiny_core::{FxHashMap, FxHashSet};
use shiny_core::Arc;

use crate::{Assign, Block, LocalRw, RcLocal, Statement};

#[derive(Default)]
pub struct LocalDeclarer {
    block_to_node: FxHashMap<ByAddress<Arc<Mutex<Block>>>, NodeIndex>,
    graph: DiGraph<(Option<Arc<Mutex<Block>>>, usize), ()>,
    local_usages: IndexMap<RcLocal, FxHashMap<NodeIndex, usize>>,
    // reads only widen the scope of a local that is also written
    local_reads: FxHashMap<RcLocal, FxHashMap<NodeIndex, usize>>,
    // the `for` bodies in which a local is already declared by the statement
    loop_bodies: FxHashMap<RcLocal, Vec<NodeIndex>>,
    declarations: FxHashMap<ByAddress<Arc<Mutex<Block>>>, BTreeMap<usize, IndexSet<RcLocal>>>,
}

impl LocalDeclarer {
    fn visit(&mut self, block: Arc<Mutex<Block>>, stat_index: usize) -> NodeIndex {
        let node = self.graph.add_node((Some(block.clone()), stat_index));
        self.block_to_node.insert(block.clone().into(), node);
        for (stat_index, stat) in block.lock().iter().enumerate() {
            // for loops already declare their own locals :)
            if !matches!(stat, Statement::GenericFor(_) | Statement::NumericFor(_)) {
                // we only visit locals written because locals are guaranteed to be written
                // before they are read.
                // TODO: move to seperate function and visit breadth-first?
                for local in stat.values_written() {
                    self.local_usages
                        .entry(local.clone())
                        .or_default()
                        .entry(node)
                        .or_insert(stat_index);
                }
            }
            // the condition of `repeat ... until` is evaluated inside the body
            if !matches!(stat, Statement::Repeat(_)) {
                for local in stat.values_read() {
                    self.add_read(local, node, stat_index);
                }
            }
            match stat {
                Statement::If(r#if) => {
                    let if_node = self.graph.add_node((None, stat_index));
                    self.graph.add_edge(node, if_node, ());
                    let then_node = self.visit(r#if.then_block.clone(), stat_index);
                    self.graph.add_edge(if_node, then_node, ());
                    let else_node = self.visit(r#if.else_block.clone(), stat_index);
                    self.graph.add_edge(if_node, else_node, ());
                }
                Statement::While(r#while) => {
                    let child = self.visit(r#while.block.clone(), stat_index);
                    self.graph.add_edge(node, child, ());
                }
                Statement::Repeat(repeat) => {
                    let child = self.visit(r#repeat.block.clone(), stat_index);
                    self.graph.add_edge(node, child, ());
                    let body_len = repeat.block.lock().len();
                    for local in stat.values_read() {
                        self.add_read(local, child, body_len);
                    }
                }
                Statement::NumericFor(numeric_for) => {
                    let child = self.visit(r#numeric_for.block.clone(), stat_index);
                    self.graph.add_edge(node, child, ());
                    let counter = numeric_for.counter.clone();
                    self.loop_bodies.entry(counter).or_default().push(child);
                }
                Statement::GenericFor(generic_for) => {
                    let child = self.visit(r#generic_for.block.clone(), stat_index);
                    self.graph.add_edge(node, child, ());
                    for local in &generic_for.res_locals {
                        self.loop_bodies.entry(local.clone()).or_default().push(child);
                    }
                }
                _ => {}
            }
        }
        node
    }

    fn add_read(&mut self, local: &RcLocal, node: NodeIndex, stat_index: usize) {
        let first = self
            .local_reads
            .entry(local.clone())
            .or_default()
            .entry(node)
            .or_insert(stat_index);
        *first = (*first).min(stat_index);
    }

    pub fn declare_locals(
        mut self,
        root_block: Arc<Mutex<Block>>,
        locals_to_ignore: &FxHashSet<RcLocal>,
    ) {
        let root_node = self.visit(root_block, 0);
        let dominators = simple_fast(&self.graph, root_node);
        for (local, mut usages) in self.local_usages {
            if locals_to_ignore.contains(&local) {
                continue;
            }
            if let Some(bodies) = self.loop_bodies.get(&local) {
                // e.g. `for i = 1, n do i = i + 1 end`: only uses outside of the
                // loop need a declaration
                usages.retain(|&node, _| {
                    !dominators
                        .dominators(node)
                        .unwrap()
                        .any(|dominator| bodies.contains(&dominator))
                });
                if usages.is_empty() {
                    continue;
                }
            } else {
                for (node, stat_index) in self.local_reads.remove(&local).unwrap_or_default() {
                    let first = usages.entry(node).or_insert(stat_index);
                    *first = (*first).min(stat_index);
                }
            }
            let (mut node, mut first_stat_index) = if usages.len() == 1 {
                usages.into_iter().next().unwrap()
            } else {
                let node_dominators = usages
                    .keys()
                    .map(|&n| dominators.dominators(n).unwrap().collect_vec())
                    .collect_vec();
                let mut dom_iter = node_dominators.iter().cloned();
                let mut common_dominators = dom_iter.next().unwrap();
                for node_dominators in dom_iter {
                    common_dominators = common_dominators.intersect(node_dominators);
                }
                let common_dominator = common_dominators[0];
                // Declare at the earliest statement of that block which either
                // uses the local itself or leads to a nested block that does.
                let own = usages.get(&common_dominator).copied();
                let nested = self
                    .graph
                    .neighbors_directed(common_dominator, Direction::Outgoing)
                    .filter(|child| node_dominators.iter().any(|d| d.contains(child)))
                    .map(|child| self.graph.node_weight(child).unwrap().1)
                    .min();
                let first_stat_index = own.into_iter().chain(nested).min().unwrap();
                (common_dominator, first_stat_index)
            };
            while let (block, parent_stat_index) = self.graph.node_weight(node).unwrap()
                && block.is_none()
            {
                let parent = self
                    .graph
                    .neighbors_directed(node, Direction::Incoming)
                    .exactly_one()
                    .unwrap();
                (node, first_stat_index) = (parent, *parent_stat_index);
            }
            let block = self
                .graph
                .node_weight(node)
                .unwrap()
                .0
                .as_ref()
                .unwrap()
                .clone();
            self.declarations
                .entry(block.into())
                .or_default()
                .entry(first_stat_index)
                .or_default()
                .insert(local);
        }

        for (ByAddress(block), declarations) in self.declarations {
            let mut block = block.lock();
            for (stat_index, mut locals) in declarations.into_iter().rev() {
                match &mut block[stat_index] {
                    Statement::Assign(assign)
                        if assign
                            .left
                            .iter()
                            .all(|l| l.as_local().is_some_and(|l| locals.contains(l))) =>
                    {
                        locals.retain(|l| {
                            !assign
                                .left
                                .iter()
                                .any(|left| left.as_local() == Some(l))
                        });
                        assign.prefix = true;
                    }
                    _ => {}
                }
                if !locals.is_empty() {
                    let mut declaration =
                        Assign::new(locals.into_iter().map(|l| l.into()).collect_vec(), vec![]);
                    declaration.prefix = true;
                    block.insert(stat_index, declaration.into());
                }
            }
        }
    }
}
