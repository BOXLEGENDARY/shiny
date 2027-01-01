use shiny_core::{FxHashMap, FxHashSet};
use shiny_graph::stable_graph::NodeIndex;

use crate::function::Function;

/// A statement that creates a closure capturing a local by reference.
pub(crate) type Site = (NodeIndex, usize);

/// Captured registers that are still open (shared with a closure and not yet
/// closed by `CLOSEUPVALS`), each with the sites that captured it.
pub(crate) type OpenState = FxHashMap<ast::RcLocal, FxHashSet<Site>>;

/// Which captured registers are open at every point of a function.
///
/// This is a forward data-flow problem that has to be iterated to a fixed
/// point: a capture made inside a loop also reaches the loop header and,
/// through it, the code after the loop.
#[derive(Debug)]
pub(crate) struct UpvaluesOpen<'a> {
    entry_states: FxHashMap<NodeIndex, OpenState>,
    /// Union-find forest. Sites that are open together for one register belong
    /// to the same captured variable.
    parents: FxHashMap<Site, Site>,
    old_locals: &'a FxHashMap<ast::RcLocal, ast::RcLocal>,
}

impl<'a> UpvaluesOpen<'a> {
    pub fn new(function: &Function, old_locals: &'a FxHashMap<ast::RcLocal, ast::RcLocal>) -> Self {
        let mut this = Self {
            entry_states: Default::default(),
            parents: Default::default(),
            old_locals,
        };

        let entry = function.entry().unwrap();
        this.entry_states.insert(entry, OpenState::default());
        let mut worklist = vec![entry];
        while let Some(node) = worklist.pop() {
            let mut state = this.entry_states[&node].clone();
            for (stat_index, statement) in function.block(node).unwrap().iter().enumerate() {
                this.transfer(&mut state, (node, stat_index), statement);
            }
            for successor in function.successor_blocks(node) {
                let mut changed = !this.entry_states.contains_key(&successor);
                let successor_state = this.entry_states.entry(successor).or_default();
                for (register, sites) in &state {
                    let known = successor_state.entry(register.clone()).or_default();
                    for &site in sites {
                        changed |= known.insert(site);
                    }
                }
                if changed {
                    worklist.push(successor);
                }
            }
        }

        let nodes = this.entry_states.keys().copied().collect::<Vec<_>>();
        for node in nodes {
            let mut state = this.entry_states[&node].clone();
            this.merge_sites(&state);
            for (stat_index, statement) in function.block(node).unwrap().iter().enumerate() {
                this.transfer(&mut state, (node, stat_index), statement);
                this.merge_sites(&state);
            }
        }
        this
    }

    pub fn entry_state(&self, node: NodeIndex) -> OpenState {
        self.entry_states.get(&node).cloned().unwrap_or_default()
    }

    /// Applies the effect of the statement at `site` to `state`.
    pub fn transfer(&self, state: &mut OpenState, site: Site, statement: &ast::Statement) {
        // TODO: use traverse rvalues instead
        // this is because the lifter isnt guaranteed to be lifting bytecode
        // it could be lifting lua source code for deobfuscation purposes
        if let ast::Statement::Assign(assign) = statement {
            for upvalue in assign
                .right
                .iter()
                .filter_map(|r| r.as_closure())
                .flat_map(|c| c.upvalues.iter())
            {
                if let ast::Upvalue::Ref(local) = upvalue {
                    let register = self.old_locals[local].clone();
                    state.entry(register).or_default().insert(site);
                }
            }
        } else if let ast::Statement::Close(close) = statement {
            // `Close` is not renamed by SSA construction: it names registers.
            for register in &close.locals {
                state.remove(register);
            }
        }
    }

    /// Identifier of the captured variable `register` currently holds, if any.
    pub fn group(&self, state: &OpenState, register: &ast::RcLocal) -> Option<Site> {
        state
            .get(register)
            .and_then(|sites| sites.iter().next())
            .map(|&site| self.find(site))
    }

    fn find(&self, mut site: Site) -> Site {
        while let Some(&parent) = self.parents.get(&site) {
            site = parent;
        }
        site
    }

    fn merge_sites(&mut self, state: &OpenState) {
        for sites in state.values() {
            let mut sites = sites.iter();
            let Some(&first) = sites.next() else { continue };
            for &other in sites {
                let (a, b) = (self.find(first), self.find(other));
                if a != b {
                    self.parents.insert(b, a);
                }
            }
        }
    }
}
