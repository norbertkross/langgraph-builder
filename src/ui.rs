use crate::app::{
    CANVAS_TOP, Dialog, INSPECTOR_W, NewNode, Studio, TAB_CLEARANCE, View, library_height,
};
use crate::wires::{self, Frame, Position};
use gpui::{prelude::*, *};
use gpui_component::{input::Input, tooltip::Tooltip};
use langgraph_builder::{
    model::{Kind, ModelProvider, NODE_H, NODE_W, Node, Workflow},
    store::Event,
};

const PAPER: u32 = 0xffffff;
const INK: u32 = 0x161e19;
const SECONDARY: u32 = 0x384b41;
const MUTED: u32 = 0x52675b;
const SURFACE: u32 = 0xf5f8f6;
const CANVAS: u32 = 0xf3f7f4;
const BORDER: u32 = 0xd9e4dd;
const GREEN: u32 = 0x135c3d;
const ACTIVE: u32 = 0x27df7a;
const MINT: u32 = 0xe1f7e9;
const WARN: u32 = 0x785015;
const RED: u32 = 0x93334d;
const ROSE: u32 = 0xfae9ef;
const GREEN_LINE: u32 = 0x24945f;
const RED_LINE: u32 = 0xc65d77;

fn row() -> Div {
    div().flex().items_center()
}
fn column() -> Div {
    div().flex().flex_col()
}
fn heading(text: impl Into<SharedString>, size: f32) -> Div {
    div()
        .text_size(px(size))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(rgb(INK))
        .child(text.into())
}
fn caption(text: impl Into<SharedString>) -> Div {
    div()
        .text_size(px(12.))
        .text_color(rgb(MUTED))
        .child(text.into())
}
fn label(text: &'static str) -> Div {
    div()
        .text_size(px(10.5))
        .font_weight(FontWeight::BOLD)
        .text_color(rgb(MUTED))
        .child(text)
}
fn icon(name: &'static str, size: f32, color: u32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(size))
        .flex_none()
        .text_color(rgb(color))
}
fn glass(rect: Div) -> Div {
    rect.bg(rgba(0xf6fbf8f5))
        .border_1()
        .border_color(rgb(0xcbded3))
        .shadow_md()
}
fn badge(text: impl Into<SharedString>, color: u32, background: u32) -> Div {
    row()
        .px(px(9.))
        .py(px(4.))
        .rounded_full()
        .bg(rgb(background))
        .text_color(rgb(color))
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(text.into())
}
fn button(
    id: impl Into<ElementId>,
    text: impl Into<SharedString>,
    glyph: Option<&'static str>,
    primary: bool,
    cx: &Context<Studio>,
    callback: impl Fn(&mut Studio, &ClickEvent, &mut Window, &mut Context<Studio>) + 'static,
) -> Stateful<Div> {
    let text = text.into();
    let color = if primary { 0x092a1a } else { INK };
    let has_label = !text.is_empty();
    row()
        .id(id)
        .h(px(38.))
        .flex_none()
        .justify_center()
        .gap(px(7.))
        .rounded_full()
        .bg(rgb(if primary { ACTIVE } else { SURFACE }))
        .text_color(rgb(color))
        .border_1()
        .border_color(rgb(if primary { ACTIVE } else { BORDER }))
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(12.))
        .cursor_pointer()
        .when_else(has_label, |d| d.px(px(13.)), |d| d.w(px(38.)))
        .hover(|d| d.bg(rgb(if primary { 0x1ecb6a } else { 0xeaf4ed })))
        .when_some(glyph, |d, glyph| d.child(icon(glyph, 17., color)))
        .when(has_label, |d| d.child(text))
        .on_click(cx.listener(callback))
}

fn node_style(kind: Kind) -> (&'static str, u32, u32) {
    match kind {
        Kind::Start => ("play", GREEN, MINT),
        Kind::End => ("stop", RED, ROSE),
        Kind::Agent | Kind::Triage => ("agent", 0x684290, 0xf1e9fa),
        Kind::Conditional => ("route", 0x225e83, 0xe5f0f8),
        Kind::Approval => ("shield", WARN, 0xfaeed8),
        Kind::Retrieval => ("db", 0x225e83, 0xe5f0f8),
        Kind::Mcp => ("plug", 0x225e83, 0xe5f0f8),
        Kind::Files => ("files", GREEN, MINT),
        Kind::Terminal => ("terminal", WARN, 0xfaeed8),
        Kind::Skill => ("book", 0x8d3656, 0xfae9ef),
        Kind::Python => ("code", 0x684290, 0xf1e9fa),
        Kind::Subgraph => ("box", SECONDARY, SURFACE),
    }
}

fn node_glyph(kind: Kind, side: f32) -> Div {
    let (name, color, bg) = node_style(kind);
    row()
        .size(px(side))
        .rounded(px((side * 0.26).max(4.)))
        .bg(rgb(bg))
        .flex_none()
        .justify_center()
        .child(icon(name, side * 0.51, color))
}

fn run_status(status: &str) -> (&'static str, u32, u32) {
    match status {
        "waiting" => ("Waiting for approval", WARN, 0xfaeed8),
        "completed" => ("Succeeded", GREEN, MINT),
        "failed" => ("Failed", RED, 0xfae9ef),
        "cancelled" => ("Stopped", MUTED, SURFACE),
        _ => ("Running", 0x225e83, 0xe5f0f8),
    }
}

struct DragPreview(Kind, String, Point<Pixels>);
impl Render for DragPreview {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().pl(self.2.x - px(100.)).pt(self.2.y - px(27.)).child(
            glass(row())
                .h(px(54.))
                .w(px(200.))
                .px_3()
                .gap_2()
                .rounded(px(12.))
                .child(node_glyph(self.0, 30.))
                .child(heading(self.1.clone(), 13.)),
        )
    }
}

fn project_thumbnail(flow: &Workflow) -> impl IntoElement {
    let nodes = flow.nodes.clone();
    let edges = flow.edges.clone();
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            let frames: Vec<_> = nodes.iter().map(Frame::for_node).collect();
            let left = frames.iter().map(|f| f.left).fold(f32::INFINITY, f32::min);
            let top = frames.iter().map(|f| f.top).fold(f32::INFINITY, f32::min);
            let width = frames
                .iter()
                .map(|f| f.left + f.width - left)
                .fold(1., f32::max);
            let height = frames
                .iter()
                .map(|f| f.top + f.height - top)
                .fold(1., f32::max);
            let (w, h) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
            let zoom = ((w - 56.) / width).min((h - 36.) / height).min(0.65);
            let origin = bounds.origin
                + point(
                    px((w - width * zoom) / 2. - left * zoom),
                    px((h - height * zoom) / 2. - top * zoom),
                );
            let at = |(x, y): Position| origin + point(px(x * zoom), px(y * zoom));
            for edge in &edges {
                if let Some((from, port, to)) =
                    edge_indexes(&nodes, &edge.from, &edge.port, &edge.to)
                {
                    paint_wire(
                        window,
                        wires::route(&nodes, from, port, to),
                        at,
                        2.,
                        1.,
                        0x8cab99,
                    );
                }
            }
            for (node, frame) in nodes.iter().zip(frames) {
                let (stroke, fill_color) = match node.kind {
                    Kind::Start => (0x80bca0, MINT),
                    Kind::End => (0xd391a2, ROSE),
                    _ => (0xadccba, PAPER),
                };
                window.paint_quad(quad(
                    Bounds::new(
                        at((frame.left, frame.top)),
                        size(px(frame.width * zoom), px(frame.height * zoom)),
                    ),
                    px(3.),
                    rgb(fill_color),
                    px(1.),
                    rgb(stroke),
                    BorderStyle::Solid,
                ));
            }
        },
    )
    .w_full()
    .h(px(147.))
    .bg(rgb(0xedf5ef))
}

fn edge_indexes(nodes: &[Node], from: &str, port: &str, to: &str) -> Option<(usize, usize, usize)> {
    let from = nodes.iter().position(|n| n.id == from)?;
    let port = nodes[from].kind.ports().iter().position(|p| *p == port)?;
    let to = nodes.iter().position(|n| n.id == to)?;
    Some((from, port, to))
}

fn paint_wire(
    window: &mut Window,
    mut points: Vec<Position>,
    at: impl Fn(Position) -> Point<Pixels>,
    radius: f32,
    stroke: f32,
    color: u32,
) {
    points.dedup();
    if points.len() < 2 {
        return;
    }
    let mut path = PathBuilder::stroke(px(stroke));
    path.move_to(at(points[0]));
    for bend in points.windows(3) {
        let (before, corner, after) = (at(bend[0]), at(bend[1]), at(bend[2]));
        if before.x == after.x || before.y == after.y {
            path.line_to(corner);
        } else {
            let toward = |target: Point<Pixels>| {
                let offset = target - corner;
                let distance = f32::from(offset.x).abs() + f32::from(offset.y).abs();
                corner + offset * (radius / distance).min(0.5)
            };
            path.line_to(toward(before));
            path.curve_to(toward(after), corner);
        }
    }
    path.line_to(at(points[points.len() - 1]));
    if let Ok(path) = path.build() {
        window.paint_path(path, rgb(color));
    }
}

impl Studio {
    fn projects(&self, cx: &Context<Self>) -> AnyElement {
        column()
            .id("projects")
            .size_full()
            .overflow_y_scroll()
            .bg(rgb(CANVAS))
            .child(
                column()
                    .w_full()
                    .max_w(px(1200.))
                    .mx_auto()
                    .px(px(44.))
                    .py(px(40.))
                    .gap(px(30.))
                    .child(
                        row()
                            .justify_between()
                            .gap_3()
                            .child(heading("Projects", 35.))
                            .child(
                                row()
                                    .gap_2()
                                    .child(button(
                                        "import-project",
                                        "Import workflow",
                                        Some("folder"),
                                        false,
                                        cx,
                                        |app, _, window, cx| app.import_workflow(window, cx),
                                    ))
                                    .child(button(
                                        "new-project",
                                        "New project",
                                        Some("plus"),
                                        true,
                                        cx,
                                        |app, _, _, cx| {
                                            app.dialog = Some(Dialog::NewProject);
                                            app.notice = None;
                                            cx.notify();
                                        },
                                    )),
                            ),
                    )
                    .child(
                        column()
                            .gap(px(14.))
                            .border_t_1()
                            .border_color(rgb(BORDER))
                            .pt(px(22.))
                            .child(heading("Recent projects", 16.))
                            .child(
                                row()
                                    .flex_wrap()
                                    .gap_4()
                                    .children(self.workflows.iter().map(|flow| {
                                        let id = flow.id.clone();
                                        column()
                                            .id(SharedString::from(format!("project-{id}")))
                                            .w(px(272.))
                                            .overflow_hidden()
                                            .rounded(px(16.))
                                            .border_1()
                                            .border_color(rgb(BORDER))
                                            .bg(rgb(PAPER))
                                            .cursor_pointer()
                                            .hover(|d| d.border_color(rgb(GREEN_LINE)).shadow_sm())
                                            .child(project_thumbnail(flow))
                                            .child(
                                                row()
                                                    .justify_between()
                                                    .gap_3()
                                                    .p_4()
                                                    .child(
                                                        column()
                                                            .min_w_0()
                                                            .gap_1()
                                                            .child(
                                                                heading(flow.title.clone(), 15.)
                                                                    .truncate(),
                                                            )
                                                            .child(caption(format!(
                                                                "{} nodes · Revision {}",
                                                                flow.nodes.len(),
                                                                flow.revision
                                                            ))),
                                                    )
                                                    .child(icon("right", 17., GREEN)),
                                            )
                                            .on_click(cx.listener(move |app, _, window, cx| {
                                                app.open_workflow(&id, window, cx);
                                            }))
                                    })),
                            ),
                    ),
            )
            .into_any_element()
    }

    fn header(&self, cx: &Context<Self>) -> AnyElement {
        let in_project = self.view != View::Projects;
        let valid = in_project && self.workflow.validate_run().is_ok();
        row()
            .h(px(CANVAS_TOP))
            .w_full()
            .flex_none()
            .pl(px(if cfg!(target_os = "macos") { 84. } else { 16. }))
            .pr(px(16.))
            .border_b_1()
            .border_color(rgb(BORDER))
            .bg(rgb(PAPER))
            .when(in_project, |header| {
                header.child(
                    row()
                        .gap(px(10.))
                        .min_w_0()
                        .max_w(px(480.))
                        .child(
                            button(
                                "project-home",
                                "",
                                Some("home"),
                                false,
                                cx,
                                |app, _, _, cx| {
                                    app.change_view(View::Projects, cx);
                                },
                            )
                            .size(px(30.))
                            .tooltip(|window, cx| Tooltip::new("All projects").build(window, cx)),
                        )
                        .child(
                            row()
                                .id("project-name")
                                .min_w_0()
                                .h(px(32.))
                                .px(px(4.))
                                .rounded(px(6.))
                                .cursor_pointer()
                                .hover(|d| d.bg(rgb(SURFACE)))
                                .child(heading(self.workflow.title.clone(), 15.).truncate())
                                .tooltip(|window, cx| {
                                    Tooltip::new("Rename project").build(window, cx)
                                })
                                .on_click(cx.listener(|app, _, window, cx| {
                                    app.fields.workflow_name.update(cx, |field, cx| {
                                        field.set_value(app.workflow.title.clone(), window, cx)
                                    });
                                    app.dialog = Some(Dialog::RenameProject);
                                    app.notice = None;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .when(cfg!(target_os = "macos"), |spacer| {
                        spacer
                            .window_control_area(WindowControlArea::Drag)
                            .on_mouse_down(MouseButton::Left, |_, window, _| {
                                window.start_window_move();
                            })
                    }),
            )
            .when(in_project, |header| {
                header.child(
                    row()
                        .gap(px(10.))
                        .child(
                            row()
                                .id("local-runtime")
                                .size(px(23.))
                                .justify_center()
                                .child(icon("localRuntime", 20., MUTED))
                                .tooltip(|window, cx| {
                                    Tooltip::new("Local runtime").build(window, cx)
                                }),
                        )
                        .child(
                            row()
                                .id("graph-status")
                                .size(px(23.))
                                .justify_center()
                                .child(icon("shield", 20., if valid { GREEN } else { WARN }))
                                .tooltip(move |window, cx| {
                                    Tooltip::new(if valid {
                                        "Graph valid"
                                    } else {
                                        "Graph needs connections"
                                    })
                                    .build(window, cx)
                                }),
                        )
                        .child(
                            row()
                                .id("saved")
                                .size(px(23.))
                                .justify_center()
                                .child(icon("cloud-check", 20., GREEN))
                                .tooltip(|window, cx| {
                                    Tooltip::new("Saved in local SQLite").build(window, cx)
                                }),
                        )
                        .child(div().h(px(22.)).w(px(1.)).bg(rgb(BORDER)))
                        .child(
                            button(
                                "export-shortcut",
                                "",
                                Some("export"),
                                false,
                                cx,
                                |app, _, _, cx| app.change_view(View::Python, cx),
                            )
                            .size(px(32.))
                            .tooltip(|window, cx| {
                                Tooltip::new("Export to Python").build(window, cx)
                            }),
                        )
                        .child(
                            button("run-setup", "", Some("play"), true, cx, |app, _, _, cx| {
                                app.open_run(cx);
                            })
                            .size(px(32.))
                            .tooltip(|window, cx| Tooltip::new("Run graph").build(window, cx)),
                        ),
                )
            })
            .into_any_element()
    }

    fn workspace_tabs(&self, cx: &Context<Self>) -> Div {
        div()
            .absolute()
            .left_0()
            .right_0()
            .top(px(12.))
            .flex()
            .justify_center()
            .child(
                glass(row())
                    .occlude()
                    .rounded_full()
                    .p(px(4.))
                    .gap(px(4.))
                    .children(
                        [
                            (View::Builder, "Builder", "graph"),
                            (View::Runs, "Runs", "pulse"),
                            (View::Python, "Python", "code"),
                        ]
                        .into_iter()
                        .map(|(view, text, glyph)| {
                            let selected = self.view == view;
                            row()
                                .id(text)
                                .w(px(96.))
                                .h(px(32.))
                                .justify_center()
                                .gap(px(7.))
                                .rounded_full()
                                .bg(rgb(if selected { MINT } else { 0xf6fbf8 }))
                                .text_color(rgb(if selected { GREEN } else { SECONDARY }))
                                .text_size(px(12.))
                                .font_weight(FontWeight::SEMIBOLD)
                                .cursor_pointer()
                                .hover(|d| d.bg(rgb(MINT)))
                                .child(icon(glyph, 16., if selected { GREEN } else { SECONDARY }))
                                .child(text)
                                .on_click(
                                    cx.listener(move |app, _, _, cx| app.change_view(view, cx)),
                                )
                        }),
                    ),
            )
    }

    fn graph_node(&self, node: &Node, snapped: bool, cx: &Context<Self>) -> AnyElement {
        let z = self.zoom;
        let (x, y) = (node.x * z + self.camera.0, node.y * z + self.camera.1);
        let selected = self.selected.as_ref() == Some(&node.id) && self.inspector_open;
        let active = self
            .active
            .as_ref()
            .and_then(|(id, _)| self.runs.iter().find(|r| &r.id == id))
            .and_then(|r| {
                r.events
                    .iter()
                    .rev()
                    .find(|event| event.kind == "node_started")
            })
            .and_then(|e| e.node.as_ref())
            == Some(&node.id);
        let id = node.id.clone();
        let label_id = id.clone();
        let kind = node.kind;
        let frame = Frame::for_node(node);
        let endpoint = matches!(kind, Kind::Start | Kind::End);
        let (glyph, icon_color, _) = node_style(kind);
        let accent = if kind == Kind::End {
            RED_LINE
        } else {
            GREEN_LINE
        };
        let fill = match kind {
            Kind::Start => 0xeaf8ef,
            Kind::End => ROSE,
            _ if selected || active => 0xeaf8ef,
            _ => PAPER,
        };
        let dragging = self
            .node_move
            .as_ref()
            .is_some_and(|drag| drag.id == node.id && drag.preview.is_some());
        let mut card = row()
            .id(SharedString::from(format!("card-{id}")))
            .absolute()
            .top(px((frame.top - node.y) * z))
            .left(px((frame.left - node.x) * z))
            .w(px(frame.width * z))
            .h(px(frame.height * z))
            .gap(px(10. * z))
            .px(px(12. * z))
            .rounded(px(if endpoint { 30. * z } else { 13. * z }))
            .border_1()
            .border_color(rgb(if endpoint || selected || active || dragging {
                accent
            } else {
                BORDER
            }))
            .bg(rgb(fill))
            .cursor_move()
            .when(dragging, |d| d.shadow_md())
            .hover(move |d| d.border_color(rgb(accent)))
            .when_else(
                endpoint,
                |d| d.justify_center().child(icon(glyph, 15. * z, icon_color)),
                |d| d.child(node_glyph(kind, 34. * z)),
            )
            .child(
                column()
                    .min_w_0()
                    .gap(px(3. * z))
                    .child(
                        heading(node.title.clone(), 15. * z)
                            .text_color(rgb(if endpoint { icon_color } else { INK }))
                            .truncate(),
                    )
                    .when(!endpoint, |d| {
                        d.child(
                            div()
                                .text_size(px(11. * z))
                                .text_color(rgb(MUTED))
                                .truncate()
                                .child(match kind {
                                    Kind::Triage if node.provider() == ModelProvider::Offline => {
                                        "Classify and route".to_owned()
                                    }
                                    Kind::Mcp if node.argument.starts_with("fixture:") => {
                                        "MCP · repo.search".to_owned()
                                    }
                                    Kind::Agent if node.argument == "local:extract" => {
                                        "Local extraction".to_owned()
                                    }
                                    Kind::Agent | Kind::Triage => {
                                        format!("{} · {}", node.provider().label(), node.model_id())
                                    }
                                    _ => kind.label().to_owned(),
                                }),
                        )
                    }),
            )
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |app, event: &MouseDownEvent, _, cx| {
                    if !app.hand_tool && app.connection.is_none() {
                        app.begin_node_move(&label_id, event.position);
                        cx.stop_propagation();
                    }
                }),
            );
        if self.connection.is_some() && kind != Kind::Start {
            let target = id.clone();
            card = card
                .cursor_crosshair()
                .on_click(cx.listener(move |app, _, window, cx| {
                    cx.stop_propagation();
                    app.node_clicked(&target, window, cx);
                }));
        } else if self.hand_tool {
            card = card.cursor_grab();
        }
        let mut element = div()
            .absolute()
            .left(px(x))
            .top(px(y))
            .w(px(NODE_W * z))
            .h(px(NODE_H * z))
            .child(card);
        if kind != Kind::Start {
            let target = id.clone();
            let (input_x, input_y) = frame.input();
            element = element.child(
                row()
                    .id(SharedString::from(format!("input-{id}")))
                    .absolute()
                    .left(px((input_x - node.x - 11.) * z))
                    .top(px((input_y - node.y - 11.) * z))
                    .size(px(22. * z))
                    .justify_center()
                    .cursor_crosshair()
                    .child(
                        div()
                            .size(px(9. * z))
                            .rounded_full()
                            .bg(rgb(if snapped { ACTIVE } else { PAPER }))
                            .border_1()
                            .border_color(rgb(if snapped || endpoint {
                                accent
                            } else {
                                0x829c8b
                            })),
                    )
                    .on_click(cx.listener(move |app, _, window, cx| {
                        cx.stop_propagation();
                        app.node_clicked(&target, window, cx);
                    }))
                    .tooltip(|window, cx| Tooltip::new("Input").build(window, cx)),
            );
        }
        for (index, port) in kind.ports().iter().copied().enumerate() {
            let source = id.clone();
            let (port_x, port_y) = frame.output(kind, index);
            let side = wires::side_output(kind, index);
            let armed = self
                .connection
                .as_ref()
                .is_some_and(|(source, p)| source == &id && p == port);
            let port_id = SharedString::from(format!("output-{id}-{port}"));
            let connected = self
                .workflow
                .edges
                .iter()
                .any(|e| e.from == id && e.port == port);
            let port_label = || {
                div()
                    .text_size(px(9.5 * z))
                    .px(px(4. * z))
                    .rounded_full()
                    .bg(rgb(CANVAS))
                    .text_color(rgb(MUTED))
                    .child(port)
            };
            element = element.child(
                column()
                    .id(port_id)
                    .absolute()
                    .top(px((port_y - node.y - 9.) * z))
                    .left(px((port_x - node.x - if side { 9. } else { 32. }) * z))
                    .w(px(if side { 18. * z } else { 64. * z }))
                    .items_center()
                    .gap(px(2. * z))
                    .cursor_crosshair()
                    .child(
                        row().size(px(18. * z)).justify_center().child(
                            div()
                                .size(px(9. * z))
                                .rounded_full()
                                .bg(rgb(if armed { ACTIVE } else { PAPER }))
                                .border_1()
                                .border_color(rgb(if armed || connected || endpoint {
                                    accent
                                } else {
                                    0x829c8b
                                })),
                        ),
                    )
                    .when(kind.ports().len() > 1 && !side, |d| d.child(port_label()))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        cx.stop_propagation();
                        app.choose_port(&source, port, cx);
                    }))
                    .tooltip(move |window, cx| {
                        Tooltip::new(format!("Connect {port} output")).build(window, cx)
                    }),
            );
            if side {
                element = element.child(
                    div()
                        .absolute()
                        .top(px((port_y - node.y + 10.) * z))
                        .left(px((port_x - node.x + 34.) * z))
                        .child(port_label()),
                );
            }
        }
        element.into_any_element()
    }

    fn graph(&self, window: &Window, cx: &Context<Self>) -> AnyElement {
        let mut nodes = self.workflow.nodes.clone();
        let moving = self.node_move.as_ref().and_then(|drag| {
            let (x, y) = drag.preview?;
            let node = nodes.iter_mut().find(|node| node.id == drag.id)?;
            (node.x, node.y) = (x, y);
            Some(drag.id.as_str())
        });
        let origin = self.camera;
        let zoom = self.zoom;
        let mouse = window.mouse_position();
        let pending = self.connection.as_ref().and_then(|(id, port)| {
            let from = nodes.iter().position(|node| &node.id == id)?;
            let port = nodes[from]
                .kind
                .ports()
                .iter()
                .position(|name| name == port)?;
            Some((from, port))
        });
        let snapped = pending.and_then(|_| self.input_near(mouse));
        let cards = nodes
            .iter()
            .filter(|node| Some(node.id.as_str()) != moving)
            .chain(nodes.iter().filter(|node| Some(node.id.as_str()) == moving))
            .map(|node| self.graph_node(node, snapped.is_some_and(|i| nodes[i].id == node.id), cx))
            .collect::<Vec<_>>();
        let edges = self.workflow.edges.clone();
        let move_node = cx.listener(|app, event: &MouseMoveEvent, _, cx| {
            if event.pressed_button == Some(MouseButton::Left) {
                app.move_node(event.position, cx);
            } else if app.node_move.take().is_some() {
                cx.notify();
            }
            if app.connection.is_some() {
                cx.notify();
            }
        });
        let finish_move = cx.listener(|app, event: &MouseUpEvent, window, cx| {
            if app.node_move.is_some() && event.button == MouseButton::Left {
                let (width, height) = app.canvas_size(window);
                let (x, y) = (
                    f32::from(event.position.x),
                    f32::from(event.position.y) - CANVAS_TOP,
                );
                let inside = (0. ..width).contains(&x) && (0. ..height).contains(&y);
                app.finish_node_move(event.position, inside, window, cx);
            }
        });
        let backdrop = canvas(
            |_, _, _| (),
            move |bounds, _, window, _| {
                window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        move_node(event, window, cx);
                    }
                });
                window.on_mouse_event(move |event: &MouseUpEvent, phase, window, cx| {
                    if phase == DispatchPhase::Capture {
                        finish_move(event, window, cx);
                    }
                });
                let (width, height) = (f32::from(bounds.size.width), f32::from(bounds.size.height));
                for y in (9..height as i32).step_by(18) {
                    for x in (9..width as i32).step_by(18) {
                        window.paint_quad(fill(
                            Bounds::new(
                                bounds.origin + point(px(x as f32), px(y as f32)),
                                size(px(1.2), px(1.2)),
                            ),
                            rgb(0xc9d8cf),
                        ));
                    }
                }
                let point_at = |(x, y): Position| {
                    bounds.origin + point(px(x * zoom + origin.0), px(y * zoom + origin.1))
                };
                for edge in &edges {
                    if let Some((from, port, to)) =
                        edge_indexes(&nodes, &edge.from, &edge.port, &edge.to)
                    {
                        if pending == Some((from, port)) {
                            continue;
                        }
                        let color = match edge.port.as_str() {
                            "repo" | "approved" => GREEN_LINE,
                            _ => 0x889e91,
                        };
                        paint_wire(
                            window,
                            wires::route(&nodes, from, port, to),
                            point_at,
                            (11. * zoom).clamp(4., 16.),
                            1.7,
                            color,
                        );
                    }
                }
                if let Some((from, port)) = pending
                    && bounds.contains(&mouse)
                {
                    let points = if let Some(to) = snapped {
                        wires::route(&nodes, from, port, to)
                    } else {
                        let node = &nodes[from];
                        let start = Frame::for_node(node).output(node.kind, port);
                        let offset = mouse - bounds.origin;
                        let end = (
                            (f32::from(offset.x) - origin.0) / zoom,
                            (f32::from(offset.y) - origin.1) / zoom,
                        );
                        wires::follow_pointer(start, end, wires::side_output(node.kind, port))
                    };
                    paint_wire(
                        window,
                        points,
                        point_at,
                        (11. * zoom).clamp(4., 16.),
                        2.,
                        GREEN_LINE,
                    );
                }
            },
        )
        .absolute()
        .size_full();
        let (width, height) = self.canvas_size(window);
        div()
            .id("canvas")
            .relative()
            .size_full()
            .flex_1()
            .min_w_0()
            .overflow_hidden()
            .bg(rgb(CANVAS))
            .child(backdrop)
            .on_drop(cx.listener(|app, drag: &NewNode, window, cx| app.drop_node(drag, window, cx)))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|app, event: &MouseDownEvent, window, cx| {
                    if app.hand_tool {
                        app.pan_start = Some((
                            f32::from(event.position.x),
                            f32::from(event.position.y),
                            app.camera.0,
                            app.camera.1,
                        ));
                        cx.notify();
                    } else {
                        let position = window.mouse_position();
                        if app.connection.is_some()
                            && position.x < px(120.)
                            && position.y < px(CANVAS_TOP + 108.)
                        {
                            app.connection = None;
                            cx.notify();
                        }
                    }
                }),
            )
            .on_mouse_down(
                MouseButton::Middle,
                cx.listener(|app, event: &MouseDownEvent, _, cx| {
                    app.pan_start = Some((
                        f32::from(event.position.x),
                        f32::from(event.position.y),
                        app.camera.0,
                        app.camera.1,
                    ));
                    cx.notify();
                }),
            )
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|app, _, _, _| app.pan_start = None),
            )
            .on_mouse_up(
                MouseButton::Middle,
                cx.listener(|app, _, _, _| app.pan_start = None),
            )
            .on_mouse_move(cx.listener(|app, event: &MouseMoveEvent, _, cx| {
                if event.pressed_button.is_none() {
                    app.pan_start = None;
                }
                if let Some((x, y, px, py)) = app.pan_start {
                    app.camera = (
                        px + f32::from(event.position.x) - x,
                        py + f32::from(event.position.y) - y,
                    );
                    cx.notify();
                }
            }))
            .on_click(cx.listener(|app, _, window, cx| {
                if app.connection.is_some()
                    && let Some(index) = app.input_near(window.mouse_position())
                {
                    let target = app.workflow.nodes[index].id.clone();
                    app.node_clicked(&target, window, cx);
                }
            }))
            .on_scroll_wheel(cx.listener(|app, event: &ScrollWheelEvent, _, cx| {
                if app.node_move.is_some() {
                    return;
                }
                let delta = event.delta.pixel_delta(px(16.));
                if event.modifiers.control || event.modifiers.platform {
                    app.zoom_at(
                        app.zoom * (1. + f32::from(delta.y) / 900.),
                        f32::from(event.position.x),
                        f32::from(event.position.y) - CANVAS_TOP,
                        cx,
                    );
                } else {
                    app.camera.0 += f32::from(delta.x);
                    app.camera.1 += f32::from(delta.y);
                    cx.notify();
                }
            }))
            .children(cards)
            .child(
                glass(row())
                    .absolute()
                    .left(px(20.))
                    .top(px(17.))
                    .rounded_full()
                    .p(px(3.))
                    .gap(px(4.))
                    .children(
                        [(false, "Select", "cursor"), (true, "Pan", "hand")]
                            .into_iter()
                            .map(|(hand, name, glyph)| {
                                row()
                                    .id(name)
                                    .size(px(31.))
                                    .justify_center()
                                    .rounded_full()
                                    .cursor_pointer()
                                    .bg(rgb(if hand == self.hand_tool {
                                        MINT
                                    } else {
                                        SURFACE
                                    }))
                                    .child(icon(
                                        glyph,
                                        15.,
                                        if hand == self.hand_tool { GREEN } else { MUTED },
                                    ))
                                    .tooltip(move |window, cx| Tooltip::new(name).build(window, cx))
                                    .on_click(cx.listener(move |app, _, _, cx| {
                                        app.hand_tool = hand;
                                        app.connection = None;
                                        cx.notify();
                                    }))
                            }),
                    ),
            )
            .when(self.connection.is_some(), |d| {
                d.child(div().absolute().top(px(25.)).left(px(120.)).child(badge(
                    "Choose an input or press Esc",
                    GREEN,
                    MINT,
                )))
            })
            .when(!self.inspector_open, |d| {
                d.child(div().absolute().top(px(15.)).right(px(17.)).child(button(
                    "show-inspector",
                    "Inspector",
                    Some("layers"),
                    false,
                    cx,
                    |app, _, window, cx| {
                        app.inspector_open = true;
                        app.fit(window);
                        cx.notify();
                    },
                )))
            })
            .when(self.library_open, |d| {
                d.child(self.node_library(height, cx))
            })
            .child(
                glass(row())
                    .id("toggle-library")
                    .absolute()
                    .left(px(20.))
                    .bottom(px(18.))
                    .size(px(55.))
                    .rounded_full()
                    .justify_center()
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(MINT)))
                    .child(icon(
                        if self.library_open { "close" } else { "plus" },
                        22.,
                        GREEN,
                    ))
                    .tooltip(|window, cx| Tooltip::new("Toggle node library").build(window, cx))
                    .on_click(cx.listener(|app, _, _, cx| {
                        app.library_open = !app.library_open;
                        cx.notify();
                    })),
            )
            .child(
                row()
                    .absolute()
                    .right(px(18.))
                    .bottom(px(25.))
                    .gap_2()
                    .child(
                        glass(row())
                            .h(px(39.))
                            .px(px(6.))
                            .gap(px(5.))
                            .rounded_full()
                            .child(
                                button(
                                    "zoom-out",
                                    "",
                                    Some("minus"),
                                    false,
                                    cx,
                                    move |app, _, _, cx| {
                                        app.zoom_at(app.zoom / 1.2, width / 2., height / 2., cx)
                                    },
                                )
                                .size(px(26.))
                                .tooltip(|window, cx| Tooltip::new("Zoom out").build(window, cx)),
                            )
                            .child(
                                caption(format!("{}%", (self.zoom * 100.).round()))
                                    .w(px(42.))
                                    .text_center(),
                            )
                            .child(
                                button(
                                    "zoom-in",
                                    "",
                                    Some("plus"),
                                    false,
                                    cx,
                                    move |app, _, _, cx| {
                                        app.zoom_at(app.zoom * 1.2, width / 2., height / 2., cx)
                                    },
                                )
                                .size(px(26.))
                                .tooltip(|window, cx| Tooltip::new("Zoom in").build(window, cx)),
                            )
                            .child(
                                button(
                                    "fit-graph",
                                    "",
                                    Some("expand"),
                                    false,
                                    cx,
                                    |app, _, window, cx| {
                                        app.fit(window);
                                        cx.notify();
                                    },
                                )
                                .size(px(26.))
                                .tooltip(|window, cx| Tooltip::new("Fit graph").build(window, cx)),
                            ),
                    )
                    .child(
                        glass(row())
                            .gap_2()
                            .h(px(39.))
                            .px_3()
                            .rounded_full()
                            .child(icon("graph", 16., MUTED))
                            .child(caption(format!("{} nodes", self.workflow.nodes.len()))),
                    ),
            )
            .into_any_element()
    }

    fn input_near(&self, mouse: Point<Pixels>) -> Option<usize> {
        let px = f32::from(mouse.x);
        let py = f32::from(mouse.y) - CANVAS_TOP;
        self.workflow
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, node)| node.kind != Kind::Start)
            .filter_map(|(index, node)| {
                let (x, y) = Frame::for_node(node).input();
                let distance =
                    (x * self.zoom + self.camera.0 - px).hypot(y * self.zoom + self.camera.1 - py);
                (distance <= 18.).then_some((index, distance))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|(index, _)| index)
    }

    fn node_library(&self, height: f32, cx: &Context<Self>) -> AnyElement {
        let needle = self.fields.search.read(cx).value().to_lowercase();
        let item = |kind: Kind| {
            let title = kind.label();
            row()
                .id(title)
                .h(px(33.))
                .w_full()
                .px_2()
                .gap_2()
                .bg(rgb(SURFACE))
                .rounded(px(9.))
                .border_1()
                .border_color(rgb(BORDER))
                .cursor_move()
                .hover(|d| d.bg(rgb(MINT)))
                .child(node_glyph(kind, 24.))
                .child(heading(title, 12.))
                .child(div().flex_1())
                .on_drag(NewNode(kind), move |_, position, _, cx| {
                    cx.new(|_| DragPreview(kind, title.into(), position))
                })
                .on_click(cx.listener(move |app, _, window, cx| {
                    cx.stop_propagation();
                    let (width, height) = app.canvas_size(window);
                    let next = app.workflow.nodes.len() as f32 % 6.;
                    let x = (width * 0.66 - app.camera.0) / app.zoom - 90. + next * 18.;
                    let y = (height * 0.47 - app.camera.1) / app.zoom - 30. + next * 18.;
                    app.add_at(kind, x, y, window, cx);
                }))
        };
        glass(column())
            .id("node-library")
            .absolute()
            .left(px(20.))
            .bottom(px(85.))
            .w(px(246.))
            .max_h(px(library_height(height)))
            .overflow_y_scroll()
            .rounded(px(20.))
            .p_3()
            .gap(px(6.))
            .occlude()
            .child(caption("Drag a node onto the canvas."))
            .child(Input::new(&self.fields.search).w_full())
            .child(label("ORCHESTRATION").mt(px(5.)))
            .children(
                Kind::ORCHESTRATION
                    .into_iter()
                    .filter(|kind| kind.label().to_lowercase().contains(&needle))
                    .map(item),
            )
            .child(label("TOOLS & RESOURCES").mt(px(4.)))
            .children(
                Kind::RESOURCES
                    .into_iter()
                    .filter(|kind| kind.label().to_lowercase().contains(&needle))
                    .map(item),
            )
            .into_any_element()
    }

    fn inspector(&self, cx: &Context<Self>) -> AnyElement {
        let header = row()
            .justify_between()
            .gap_2()
            .child(
                row()
                    .gap_2()
                    .child(icon("layers", 17., MUTED))
                    .child(heading("Inspector", 15.)),
            )
            .child(
                button(
                    "hide-inspector",
                    "",
                    Some("close"),
                    false,
                    cx,
                    |app, _, _, cx| {
                        app.inspector_open = false;
                        cx.notify();
                    },
                )
                .size(px(29.)),
            );
        let mut panel = column()
            .id("inspector-panel")
            .w(px(INSPECTOR_W))
            .h_full()
            .flex_none()
            .overflow_y_scroll()
            .bg(rgb(PAPER))
            .border_l_1()
            .border_color(rgb(BORDER))
            .p_4()
            .gap(px(13.))
            .child(header);
        let Some(node) = self.selected.as_ref().and_then(|id| self.workflow.node(id)) else {
            return panel
                .child(caption("Select a node to edit its settings."))
                .into_any_element();
        };
        panel = panel.child(
            row().gap_3().child(node_glyph(node.kind, 42.)).child(
                column()
                    .min_w_0()
                    .gap_1()
                    .child(heading(node.title.clone(), 18.).truncate())
                    .child(caption(node.kind.label())),
            ),
        );
        if node.kind == Kind::Start {
            panel=panel.child(badge("Required node",GREEN,MINT))
                .child(caption("Start is the entry point for every workflow. Connect its output to the first step."));
        } else {
            let has_python_action = node.kind == Kind::Python && !node.python.is_empty();
            if has_python_action {
                panel = panel.child(
                    column()
                        .rounded(px(10.))
                        .p_3()
                        .gap_2()
                        .bg(rgb(SURFACE))
                        .child(heading("Saved Python", 13.))
                        .child(caption("When reached, this step runs the saved run(state) function after approval."))
                        .when(!node.instructions.trim().is_empty(), |d| {
                            d.child(caption(node.instructions.clone()))
                        })
                        .child(button(
                            "edit-node-python",
                            "Edit Python",
                            Some("code"),
                            false,
                            cx,
                            |app, _, window, cx| app.open_python(window, cx),
                        )),
                );
            }
            panel = panel
                .child(label("CONFIGURATION"))
                .child(caption("Name"))
                .child(Input::new(&self.fields.title).w_full());
            let provider = node.provider();
            if node.kind.uses_model() {
                panel = panel.child(caption("Model")).child(
                    column()
                        .rounded(px(10.))
                        .p_3()
                        .gap_2()
                        .bg(rgb(SURFACE))
                        .child(
                            heading(
                                if provider == ModelProvider::Offline && node.kind == Kind::Triage {
                                    "Keyword routing".to_owned()
                                } else if provider == ModelProvider::Offline {
                                    "Offline extraction".to_owned()
                                } else {
                                    format!("{} · {}", provider.label(), node.model_id())
                                },
                                13.,
                            )
                            .truncate(),
                        )
                        .child(button(
                            "model-settings",
                            "Model settings",
                            Some("agent"),
                            false,
                            cx,
                            |app, _, window, cx| app.open_model(window, cx),
                        )),
                );
            }
            if node.kind != Kind::Agent
                && !has_python_action
                && (node.kind != Kind::Triage || provider == ModelProvider::Offline)
                && let Some((name, _, hint)) = node.kind.config()
            {
                panel = panel
                    .child(caption(name))
                    .child(Input::new(&self.fields.setting).w_full())
                    .child(caption(hint));
            }
            if node.kind == Kind::Terminal {
                let command = match node.argument.as_str() {
                    "pwd" => Some("pwd"),
                    "ls" => Some("ls -la"),
                    "git status" => Some("git status --short --ignore-submodules=all"),
                    _ => None,
                };
                if let Some(command) = command {
                    panel = panel.child(caption(format!(
                        "Runs {command} in the selected workspace after approval. Its output is added to the run context."
                    )));
                }
            }
            if matches!(node.kind, Kind::Agent | Kind::Mcp)
                || (node.kind == Kind::Triage && provider != ModelProvider::Offline)
            {
                panel = panel
                    .child(caption(match node.kind {
                        Kind::Triage => "Routing instructions (optional)",
                        Kind::Mcp => "Tool name and optional JSON arguments",
                        _ => "Instructions",
                    }))
                    .child(Input::new(&self.fields.instructions).w_full().h(px(86.)));
            }
            if node.kind == Kind::Mcp {
                panel = panel.child(button(
                    "test-mcp",
                    if self.probing {
                        "Checking…"
                    } else {
                        "Test MCP connection"
                    },
                    Some("plug"),
                    false,
                    cx,
                    |app, _, _, cx| app.test_mcp(cx),
                ));
            }
            panel = panel.child(button(
                "apply-node",
                "Apply settings",
                Some("check"),
                true,
                cx,
                |app, _, _, cx| app.apply_fields(cx),
            ));
            if node.kind.allows_python() && !has_python_action {
                panel = panel.child(button(
                    "edit-node-python",
                    if node.kind != Kind::Python && node.python.is_empty() {
                        "Add Python after step"
                    } else {
                        "Edit Python"
                    },
                    Some("code"),
                    false,
                    cx,
                    |app, _, window, cx| app.open_python(window, cx),
                ));
            }
        }
        if !node.kind.ports().is_empty() {
            panel = panel.child(label(if node.kind == Kind::Conditional {
                "ROUTING OUTCOMES"
            } else {
                "CONNECTIONS"
            }));
            for port in node.kind.ports().iter().copied() {
                let id = node.id.clone();
                let output = self
                    .workflow
                    .edges
                    .iter()
                    .find(|edge| edge.from == id && edge.port == port)
                    .and_then(|edge| self.workflow.node(&edge.to))
                    .map(|node| node.title.clone());
                let connect_id = id.clone();
                panel = panel.child(
                    row()
                        .gap_2()
                        .p_2()
                        .rounded(px(9.))
                        .bg(rgb(SURFACE))
                        .child(
                            column()
                                .flex_1()
                                .min_w_0()
                                .gap_1()
                                .child(heading(
                                    match (node.kind, port) {
                                        (Kind::Conditional, "true") => "Phrase found (true)",
                                        (Kind::Conditional, "false") => "Phrase absent (false)",
                                        _ => port,
                                    },
                                    12.,
                                ))
                                .child(
                                    caption(output.clone().unwrap_or_else(|| "Unconnected".into()))
                                        .truncate(),
                                ),
                        )
                        .child(
                            button(
                                SharedString::from(format!("connect-{port}")),
                                "",
                                Some("link"),
                                false,
                                cx,
                                move |app, _, _, cx| app.choose_port(&connect_id, port, cx),
                            )
                            .size(px(27.))
                            .tooltip(|window, cx| Tooltip::new("Connect output").build(window, cx)),
                        )
                        .when(output.is_some(), |d| {
                            d.child(
                                button(
                                    SharedString::from(format!("disconnect-{port}")),
                                    "",
                                    Some("close"),
                                    false,
                                    cx,
                                    move |app, _, _, cx| app.disconnect(&id, port, cx),
                                )
                                .size(px(27.))
                                .tooltip(|window, cx| {
                                    Tooltip::new("Remove connection").build(window, cx)
                                }),
                            )
                        }),
                );
            }
        }
        if node.kind != Kind::Start {
            panel = panel.child(button(
                "remove-node",
                "Remove node",
                Some("trash"),
                false,
                cx,
                |app, _, window, cx| app.remove_selected(window, cx),
            ));
        }
        panel.into_any_element()
    }

    fn run_history(&self, cx: &Context<Self>) -> AnyElement {
        let history = column()
            .id("run-history")
            .w(px(224.))
            .flex_none()
            .overflow_y_scroll()
            .h_full()
            .border_r_1()
            .border_color(rgb(BORDER))
            .bg(rgb(PAPER))
            .p_4()
            .gap_3()
            .child(heading("Run history", 16.))
            .child(caption(self.workflow.title.clone()))
            .children(self.runs.iter().map(|run| {
                let id = run.id.clone();
                let (status, color, bg) = run_status(&run.status);
                let active = self.selected_run.as_ref() == Some(&id);
                column()
                    .id(SharedString::from(format!("run-{id}")))
                    .p_3()
                    .gap_2()
                    .rounded(px(11.))
                    .border_1()
                    .border_color(rgb(if active { 0xaedbc0 } else { BORDER }))
                    .bg(rgb(if active { 0xeaf8ef } else { SURFACE }))
                    .cursor_pointer()
                    .hover(|d| d.bg(rgb(MINT)))
                    .child(heading(run.created.clone(), 12.))
                    .child(row().child(badge(status, color, bg)))
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.selected_run = Some(id.clone());
                        app.selected_event = None;
                        cx.notify();
                    }))
            }));
        let Some(run) = self.selected_run() else {
            return row()
                .size_full()
                .child(history)
                .child(
                    column()
                        .flex_1()
                        .h_full()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .bg(rgb(CANVAS))
                        .child(icon("pulse", 32., GREEN))
                        .child(heading("No runs yet", 22.))
                        .child(caption("Run a workflow to inspect its steps and outputs."))
                        .child(button(
                            "first-run",
                            "Run graph",
                            Some("play"),
                            true,
                            cx,
                            |app, _, _, cx| app.open_run(cx),
                        )),
                )
                .into_any_element();
        };
        let (status, color, bg) = run_status(&run.status);
        let show_events = run
            .events
            .iter()
            .enumerate()
            .filter(|(_, e)| e.kind != "node_started");
        let detail = run.events.get(
            self.selected_event
                .unwrap_or(run.events.len().saturating_sub(1)),
        );
        let mut timeline = column()
            .id("timeline")
            .h_full()
            .flex_1()
            .min_w_0()
            .overflow_y_scroll()
            .p_5()
            .gap_3()
            .bg(rgb(CANVAS))
            .child(
                row()
                    .gap_3()
                    .child(heading("Execution trace", 24.))
                    .child(badge(status, color, bg)),
            )
            .child(caption(format!(
                "{} · Revision {}",
                run.created, run.snapshot.revision
            )))
            .child(
                column()
                    .rounded(px(11.))
                    .border_1()
                    .border_color(rgb(BORDER))
                    .bg(rgb(PAPER))
                    .p_3()
                    .gap_1()
                    .child(label("RUN BRIEF"))
                    .child(heading(run.question.clone(), 13.)),
            )
            .children(show_events.map(|(index, event)| {
                let selected = self
                    .selected_event
                    .unwrap_or(run.events.len().saturating_sub(1))
                    == index;
                let kind = event
                    .node
                    .as_deref()
                    .and_then(|id| run.snapshot.node(id))
                    .map(|node| node.kind);
                let (event_label, tone, _) = event_style(event);
                row()
                    .id(("event", index))
                    .gap_3()
                    .w_full()
                    .rounded(px(10.))
                    .p_3()
                    .cursor_pointer()
                    .border_1()
                    .border_color(rgb(if selected { 0xaedbc0 } else { BORDER }))
                    .bg(rgb(if selected { 0xe9f7ed } else { PAPER }))
                    .hover(|d| d.bg(rgb(MINT)))
                    .child(kind.map(|k| node_glyph(k, 32.)).unwrap_or_else(|| {
                        row()
                            .size(px(32.))
                            .justify_center()
                            .child(icon("pulse", 17., tone))
                    }))
                    .child(
                        column()
                            .min_w_0()
                            .gap_1()
                            .child(heading(event.message.clone(), 13.).truncate())
                            .child(caption(event_label)),
                    )
                    .on_click(cx.listener(move |app, _, _, cx| {
                        app.selected_event = Some(index);
                        cx.notify();
                    }))
            }));
        if run.status == "waiting" {
            let yes = run.id.clone();
            let no = run.id.clone();
            let title = run
                .events
                .iter()
                .rev()
                .find(|e| e.kind == "approval_required")
                .map(|e| e.message.clone())
                .unwrap_or_default();
            timeline = timeline.child(
                column()
                    .rounded(px(14.))
                    .p_4()
                    .gap_3()
                    .bg(rgb(0xfff7e8))
                    .border_1()
                    .border_color(rgb(0xf0dbad))
                    .child(label("APPROVAL REQUIRED"))
                    .child(heading(title, 16.))
                    .child(
                        row()
                            .gap_2()
                            .child(button(
                                "approve",
                                "Approve",
                                Some("check"),
                                true,
                                cx,
                                move |app, _, _, cx| app.resume_run(&yes, true, cx),
                            ))
                            .child(button(
                                "decline",
                                "Decline",
                                None,
                                false,
                                cx,
                                move |app, _, _, cx| app.resume_run(&no, false, cx),
                            )),
                    ),
            );
        }
        if self.active.as_ref().is_some_and(|(id, _)| id == &run.id) {
            timeline = timeline.child(button(
                "stop-run",
                "Stop run",
                Some("stop"),
                false,
                cx,
                |app, _, _, cx| app.stop_run(cx),
            ));
        }
        let mut inspector = column()
            .id("run-detail")
            .w(px(304.))
            .h_full()
            .flex_none()
            .overflow_y_scroll()
            .bg(rgb(PAPER))
            .border_l_1()
            .border_color(rgb(BORDER))
            .p_4()
            .gap_3()
            .child(heading("Step details", 16.))
            .child(label("WORKSPACE"))
            .child(caption(run.workspace.to_string_lossy().to_string()));
        if let Some(event) = detail {
            let (category, _, _) = event_style(event);
            inspector = inspector
                .child(label(category))
                .child(heading(event.message.clone(), 15.));
            if let Some(answer) = event
                .data
                .get("answer")
                .and_then(|v| v.as_str())
                .filter(|s| !s.is_empty())
            {
                inspector = inspector.child(label("ANSWER")).child(
                    column()
                        .p_3()
                        .rounded(px(10.))
                        .bg(rgb(SURFACE))
                        .text_size(px(13.))
                        .child(answer.to_owned()),
                );
            } else if !event.data.is_null() {
                inspector = inspector.child(label("STATE UPDATE")).child(
                    column()
                        .p_3()
                        .rounded(px(10.))
                        .bg(rgb(SURFACE))
                        .font_family("Menlo")
                        .text_size(px(11.))
                        .child(serde_json::to_string_pretty(&event.data).unwrap_or_default()),
                );
            }
        }
        row()
            .size_full()
            .child(history)
            .child(timeline)
            .child(inspector)
            .into_any_element()
    }

    fn python(&self, cx: &Context<Self>) -> AnyElement {
        let files = [
            "graph.py",
            "workflow.json",
            "run.py",
            "pyproject.toml",
            "uv.lock",
        ];
        let preview = self
            .code_previews
            .get(self.file)
            .and_then(|slot| slot.as_ref());
        let source = column()
            .min_w_0()
            .min_h_0()
            .flex_1()
            .h_full()
            .bg(rgb(CANVAS))
            .child(
                row()
                    .h(px(43.))
                    .flex_none()
                    .px_4()
                    .gap_2()
                    .bg(rgb(PAPER))
                    .border_b_1()
                    .border_color(rgb(BORDER))
                    .child(icon("code", 17., GREEN))
                    .child(heading(self.file, 12.))
                    .when(preview.is_some_and(|preview| preview.plain), |bar| {
                        bar.child(caption("Plain text preview for large file"))
                    }),
            )
            .when_some(preview, |column, preview| {
                let preview = preview.clone();
                let line_count = preview.lines.len();
                let widest = preview.widest;
                column.child(
                    uniform_list(
                        SharedString::from(format!("code-preview-{}", self.file)),
                        line_count,
                        move |visible, _, _| {
                            visible
                                .map(|index| {
                                    let line = &preview.lines[index];
                                    row()
                                        .h(px(20.))
                                        .text_size(px(12.))
                                        .font_family(crate::code::MONOSPACE)
                                        .min_w(px(
                                            (line.text.chars().count() as f32 * 8. + 68.).max(360.)
                                        ))
                                        .whitespace_nowrap()
                                        .child(
                                            div()
                                                .w(px(51.))
                                                .flex_none()
                                                .text_right()
                                                .pr_3()
                                                .text_color(rgb(MUTED))
                                                .child((index + 1).to_string()),
                                        )
                                        .child(
                                            StyledText::new(line.text.clone())
                                                .with_highlights(line.highlights.iter().cloned()),
                                        )
                                })
                                .collect::<Vec<_>>()
                        },
                    )
                    .with_width_from_item(Some(widest))
                    .with_horizontal_sizing_behavior(ListHorizontalSizingBehavior::Unconstrained)
                    .min_h_0()
                    .flex_1(),
                )
            })
            .when(preview.is_none(), |column| {
                column.child(div().p_4().child(caption("Loading preview…")))
            });
        row()
            .size_full()
            .child(
                column()
                    .w(px(198.))
                    .h_full()
                    .p_4()
                    .gap_2()
                    .flex_none()
                    .bg(rgb(PAPER))
                    .border_r_1()
                    .border_color(rgb(BORDER))
                    .child(heading("Project files", 16.))
                    .children(files.into_iter().map(|file| {
                        row()
                            .id(file)
                            .w_full()
                            .gap_2()
                            .px_2()
                            .h(px(34.))
                            .rounded(px(8.))
                            .bg(rgb(if self.file == file { MINT } else { PAPER }))
                            .cursor_pointer()
                            .hover(|d| d.bg(rgb(MINT)))
                            .child(icon(
                                if file.ends_with(".py") {
                                    "code"
                                } else {
                                    "file"
                                },
                                15.,
                                if self.file == file { GREEN } else { MUTED },
                            ))
                            .child(caption(file))
                            .on_click(cx.listener(move |app, _, _, cx| {
                                app.select_code_file(file, cx);
                            }))
                    })),
            )
            .child(source)
            .child(
                column()
                    .w(px(304.))
                    .h_full()
                    .p_5()
                    .gap_4()
                    .flex_none()
                    .bg(rgb(PAPER))
                    .border_l_1()
                    .border_color(rgb(BORDER))
                    .child(node_glyph(Kind::Python, 43.))
                    .child(heading("Export Python", 22.))
                    .child(caption("Save a standalone LangGraph project."))
                    .child(label("PROJECT INCLUDES"))
                    .children(
                        [
                            "Executable LangGraph graph",
                            "Editable workflow specification",
                            "Local runtime and dependencies",
                            "Version-locked environment",
                        ]
                        .into_iter()
                        .map(|line| {
                            row()
                                .gap_2()
                                .child(icon("check", 16., GREEN))
                                .child(caption(line))
                        }),
                    )
                    .child(label("RUN LOCALLY"))
                    .child(
                        column()
                            .rounded(px(9.))
                            .p_3()
                            .bg(rgb(SURFACE))
                            .text_size(px(11.))
                            .font_family("Menlo")
                            .child("uv run --locked python run.py")
                            .child("--input \"Your question\""),
                    )
                    .child(button(
                        "export-project",
                        "Export ZIP",
                        Some("download"),
                        true,
                        cx,
                        |app, _, _, cx| app.export_workflow(cx),
                    ))
                    .child(button(
                        "import-from-export",
                        "Import workflow",
                        Some("folder"),
                        false,
                        cx,
                        |app, _, window, cx| app.import_workflow(window, cx),
                    ))
                    .child(caption(
                        "Edit workflow.json or a node’s Python file and import the project again.",
                    )),
            )
            .into_any_element()
    }

    fn dialog(&self, dialog: Dialog, cx: &Context<Self>) -> AnyElement {
        let node = self
            .selected
            .as_deref()
            .and_then(|id| self.workflow.node(id));
        let mut content = glass(column())
            .id("modal-content")
            .w(px(match dialog {
                Dialog::PythonNode => 760.,
                Dialog::Model => 590.,
                _ => 506.,
            }))
            .max_h(px(575.))
            .overflow_y_scroll()
            .rounded(px(22.))
            .p_6()
            .gap_3()
            .occlude()
            .child(
                row()
                    .justify_between()
                    .child(heading(
                        match dialog {
                            Dialog::NewProject => "New project".into(),
                            Dialog::RenameProject => "Rename project".into(),
                            Dialog::Model => "Model settings".into(),
                            Dialog::PythonNode => node
                                .map(|n| format!("Python · {}", n.title))
                                .unwrap_or_else(|| "Node Python".into()),
                            Dialog::Run => format!("Run {}", self.workflow.title),
                        },
                        23.,
                    ))
                    .child(
                        button(
                            "close-dialog",
                            "",
                            Some("close"),
                            false,
                            cx,
                            |app, _, _, cx| {
                                app.dialog = None;
                                app.notice = None;
                                cx.notify();
                            },
                        )
                        .size(px(31.)),
                    ),
            );
        match dialog {
            Dialog::NewProject => {
                content = content.child(label("START FROM A TEMPLATE")).child(
                    row()
                        .gap_2()
                        .child(button(
                            "template-support",
                            "Support triage",
                            Some("graph"),
                            true,
                            cx,
                            |app, _, window, cx| app.new_workflow(true, window, cx),
                        ))
                        .child(button(
                            "template-qa",
                            "Question and answer",
                            Some("agent"),
                            false,
                            cx,
                            |app, _, window, cx| app.new_workflow(false, window, cx),
                        )),
                );
            }
            Dialog::RenameProject => {
                content = content.child(label("PROJECT NAME")).child(
                    row()
                        .gap_2()
                        .child(Input::new(&self.fields.workflow_name).flex_1())
                        .child(button(
                            "rename-flow",
                            "Rename",
                            None,
                            true,
                            cx,
                            |app, _, _, cx| app.rename_workflow(cx),
                        )),
                );
            }
            Dialog::Model => {
                let provider = self.model_provider;
                let triage = node.is_some_and(|node| node.kind == Kind::Triage);
                content = content
                    .child(row().gap_2().children(ModelProvider::ALL.into_iter().map(|choice| {
                        let title = if triage && choice == ModelProvider::Offline { "Keywords" } else { choice.label() };
                        button(title, title, None, provider == choice, cx,
                            move |app, _, window, cx| app.choose_model_provider(choice, window, cx))
                    })))
                    .when(matches!(provider, ModelProvider::Ollama | ModelProvider::Compatible), |d| {
                        d.child(label("API BASE URL"))
                            .child(Input::new(&self.fields.model_url).w_full())
                    })
                    .when(provider == ModelProvider::Ollama, |d| {
                        d.child(
                            row().justify_between().gap_3()
                                .child(caption("Start Ollama and select an installed model."))
                                .child(button("ollama-models", if self.probing { "Checking…" } else { "Find local models" },
                                    Some("search"), false, cx, |app, _, _, cx| app.test_model(true, cx))),
                        )
                        .when(!self.model_options.is_empty(), |d| {
                            d.child(
                                row().flex_wrap().gap_2().children(self.model_options.iter().map(|model| {
                                    let model = model.clone();
                                    button(SharedString::from(format!("ollama-{model}")), model.clone(), None,
                                        false, cx, move |app, _, window, cx| {
                                            app.fields.model_name.update(cx, |input, cx| input.set_value(model.clone(), window, cx));
                                            app.model_options.clear();
                                            app.notice = None;
                                            cx.notify();
                                        })
                                })),
                            )
                        })
                    })
                    .when(provider != ModelProvider::Offline, |d| {
                        d.child(row().gap_3()
                            .child(column().flex_1().gap_2().child(label("MODEL ID"))
                                .child(Input::new(&self.fields.model_name).w_full()))
                            .child(column().w(px(152.)).gap_2().child(label("MAX OUTPUT TOKENS"))
                                .child(Input::new(&self.fields.model_limit).w_full())))
                    })
                    .when(provider == ModelProvider::OpenAi, |d| {
                        d.child(label("OPENAI API KEY"))
                            .child(Input::new(&self.fields.api_key).w_full())
                            .child(caption("The key stays in this app session. You can also set OPENAI_API_KEY."))
                    })
                    .when(provider == ModelProvider::Compatible, |d| {
                        d.child(label("API KEY (OPTIONAL)"))
                            .child(Input::new(&self.fields.compatible_key).w_full())
                            .child(caption("The session key is scoped to this URL. Leave blank to reuse its key or connect to a server without one."))
                    })
                    .when(provider == ModelProvider::Offline, |d| {
                        d.child(caption(if triage {
                            "Choose a route using the repository keywords in the node inspector."
                        } else {
                            "Returns text and citations from earlier nodes without calling a language model."
                        }))
                    })
                    .child(
                        row().justify_end().gap_2()
                            .when(provider != ModelProvider::Offline, |r| {
                                r.child(button("test-model", if self.probing { "Checking…" } else { "Test connection" },
                                    Some("pulse"), false, cx, |app, _, _, cx| app.test_model(false, cx)))
                            })
                            .child(button("save-model", "Save model", Some("check"), true, cx,
                                |app, _, _, cx| app.save_model(cx))),
                    );
            }
            Dialog::PythonNode => {
                let python_tool = node.is_some_and(|node| node.kind == Kind::Python);
                content = content
                    .child(caption(if python_tool {
                        "Define run(state) and return the fields to update. Saved code replaces the built-in operation."
                    } else {
                        "Define run(state) and return the fields to update after this node’s built-in action."
                    }))
                    .child(Input::new(&self.fields.python).font_family(crate::code::MONOSPACE).w_full().h(px(315.)))
                    .child(caption("Runs after approval as your local user in the selected workspace."))
                    .child(
                        row().justify_end().gap_2()
                            .when(node.is_some_and(|node| !node.python.is_empty()), |r| {
                                r.child(button("reset-node-python", "Remove custom code", None, false, cx,
                                    |app, _, _, cx| app.save_python(true, cx)))
                            })
                            .child(button("check-node-python", if self.probing { "Checking…" } else { "Check syntax" },
                                None, false, cx, |app, _, _, cx| app.test_python(cx)))
                            .child(button("save-node-python", "Save Python", Some("check"), true, cx,
                                |app, _, _, cx| app.save_python(false, cx))),
                    );
            }
            Dialog::Run => {
                content = content
                    .child(caption("The run uses the current saved workflow revision."))
                    .child(label("RUN BRIEF"))
                    .child(Input::new(&self.fields.question).w_full().h(px(70.)))
                    .child(caption("Describe the task and what counts as done. The graph determines which steps run."))
                    .child(label("WORKSPACE"))
                    .child(
                        row()
                            .justify_between()
                            .gap_3()
                            .child(
                                caption(self.workspace.to_string_lossy().to_string())
                                    .flex_1()
                                    .truncate(),
                            )
                            .child(button(
                                "choose-workspace",
                                "Choose folder",
                                Some("folder"),
                                false,
                                cx,
                                |app, _, _, cx| app.select_workspace(cx),
                            )),
                    )
                    .when(
                        self.workflow.nodes.iter().any(|node| {
                            node.kind == Kind::Subgraph
                                || (node.kind.uses_model()
                                    && node.provider() == ModelProvider::OpenAi)
                        }),
                        |d| {
                            d.child(label("OPENAI API KEY"))
                                .child(Input::new(&self.fields.api_key).w_full())
                                .child(caption(
                                    "Uses the key from Model settings or OPENAI_API_KEY.",
                                ))
                        },
                    )
                    .child(
                        row()
                            .justify_end()
                            .gap_2()
                            .child(button(
                                "cancel-setup",
                                "Cancel",
                                None,
                                false,
                                cx,
                                |app, _, _, cx| {
                                    app.dialog = None;
                                    cx.notify();
                                },
                            ))
                            .child(button(
                                "run-locally",
                                "Run locally",
                                Some("play"),
                                true,
                                cx,
                                |app, _, _, cx| app.start_run(cx),
                            )),
                    );
            }
        }
        row()
            .id("modal-backdrop")
            .absolute()
            .inset_0()
            .justify_center()
            .bg(rgba(0x10231a70))
            .occlude()
            .child(content)
            .into_any_element()
    }
}

fn event_style(event: &Event) -> (&'static str, u32, u32) {
    match event.kind.as_str() {
        "node_finished" => ("Node completed", GREEN, MINT),
        "approval_required" => ("Waiting for approval", WARN, 0xfaeed8),
        "run_started" => ("Run started", 0x225e83, 0xe5f0f8),
        "run_resumed" => ("Run resumed", 0x225e83, 0xe5f0f8),
        "completed" => ("Succeeded", GREEN, MINT),
        "failed" => ("Failed", RED, 0xfae9ef),
        "cancelled" => ("Stopped", MUTED, SURFACE),
        _ => ("Event", MUTED, SURFACE),
    }
}

impl Render for Studio {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = match self.view {
            View::Projects => self.projects(cx),
            View::Builder => row()
                .size_full()
                .min_h_0()
                .child(self.graph(window, cx))
                .when(self.inspector_open, |el| el.child(self.inspector(cx)))
                .into_any_element(),
            View::Runs => self.run_history(cx),
            View::Python => self.python(cx),
        };
        column()
            .id("studio")
            .relative()
            .size_full()
            .overflow_hidden()
            .font_family("Inter")
            .bg(rgb(PAPER))
            .text_color(rgb(INK))
            .on_key_down(cx.listener(|app, event: &KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    if app.dialog.is_some() {
                        app.dialog = None;
                    } else if app.node_move.take().is_some() {
                        app.pan_start = None;
                    } else if app.connection.is_some() {
                        app.connection = None;
                    } else {
                        app.library_open = false;
                    }
                    cx.notify();
                }
            }))
            .when(
                cfg!(target_os = "macos") || self.view != View::Projects,
                |d| d.child(self.header(cx)),
            )
            .child(
                div()
                    .relative()
                    .flex_1()
                    .min_h_0()
                    .w_full()
                    .overflow_hidden()
                    .when(matches!(self.view, View::Runs | View::Python), |d| {
                        d.pt(px(TAB_CLEARANCE)).bg(rgb(CANVAS))
                    })
                    .child(body)
                    .when(self.view != View::Projects, |d| {
                        d.child(self.workspace_tabs(cx))
                    }),
            )
            .when_some(self.dialog, |d, dialog| d.child(self.dialog(dialog, cx)))
            .when_some(self.notice.as_ref(), |d, (message, error)| {
                d.child(
                    glass(row())
                        .absolute()
                        .right(px(22.))
                        .bottom(px(20.))
                        .gap_3()
                        .max_w(px(580.))
                        .rounded(px(12.))
                        .p_3()
                        .child(icon(
                            if *error { "shield" } else { "check" },
                            19.,
                            if *error { RED } else { GREEN },
                        ))
                        .child(
                            div()
                                .flex_1()
                                .text_size(px(13.))
                                .text_color(rgb(if *error { RED } else { GREEN }))
                                .child(message.clone()),
                        )
                        .child(
                            button(
                                "dismiss-notice",
                                "",
                                Some("close"),
                                false,
                                cx,
                                |app, _, _, cx| {
                                    app.notice = None;
                                    cx.notify();
                                },
                            )
                            .size(px(26.)),
                        ),
                )
            })
    }
}
