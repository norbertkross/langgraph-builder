use langgraph_builder::model::{Kind, NODE_H, NODE_W, Node};

pub type Position = (f32, f32);

#[derive(Clone, Copy)]
pub struct Frame {
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
}

impl Frame {
    pub fn for_node(node: &Node) -> Self {
        let (width, height) = if matches!(node.kind, Kind::Start | Kind::End) {
            (124., NODE_H * 0.44)
        } else {
            (NODE_W, NODE_H)
        };
        Self {
            left: node.x + (NODE_W - width) / 2.,
            top: node.y + (NODE_H - height) / 2.,
            width,
            height,
        }
    }

    pub fn input(self) -> Position {
        (self.left + self.width / 2., self.top)
    }

    pub fn output(self, kind: Kind, index: usize) -> Position {
        if side_output(kind, index) {
            (self.right(), self.top + self.height / 2.)
        } else {
            let count = if kind == Kind::Approval {
                1
            } else {
                kind.ports().len()
            };
            (
                self.left + self.width * (index + 1) as f32 / (count + 1) as f32,
                self.top + self.height,
            )
        }
    }

    fn right(self) -> f32 {
        self.left + self.width
    }

    fn crosses(self, (ax, ay): Position, (bx, by): Position, pad: f32) -> bool {
        ax.min(bx) < self.right() + pad
            && ax.max(bx) > self.left - pad
            && ay.min(by) < self.top + self.height + pad
            && ay.max(by) > self.top - pad
    }
}

pub fn side_output(kind: Kind, index: usize) -> bool {
    kind == Kind::Approval && kind.ports()[index] == "denied"
}

pub fn follow_pointer(start: Position, end: Position, side: bool) -> Vec<Position> {
    if side {
        let x = start.0 + (end.0 - start.0).max(20.) / 2.;
        vec![start, (x, start.1), (x, end.1), end]
    } else {
        let y = start.1 + (end.1 - start.1).max(20.) / 2.;
        vec![start, (start.0, y), (end.0, y), end]
    }
}

pub fn route(nodes: &[Node], from: usize, port: usize, to: usize) -> Vec<Position> {
    let frames: Vec<_> = nodes.iter().map(Frame::for_node).collect();
    let source = frames[from];
    let target = frames[to];
    let kind = nodes[from].kind;
    let start = source.output(kind, port);
    let end = target.input();
    let side = side_output(kind, port);
    let mut best = (usize::MAX, f32::INFINITY, Vec::new());
    let mut consider = |mut path: Vec<Position>| {
        path.dedup();
        let mut length = 0.;
        let mut intersections = 0;
        for pair in path.windows(2) {
            length += (pair[0].0 - pair[1].0).abs() + (pair[0].1 - pair[1].1).abs();
            for (i, frame) in frames.iter().enumerate() {
                let pad = if i == from || i == to { 0. } else { 7. };
                if frame.crosses(pair[0], pair[1], pad) {
                    intersections += 1;
                }
            }
        }
        if (intersections, length) < (best.0, best.1) {
            best = (intersections, length, path);
        }
        intersections == 0
    };

    if !side && end.1 > start.1 {
        if start.0 == end.0 && consider(vec![start, end]) {
            return best.2;
        }
        let lane = end.1 - ((end.1 - start.1) / 2.).min(32.);
        for y in [lane, start.1 + 24., end.1 - 19.] {
            if (start.1..end.1).contains(&y) && consider(vec![start, (start.0, y), (end.0, y), end])
            {
                return best.2;
            }
        }
    }

    // Use the nearest clear side lane when a wire has to go around a card.
    let left = source.left.min(target.left);
    let right = source.right().max(target.right());
    for clearance in [32., 16., 4.] {
        let approach = (end.0, end.1 - clearance);
        let exit = (start.0, start.1 + clearance);
        let mut found_clear = false;
        for x in std::iter::once((left - 26., right + 26.))
            .chain(
                frames
                    .iter()
                    .map(|frame| (frame.left - 26., frame.right() + 26.)),
            )
            .flat_map(|(left, right)| [right, left])
        {
            if side {
                if x >= source.right() + 24. {
                    found_clear |=
                        consider(vec![start, (x, start.1), (x, approach.1), approach, end]);
                }
            } else {
                found_clear |= consider(vec![
                    start,
                    exit,
                    (x, exit.1),
                    (x, approach.1),
                    approach,
                    end,
                ]);
            }
        }
        if found_clear {
            break;
        }
    }
    best.2
}

#[cfg(test)]
mod tests {
    use super::*;
    use langgraph_builder::model::Workflow;

    #[test]
    fn template_wires_align_with_ports_and_stay_clear_of_cards() {
        let graph = Workflow::template(true);
        let index = |id: &str| graph.nodes.iter().position(|node| node.id == id).unwrap();
        for edge in &graph.edges {
            let (from, to) = (index(&edge.from), index(&edge.to));
            let source = &graph.nodes[from];
            let port = source
                .kind
                .ports()
                .iter()
                .position(|name| *name == edge.port)
                .unwrap();
            let points = route(&graph.nodes, from, port, to);
            assert_eq!(points[0], Frame::for_node(source).output(source.kind, port));
            assert_eq!(
                points.last(),
                Some(&Frame::for_node(&graph.nodes[to]).input())
            );
            for pair in points.windows(2) {
                assert!(pair[0].0 == pair[1].0 || pair[0].1 == pair[1].1);
                assert!(
                    graph
                        .nodes
                        .iter()
                        .all(|node| !Frame::for_node(node).crosses(pair[0], pair[1], 0.))
                );
            }
            if edge.port == "denied" {
                assert!(points[1].0 > points[0].0 && points[1].1 == points[0].1);
            }
        }
    }

    #[test]
    fn routes_around_a_card_after_it_moves_above_the_source() {
        let mut graph = Workflow::template(false);
        graph.node_mut("end").unwrap().y = 90.;
        let path = route(&graph.nodes, 1, 0, 2);
        assert!(path.len() >= 6);
        for pair in path.windows(2) {
            assert!(
                graph
                    .nodes
                    .iter()
                    .all(|node| !Frame::for_node(node).crosses(pair[0], pair[1], 0.))
            );
        }
    }
}
