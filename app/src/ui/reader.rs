//! Lets screen readers read and press what is painted, through AccessKit.
use super::host::{post, Task};
use super::view::{Id, Node as Thing, Role as Kind};
use accesskit::{Action, ActionHandler, ActionRequest, ActivationHandler, Live, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate};
use accesskit_windows::{Adapter, QueuedEvents};
use std::cell::RefCell;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::rc::Rc;
use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};

const ROOT: NodeId = NodeId(0);

#[derive(Default)]
struct State {
    things: Vec<Thing>,
    focus: Option<Id>,
    scale: f64,
}

struct Source(Rc<RefCell<State>>);

struct Presser {
    popup: bool,
}

pub struct Reader {
    adapter: Adapter,
    state: Rc<RefCell<State>>,
}

fn number(id: Id) -> NodeId {
    let mut hasher = DefaultHasher::new();
    id.hash(&mut hasher);
    NodeId(hasher.finish() | 1)
}

fn tree(state: &State) -> TreeUpdate {
    let mut root = Node::new(Role::Window);
    root.set_label("Ask Claude");
    root.set_children(state.things.iter().map(|t| number(t.id)).collect::<Vec<_>>());
    let mut nodes = vec![(ROOT, root)];
    for t in &state.things {
        let role = match t.role {
            Kind::Button => Role::Button,
            Kind::Choice => Role::RadioButton,
            Kind::Switch => Role::Switch,
            Kind::Field => Role::TextInput,
            Kind::Words | Kind::Told => Role::Label,
            Kind::Track => Role::ScrollBar,
        };
        let mut node = Node::new(role);
        let s = state.scale;
        node.set_bounds(Rect { x0: t.area.x * s, y0: t.area.y * s, x1: t.area.right() * s, y1: t.area.bottom() * s });
        if role == Role::Label { node.set_value(t.name.clone()) } else { node.set_label(t.name.clone()) }
        if let Some(value) = &t.value {
            node.set_value(value.clone());
        }
        match t.role {
            Kind::Choice | Kind::Switch => node.set_toggled(if t.on { Toggled::True } else { Toggled::False }),
            Kind::Told => node.set_live(Live::Polite),
            _ => {}
        }
        if t.id == Id::Pick {
            node.set_expanded(t.on);
        }
        if t.off {
            node.set_disabled();
        }
        if t.pressable() {
            node.add_action(Action::Click);
            node.add_action(Action::Focus);
        }
        nodes.push((number(t.id), node));
    }
    let focus = state.focus.filter(|id| state.things.iter().any(|t| t.id == *id)).map_or(ROOT, number);
    TreeUpdate { nodes, tree: Some(TreeInfo::new(ROOT)), tree_id: TreeId::ROOT, focus }
}

impl ActivationHandler for Source {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        Some(tree(&self.0.borrow()))
    }
}

impl ActionHandler for Presser {
    fn do_action(&mut self, request: ActionRequest) {
        if request.action == Action::Click || request.action == Action::Focus {
            post(Task::Press { popup: self.popup, id: request.target_node.0, focus: request.action == Action::Focus });
        }
    }
}

/// What the number a screen reader pressed stands for.
pub fn find(things: &[Thing], wanted: u64) -> Option<Id> {
    things.iter().map(|t| t.id).find(|id| number(*id).0 == wanted)
}

impl Reader {
    pub fn new(window: HWND, popup: bool) -> Reader {
        Reader { adapter: Adapter::new(window, false, Presser { popup }), state: Rc::default() }
    }

    /// Answers a program that asks what is in the window. The answer is given once nothing is held anymore.
    pub fn asked(&mut self, w: WPARAM, l: LPARAM) -> Option<Box<dyn FnOnce() -> LRESULT>> {
        let answer = self.adapter.handle_wm_getobject(w, l, &mut Source(self.state.clone()))?;
        Some(Box::new(move || answer.into()))
    }

    pub fn focused(&mut self, on: bool) -> Option<QueuedEvents> {
        self.adapter.update_window_focus_state(on)
    }

    pub fn update(&mut self, things: Vec<Thing>, focus: Option<Id>, scale: f64) -> Option<QueuedEvents> {
        let mut state = self.state.borrow_mut();
        if state.things == things && state.focus == focus && state.scale == scale {
            return None;
        }
        *state = State { things, focus, scale };
        self.adapter.update_if_active(|| tree(&state))
    }
}
