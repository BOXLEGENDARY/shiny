use std::io::{self, Write};

use ast::LocalRw;
use shiny_graph::{stable_graph::NodeIndex, visit::{Bfs}};
use shiny_core::Itertools;

use crate::function::Function;

fn arguments(args: &[(ast::RcLocal, ast::RValue)]) -> String {
    args.iter().map(|(local, value)| format!("{} -> {}", local, value)).join("\n")
}

fn escape_label(value: &str) -> String {
    value.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', "\\n")
}

fn node_label(function: &Function, node: NodeIndex, counter: &mut usize) -> String {
    let Some(block) = function.block(node) else { return String::new() };
    let body = block.iter().map(|statement| {
        for local in statement.values() {
            let mut name = local.0 .0.lock();
            if name.0.is_none() {
                name.0 = Some(format!("v{}", *counter));
                *counter += 1;
            }
        }
        statement.to_string()
    }).join("\n");
    let prefix = if function.entry() == &Some(node) { "entry" } else { "" };
    format!("{} {}\n{}", node.index(), prefix, body)
}

pub fn render_to<W: Write>(function: &Function, output: &mut W) -> io::Result<()> {
    writeln!(output, "digraph cfg {{")?;
    writeln!(output, "  node [shape=rect];")?;
    let Some(entry) = *function.entry() else {
        writeln!(output, "}}")?;
        return Ok(());
    };
    let mut counter = 1usize;
    let nodes = Bfs::new(function.graph(), entry).iter(function.graph()).collect::<Vec<_>>();
    for node in nodes {
        let label = escape_label(&node_label(function, node, &mut counter));
        writeln!(output, "  N{} [label=\"{}\"];", node.index(), label)?;
    }
    for edge_id in function.graph().edge_indices() {
        let Some((source, target)) = function.graph().edge_endpoints(edge_id) else { continue };
        let Some(edge) = function.graph().edge_weight(edge_id) else { continue };
        let args = arguments(&edge.arguments);
        let label = match edge.branch_type {
            crate::block::BranchType::Unconditional => args,
            crate::block::BranchType::Then => if args.is_empty() { "t".to_owned() } else { format!("t\n{args}") },
            crate::block::BranchType::Else => if args.is_empty() { "e".to_owned() } else { format!("e\n{args}") },
        };
        writeln!(output, "  N{} -> N{} [label=\"{}\"];", source.index(), target.index(), escape_label(&label))?;
    }
    writeln!(output, "}}")
}
