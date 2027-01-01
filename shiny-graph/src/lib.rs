//! Native replacement for the subset of `petgraph` that Shiny uses.
//!
//! Iteration order is part of the contract, because the decompiler passes were
//! written against `petgraph`:
//! - [`StableDiGraph`] yields neighbors and edges newest-first.
//! - [`DiGraphMap`] yields them in insertion order and holds no parallel edges.

use std::fmt;
use std::hash::Hash;


#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NodeIndex(usize);
impl NodeIndex {
    pub const fn new(index: usize) -> Self { Self(index) }
    pub const fn index(self) -> usize { self.0 }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct EdgeIndex(usize);
impl EdgeIndex {
    pub const fn new(index: usize) -> Self { Self(index) }
    pub const fn index(self) -> usize { self.0 }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Direction { Outgoing, Incoming }
impl Direction { pub const fn reverse(self) -> Self { match self { Self::Outgoing => Self::Incoming, Self::Incoming => Self::Outgoing } } }

#[derive(Clone)]
struct Edge<E> { source: NodeIndex, target: NodeIndex, weight: E }

#[derive(Clone)]
pub struct StableDiGraph<N, E> {
    nodes: Vec<Option<N>>,
    edges: Vec<Option<Edge<E>>>,
    outgoing: Vec<Vec<EdgeIndex>>,
    incoming: Vec<Vec<EdgeIndex>>,
    node_count: usize,
    edge_count: usize,
}

impl<N, E> Default for StableDiGraph<N, E> { fn default() -> Self { Self::new() } }
impl<N, E> fmt::Debug for StableDiGraph<N, E> where N: fmt::Debug, E: fmt::Debug {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("StableDiGraph").field("nodes", &self.node_count).field("edges", &self.edge_count).finish()
    }
}

impl<N, E> StableDiGraph<N, E> {
    pub fn new() -> Self {
        Self { nodes: Vec::new(), edges: Vec::new(), outgoing: Vec::new(), incoming: Vec::new(), node_count: 0, edge_count: 0 }
    }
    pub fn with_capacity(nodes: usize, edges: usize) -> Self {
        Self { nodes: Vec::with_capacity(nodes), edges: Vec::with_capacity(edges), outgoing: Vec::with_capacity(nodes), incoming: Vec::with_capacity(nodes), node_count: 0, edge_count: 0 }
    }
    pub fn add_node(&mut self, weight: N) -> NodeIndex {
        let index = NodeIndex(self.nodes.len());
        self.nodes.push(Some(weight));
        self.outgoing.push(Vec::new());
        self.incoming.push(Vec::new());
        self.node_count += 1;
        index
    }
    pub fn add_edge(&mut self, source: NodeIndex, target: NodeIndex, weight: E) -> EdgeIndex {
        assert!(self.contains_node(source), "edge source is not in graph");
        assert!(self.contains_node(target), "edge target is not in graph");
        let id = EdgeIndex(self.edges.len());
        self.edges.push(Some(Edge { source, target, weight }));
        self.outgoing[source.index()].push(id);
        self.incoming[target.index()].push(id);
        self.edge_count += 1;
        id
    }
    pub fn contains_node(&self, node: NodeIndex) -> bool { self.nodes.get(node.index()).is_some_and(Option::is_some) }
    pub fn node_weight(&self, node: NodeIndex) -> Option<&N> { self.nodes.get(node.index())?.as_ref() }
    pub fn node_weight_mut(&mut self, node: NodeIndex) -> Option<&mut N> { self.nodes.get_mut(node.index())?.as_mut() }
    pub fn edge_weight(&self, edge: EdgeIndex) -> Option<&E> { self.edges.get(edge.index())?.as_ref().map(|edge| &edge.weight) }
    pub fn edge_weight_mut(&mut self, edge: EdgeIndex) -> Option<&mut E> { self.edges.get_mut(edge.index())?.as_mut().map(|edge| &mut edge.weight) }
    pub fn edge_endpoints(&self, edge: EdgeIndex) -> Option<(NodeIndex, NodeIndex)> { let e=self.edges.get(edge.index())?.as_ref()?; Some((e.source,e.target)) }
    pub fn find_edge(&self, source: NodeIndex, target: NodeIndex) -> Option<EdgeIndex> {
        self.outgoing.get(source.index())?.iter().rev().copied().find(|&id| self.edge_endpoints(id).is_some_and(|(_, dst)| dst == target))
    }
    pub fn remove_edge(&mut self, edge: EdgeIndex) -> Option<E> {
        let stored = self.edges.get_mut(edge.index())?.take()?;
        self.outgoing[stored.source.index()].retain(|&id| id != edge);
        self.incoming[stored.target.index()].retain(|&id| id != edge);
        self.edge_count -= 1;
        Some(stored.weight)
    }
    pub fn remove_node(&mut self, node: NodeIndex) -> Option<N> {
        if !self.contains_node(node) { return None; }
        let mut incident = self.outgoing[node.index()].clone();
        incident.extend(self.incoming[node.index()].iter().copied());
        incident.sort_unstable(); incident.dedup();
        for edge in incident { self.remove_edge(edge); }
        self.outgoing[node.index()].clear();
        self.incoming[node.index()].clear();
        self.node_count -= 1;
        self.nodes[node.index()].take()
    }
    pub fn node_indices(&self) -> std::vec::IntoIter<NodeIndex> {
        self.nodes.iter().enumerate().filter_map(|(i,n)| n.as_ref().map(|_| NodeIndex(i))).collect::<Vec<_>>().into_iter()
    }
    pub fn node_identifiers(&self) -> std::vec::IntoIter<NodeIndex> { self.node_indices() }
    pub fn edge_indices(&self) -> std::vec::IntoIter<EdgeIndex> {
        self.edges.iter().enumerate().filter_map(|(i,e)| e.as_ref().map(|_| EdgeIndex(i))).collect::<Vec<_>>().into_iter()
    }
    pub fn node_weights_mut(&mut self) -> impl Iterator<Item = &mut N> { self.nodes.iter_mut().filter_map(Option::as_mut) }
    pub fn edge_weights_mut(&mut self) -> impl Iterator<Item = &mut E> { self.edges.iter_mut().filter_map(Option::as_mut).map(|edge| &mut edge.weight) }
    pub fn node_count(&self) -> usize { self.node_count }
    pub fn edge_count(&self) -> usize { self.edge_count }
    pub fn neighbors_directed(&self, node: NodeIndex, direction: Direction) -> std::vec::IntoIter<NodeIndex> {
        let ids = match direction { Direction::Outgoing => self.outgoing.get(node.index()), Direction::Incoming => self.incoming.get(node.index()) };
        ids.into_iter().flat_map(|ids| ids.iter().rev()).filter_map(|&id| {
            let edge=self.edges.get(id.index())?.as_ref()?;
            Some(match direction { Direction::Outgoing => edge.target, Direction::Incoming => edge.source })
        }).collect::<Vec<_>>().into_iter()
    }
    pub fn neighbors(&self, node: NodeIndex) -> std::vec::IntoIter<NodeIndex> { self.neighbors_directed(node, Direction::Outgoing) }
    pub fn edges_directed(&self, node: NodeIndex, direction: Direction) -> EdgeReferences<'_, E> {
        let ids = match direction { Direction::Outgoing => self.outgoing.get(node.index()), Direction::Incoming => self.incoming.get(node.index()) };
        EdgeReferences { ids: ids.map(|v| v.as_slice()).unwrap_or(&[]).iter().rev(), edges: &self.edges }
    }
    pub fn edges(&self, node: NodeIndex) -> EdgeReferences<'_, E> { self.edges_directed(node, Direction::Outgoing) }
    pub fn index_twice_mut(&mut self, first: EdgeIndex, second: EdgeIndex) -> (&mut E, &mut E) {
        assert_ne!(first, second, "index_twice_mut requires distinct edge indices");
        let a = first.index(); let b = second.index();
        if a < b {
            let (left, right) = self.edges.split_at_mut(b);
            (&mut left[a].as_mut().expect("missing edge").weight, &mut right[0].as_mut().expect("missing edge").weight)
        } else {
            let (left, right) = self.edges.split_at_mut(a);
            (&mut right[0].as_mut().expect("missing edge").weight, &mut left[b].as_mut().expect("missing edge").weight)
        }
    }
}

pub struct EdgeReferences<'a, E> { ids: std::iter::Rev<std::slice::Iter<'a, EdgeIndex>>, edges: &'a [Option<Edge<E>>] }
impl<'a,E> Iterator for EdgeReferences<'a,E> {
    type Item=EdgeReference<'a,E>;
    fn next(&mut self)->Option<Self::Item> {
        while let Some(&id)=self.ids.next() {
            if let Some(edge)=self.edges.get(id.index()).and_then(Option::as_ref) {
                return Some(EdgeReference { id, source:edge.source, target:edge.target, weight:&edge.weight });
            }
        }
        None
    }
}

pub struct EdgeReference<'a,E> { id:EdgeIndex, source:NodeIndex, target:NodeIndex, weight:&'a E }
impl<E> Copy for EdgeReference<'_, E> {}
impl<E> Clone for EdgeReference<'_, E> { fn clone(&self) -> Self { *self } }
impl<'a,E> EdgeReference<'a,E> {
    pub fn id(&self)->EdgeIndex { self.id }
    pub fn source(&self)->NodeIndex { self.source }
    pub fn target(&self)->NodeIndex { self.target }
    pub fn weight(&self)->&'a E { self.weight }
}
impl<E:fmt::Debug> fmt::Debug for EdgeReference<'_,E> {
    fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result { f.debug_struct("EdgeReference").field("id",&self.id).field("source",&self.source).field("target",&self.target).field("weight",&self.weight).finish() }
}

pub mod stable_graph { pub use crate::{EdgeIndex, EdgeReference, NodeIndex, StableDiGraph}; }
pub mod prelude { pub use crate::{DiGraph, DiGraphMap, NodeIndex}; }
pub type DiGraph<N,E> = StableDiGraph<N,E>;

#[derive(Clone, Debug)]
pub struct DiGraphMap<N:Eq+Hash,E> { nodes: shiny_core::IndexMap<N, Adjacency<N,E>> }
#[derive(Clone, Debug)]
struct Adjacency<N,E> { outgoing: Vec<(N,E)>, incoming: Vec<N> }
impl<N,E> Default for DiGraphMap<N,E> where N:Copy+Eq+Hash { fn default()->Self { Self::new() } }
impl<N,E> DiGraphMap<N,E> where N:Copy+Eq+Hash {
    pub fn new()->Self { Self { nodes:shiny_core::IndexMap::new() } }
    pub fn add_node(&mut self,node:N) { self.nodes.entry(node).or_insert_with(|| Adjacency { outgoing:Vec::new(), incoming:Vec::new() }); }
    /// Adds an edge, or replaces the weight of an existing one and returns it.
    pub fn add_edge(&mut self,source:N,target:N,weight:E)->Option<E> {
        self.add_node(source); self.add_node(target);
        let outgoing=&mut self.nodes.get_mut(&source).unwrap().outgoing;
        if let Some(edge)=outgoing.iter_mut().find(|(t,_)|*t==target) {
            return Some(std::mem::replace(&mut edge.1,weight));
        }
        outgoing.push((target,weight));
        self.nodes.get_mut(&target).unwrap().incoming.push(source);
        None
    }
    pub fn remove_node(&mut self,node:N)->Option<N> {
        if !self.nodes.contains_key(&node) { return None; }
        self.nodes.retain(|&n,adjacency| {
            adjacency.outgoing.retain(|(t,_)|*t!=node);
            adjacency.incoming.retain(|&s|s!=node);
            n!=node
        });
        Some(node)
    }
    pub fn nodes(&self)->impl Iterator<Item=N> + '_ { self.nodes.keys().copied() }
    pub fn node_count(&self)->usize { self.nodes.len() }
    pub fn neighbors_directed(&self,node:N,direction:Direction)->std::vec::IntoIter<N> {
        self.nodes.get(&node).map(|adjacency| match direction {
            Direction::Outgoing => adjacency.outgoing.iter().map(|(t,_)|*t).collect::<Vec<_>>(),
            Direction::Incoming => adjacency.incoming.clone(),
        }).unwrap_or_default().into_iter()
    }
    pub fn neighbors(&self,node:N)->std::vec::IntoIter<N> { self.neighbors_directed(node,Direction::Outgoing) }
}

pub trait GraphView {
    fn node_indices(&self) -> Vec<NodeIndex>;
    fn neighbors_directed(&self, node: NodeIndex, direction: Direction) -> Vec<NodeIndex>;
}
impl<N,E> GraphView for StableDiGraph<N,E> {
    fn node_indices(&self)->Vec<NodeIndex> { StableDiGraph::node_indices(self).collect() }
    fn neighbors_directed(&self,node:NodeIndex,direction:Direction)->Vec<NodeIndex> { StableDiGraph::neighbors_directed(self,node,direction).collect() }
}
impl<E> GraphView for DiGraphMap<NodeIndex,E> {
    fn node_indices(&self)->Vec<NodeIndex> { self.nodes().collect() }
    fn neighbors_directed(&self,node:NodeIndex,direction:Direction)->Vec<NodeIndex> { self.neighbors_directed(node,direction).collect() }
}
impl<G:GraphView + ?Sized> GraphView for &G {
    fn node_indices(&self)->Vec<NodeIndex> { (**self).node_indices() }
    fn neighbors_directed(&self,node:NodeIndex,direction:Direction)->Vec<NodeIndex> { (**self).neighbors_directed(node,direction) }
}
impl<G:GraphView + ?Sized> GraphView for &mut G {
    fn node_indices(&self)->Vec<NodeIndex> { (**self).node_indices() }
    fn neighbors_directed(&self,node:NodeIndex,direction:Direction)->Vec<NodeIndex> { (**self).neighbors_directed(node,direction) }
}

pub struct Reversed<'a,G>(pub &'a G);
impl<G:GraphView> GraphView for Reversed<'_,G> {
    fn node_indices(&self)->Vec<NodeIndex> { self.0.node_indices() }
    fn neighbors_directed(&self,node:NodeIndex,direction:Direction)->Vec<NodeIndex> { self.0.neighbors_directed(node,direction.reverse()) }
}

pub mod visit {
    pub use super::{Direction, Reversed};
    use super::{EdgeIndex, EdgeReference, GraphView, NodeIndex, StableDiGraph};
    use std::collections::HashSet;

    pub trait EdgeRef { type NodeId; type EdgeId; type Weight; fn source(&self)->Self::NodeId; fn target(&self)->Self::NodeId; fn weight(&self)->&Self::Weight; fn id(&self)->Self::EdgeId; }
    impl<E> EdgeRef for EdgeReference<'_,E> {
        type NodeId=NodeIndex; type EdgeId=EdgeIndex; type Weight=E;
        fn source(&self)->NodeIndex { EdgeReference::source(self) } fn target(&self)->NodeIndex { EdgeReference::target(self) }
        fn weight(&self)->&E { EdgeReference::weight(self) } fn id(&self)->EdgeIndex { EdgeReference::id(self) }
    }
    pub trait Walker {}
    pub trait IntoEdgesDirected {}
    pub trait IntoEdgeReferences {}
    impl<N,E> IntoEdgesDirected for StableDiGraph<N,E> {}
    impl<N,E> IntoEdgeReferences for StableDiGraph<N,E> {}

    #[derive(Clone)]
    pub struct Dfs {
        stack: Vec<NodeIndex>,
        discovered: shiny_core::FxHashSet<NodeIndex>,
    }
    impl Dfs {
        pub fn new<G:GraphView>(_:&G,root:NodeIndex)->Self {
            Self { stack: vec![root], discovered: shiny_core::FxHashSet::default() }
        }
        pub fn next<G:GraphView>(&mut self, graph:&G)->Option<NodeIndex> {
            while let Some(node) = self.stack.pop() {
                if !self.discovered.insert(node) { continue; }
                let next = graph.neighbors_directed(node,Direction::Outgoing);
                self.stack.extend(next.into_iter().filter(|n| !self.discovered.contains(n)));
                return Some(node);
            }
            None
        }
        pub fn iter<G:GraphView>(&self,graph:&G)->std::vec::IntoIter<NodeIndex> {
            let mut walker = Self { stack: self.stack.clone(), discovered: self.discovered.clone() };
            let mut output = Vec::new();
            while let Some(node) = walker.next(graph) { output.push(node); }
            output.into_iter()
        }
    }

    #[derive(Clone)]
    pub struct DfsPostOrder {
        /// Traversal stack. Kept public because Shiny seeds a forest traversal
        /// by extending this list before the first call to `next`.
        pub stack: Vec<NodeIndex>,
        discovered: shiny_core::FxHashSet<NodeIndex>,
        finished: shiny_core::FxHashSet<NodeIndex>,
    }
    impl DfsPostOrder {
        pub fn new<G:GraphView>(graph:&G,root:NodeIndex)->Self {
            let mut this = Self::empty(graph);
            this.stack.push(root);
            this
        }
        pub fn empty<G:GraphView>(_:&G)->Self {
            Self { stack:Vec::new(), discovered:shiny_core::FxHashSet::default(), finished:shiny_core::FxHashSet::default() }
        }
        pub fn next<G:GraphView>(&mut self,graph:&G)->Option<NodeIndex> {
            while let Some(&node) = self.stack.last() {
                if self.discovered.insert(node) {
                    // First visit: push the successors and keep `node` below them.
                    let next = graph.neighbors_directed(node,Direction::Outgoing);
                    self.stack.extend(next.into_iter().filter(|n| !self.discovered.contains(n)));
                } else {
                    self.stack.pop();
                    if self.finished.insert(node) {
                        return Some(node);
                    }
                }
            }
            None
        }
        pub fn iter<G:GraphView>(&self,graph:&G)->std::vec::IntoIter<NodeIndex> {
            let mut walker = self.clone();
            let mut output = Vec::new();
            while let Some(node) = walker.next(graph) { output.push(node); }
            output.into_iter()
        }
    }

    pub struct Bfs { root:NodeIndex }
    impl Bfs {
        pub fn new<G:GraphView>(_:&G,root:NodeIndex)->Self { Self { root } }
        pub fn iter<G:GraphView>(&self,graph:&G)->std::vec::IntoIter<NodeIndex> {
            let mut seen=HashSet::new(); let mut queue=std::collections::VecDeque::from([self.root]); let mut out=Vec::new();
            while let Some(node)=queue.pop_front() { if !seen.insert(node) {continue;} out.push(node); for next in graph.neighbors_directed(node,Direction::Outgoing) { if !seen.contains(&next) {queue.push_back(next);} } }
            out.into_iter()
        }
    }

    #[derive(Clone,Copy,Debug,PartialEq,Eq)]
    pub enum DfsEvent<N> { Discover(N), Finish(N), TreeEdge(N,N), BackEdge(N,N), CrossForwardEdge(N,N) }

    pub fn depth_first_search<G,F>(graph:&G,root:Option<NodeIndex>,mut callback:F)
    where G:GraphView, F:FnMut(DfsEvent<NodeIndex>) {
        let Some(root)=root else {return;};
        let mut color=shiny_core::FxHashMap::<NodeIndex,u8>::default();
        let mut stack=vec![(root,0usize,graph.neighbors_directed(root,Direction::Outgoing))];
        color.insert(root,1); callback(DfsEvent::Discover(root));
        loop {
            let Some(last) = stack.last_mut() else { break; };
            if last.1 < last.2.len() {
                let from = last.0;
                let target = last.2[last.1];
                last.1 += 1;
                match color.get(&target).copied().unwrap_or(0) {
                    0 => {
                        callback(DfsEvent::TreeEdge(from,target));
                        color.insert(target,1);
                        callback(DfsEvent::Discover(target));
                        let out=graph.neighbors_directed(target,Direction::Outgoing);
                        stack.push((target,0,out));
                    }
                    1 => callback(DfsEvent::BackEdge(from,target)),
                    _ => callback(DfsEvent::CrossForwardEdge(from,target)),
                }
            } else {
                let (finished,_,_) = stack.pop().expect("non-empty DFS frame stack");
                color.insert(finished,2);
                callback(DfsEvent::Finish(finished));
            }
        }
    }
}

pub mod algo {
    pub mod dominators {
        use super::super::{Direction, GraphView, NodeIndex};
        use shiny_core::FxHashMap;

        #[derive(Clone, Debug)]
        pub struct Dominators<N> {
            root: N,
            immediate: FxHashMap<N, N>,
        }

        /// A node followed by its dominators, ending with the root.
        pub struct DominatorsIter<'a> {
            dominators: &'a Dominators<NodeIndex>,
            next: Option<NodeIndex>,
        }

        impl Iterator for DominatorsIter<'_> {
            type Item = NodeIndex;
            fn next(&mut self) -> Option<NodeIndex> {
                let node = self.next?;
                self.next = self.dominators.immediate_dominator(node);
                Some(node)
            }
        }

        impl Dominators<NodeIndex> {
            /// `None` if the node is not reachable from the root.
            pub fn dominators(&self, node: NodeIndex) -> Option<DominatorsIter<'_>> {
                (node == self.root || self.immediate.contains_key(&node)).then(|| DominatorsIter {
                    dominators: self,
                    next: Some(node),
                })
            }
            pub fn immediate_dominator(&self, node: NodeIndex) -> Option<NodeIndex> {
                self.immediate.get(&node).copied()
            }
        }

        /// Cooper, Harvey and Kennedy, "A Simple, Fast Dominance Algorithm",
        /// which is also what `petgraph` implements. The passes recompute
        /// dominators after every change, so this has to stay near linear.
        pub fn simple_fast<G: GraphView>(graph: G, root: NodeIndex) -> Dominators<NodeIndex> {
            let successors = |node| {
                graph
                    .neighbors_directed(node, Direction::Outgoing)
                    .into_iter()
            };
            // postorder of the nodes reachable from the root
            let mut order = Vec::new();
            let mut number = FxHashMap::default();
            number.insert(root, usize::MAX);
            let mut stack = vec![(root, successors(root))];
            while let Some((node, pending)) = stack.last_mut() {
                if let Some(successor) = pending.next() {
                    if !number.contains_key(&successor) {
                        number.insert(successor, usize::MAX);
                        stack.push((successor, successors(successor)));
                    }
                } else {
                    number.insert(*node, order.len());
                    order.push(*node);
                    stack.pop();
                }
            }
            let predecessors = order
                .iter()
                .map(|&node| {
                    graph
                        .neighbors_directed(node, Direction::Incoming)
                        .into_iter()
                        .filter_map(|p| number.get(&p).copied())
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();

            fn intersect(idom: &[usize], mut a: usize, mut b: usize) -> usize {
                while a != b {
                    while a < b {
                        a = idom[a];
                    }
                    while b < a {
                        b = idom[b];
                    }
                }
                a
            }
            let root_number = order.len() - 1;
            let mut idom = vec![usize::MAX; order.len()];
            idom[root_number] = root_number;
            let mut changed = true;
            while changed {
                changed = false;
                // reverse postorder, without the root
                for node in (0..root_number).rev() {
                    let mut new_idom = usize::MAX;
                    for &predecessor in &predecessors[node] {
                        if idom[predecessor] == usize::MAX {
                            continue;
                        }
                        new_idom = if new_idom == usize::MAX {
                            predecessor
                        } else {
                            intersect(&idom, predecessor, new_idom)
                        };
                    }
                    if new_idom != idom[node] {
                        idom[node] = new_idom;
                        changed = true;
                    }
                }
            }
            let immediate = (0..root_number)
                .map(|node| (order[node], order[idom[node]]))
                .collect();
            Dominators { root, immediate }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{algo::dominators::simple_fast, stable_graph::StableDiGraph, visit::{Dfs,DfsPostOrder}, DiGraphMap, Direction};
    #[test]
    fn stable_graph_preserves_indices_after_removal() {
        let mut graph=StableDiGraph::new(); let a=graph.add_node('a'); let b=graph.add_node('b'); let c=graph.add_node('c');
        let edge=graph.add_edge(a,b,7); graph.remove_node(b);
        let d=graph.add_node('d'); assert_eq!(a.index(),0); assert_eq!(c.index(),2); assert_eq!(d.index(),3);
        assert_eq!(graph.edge_weight(edge),None); assert_eq!(graph.node_count(),3);
    }
    #[test]
    fn postorder_handles_cycles_and_seeded_forests() {
        let mut graph=StableDiGraph::<(),()>::new();
        let a=graph.add_node(()); let b=graph.add_node(()); let c=graph.add_node(()); let isolated=graph.add_node(());
        graph.add_edge(a,b,()); graph.add_edge(b,c,()); graph.add_edge(c,a,());
        let mut post = DfsPostOrder::empty(&graph);
        post.stack.extend([a, isolated]);
        let visited = post.iter(&graph).collect::<Vec<_>>();
        assert_eq!(visited.len(), 4);
        assert!(visited.contains(&a) && visited.contains(&b) && visited.contains(&c) && visited.contains(&isolated));
    }

    #[test]
    fn dominators_cover_a_linear_chain_and_loop() {
        let mut graph=StableDiGraph::<(),()>::new();
        let entry=graph.add_node(()); let header=graph.add_node(()); let body=graph.add_node(()); let exit=graph.add_node(());
        graph.add_edge(entry,header,()); graph.add_edge(header,body,()); graph.add_edge(body,header,()); graph.add_edge(header,exit,());
        let dominators=simple_fast(&graph,entry);
        assert_eq!(dominators.immediate_dominator(header),Some(entry));
        assert_eq!(dominators.immediate_dominator(body),Some(header));
        assert_eq!(dominators.immediate_dominator(exit),Some(header));
    }

    #[test]
    fn iteration_order_matches_petgraph() {
        let mut graph=StableDiGraph::<(),u8>::new(); let a=graph.add_node(()); let b=graph.add_node(()); let c=graph.add_node(());
        graph.add_edge(a,b,1); graph.add_edge(a,c,2); let newest=graph.add_edge(a,b,3);
        assert_eq!(graph.neighbors_directed(a,Direction::Outgoing).collect::<Vec<_>>(), vec![b,c,b]);
        assert_eq!(graph.edges(a).map(|e| *e.weight()).collect::<Vec<_>>(), vec![3,2,1]);
        assert_eq!(graph.find_edge(a,b), Some(newest));
        // The first successor that was added is visited first.
        let mut dfs=Dfs::new(&graph,a);
        assert_eq!([dfs.next(&graph),dfs.next(&graph),dfs.next(&graph)], [Some(a),Some(b),Some(c)]);
        assert_eq!(DfsPostOrder::new(&graph,a).iter(&graph).collect::<Vec<_>>(), vec![b,c,a]);
    }

    #[test]
    fn dominators_match_their_definition_on_random_graphs() {
        use std::collections::HashSet;
        let mut state = 0x2545_F491_4F6C_DD1Du64;
        let mut random = move |n: usize| {
            state ^= state << 13;
            state ^= state >> 7;
            state ^= state << 17;
            (state % n as u64) as usize
        };
        for _ in 0..500 {
            let mut graph = StableDiGraph::<(), ()>::new();
            let nodes = (0..2 + random(9)).map(|_| graph.add_node(())).collect::<Vec<_>>();
            for _ in 0..random(22) {
                let (a, b) = (nodes[random(nodes.len())], nodes[random(nodes.len())]);
                graph.add_edge(a, b, ());
            }
            let root = nodes[0];
            let reachable_without = |removed| {
                let mut seen = HashSet::new();
                let mut stack = vec![root];
                while let Some(node) = stack.pop() {
                    if Some(node) != removed && seen.insert(node) {
                        stack.extend(graph.neighbors_directed(node, Direction::Outgoing));
                    }
                }
                seen
            };
            let reachable = reachable_without(None);
            let dominators = simple_fast(&graph, root);
            for &node in &nodes {
                let Some(chain) = dominators.dominators(node) else {
                    assert!(!reachable.contains(&node));
                    continue;
                };
                // `d` dominates `node` if removing `d` cuts every path to it
                let expected = reachable
                    .iter()
                    .copied()
                    .filter(|&d| d == node || !reachable_without(Some(d)).contains(&node))
                    .collect::<HashSet<_>>();
                assert_eq!(chain.collect::<HashSet<_>>(), expected);
            }
        }
    }

    #[test]
    fn graph_map_has_no_parallel_edges() {
        let mut map=DiGraphMap::<usize,u8>::new();
        assert_eq!(map.add_edge(1,2,1), None);
        assert_eq!(map.add_edge(1,2,9), Some(1));
        assert_eq!(map.neighbors(1).count(), 1);
    }

    #[test]
    fn traversal_and_dominators_cover_diamond() {
        let mut graph=StableDiGraph::<(),()>::new(); let a=graph.add_node(()); let b=graph.add_node(()); let c=graph.add_node(()); let d=graph.add_node(());
        graph.add_edge(a,b,()); graph.add_edge(a,c,()); graph.add_edge(b,d,()); graph.add_edge(c,d,());
        assert_eq!(Dfs::new(&graph,a).iter(&graph).count(),4);
        let mut dfs = Dfs::new(&graph, a);
        assert_eq!(dfs.next(&graph), Some(a));
        assert_eq!(dfs.clone().next(&graph), Some(b));
        assert_eq!(DfsPostOrder::new(&graph,a).iter(&graph).last(),Some(a));
        let mut post = DfsPostOrder::new(&graph, a);
        let mut post_nodes = Vec::new();
        while let Some(node) = post.next(&graph) { post_nodes.push(node); }
        assert_eq!(post_nodes.last(), Some(&a));
        let dominators=simple_fast(&graph,a); assert_eq!(dominators.immediate_dominator(d),Some(a));
        assert_eq!(graph.neighbors_directed(a,Direction::Outgoing).count(),2);
    }
}
