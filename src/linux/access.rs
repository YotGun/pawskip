//! The panel for Orca and other assistive programs. It is one drawing without
//! real buttons, so this describes its parts.
use super::{cmd, Line, Word, SIZE};
use crate::app::{paw_input, paw_part, Part};
use accesskit::{
    Action, ActionData, ActionHandler, ActionRequest, ActivationHandler, Affine,
    DeactivationHandler, Node, NodeId, Rect, Role, Toggled, TreeId, TreeInfo, TreeUpdate,
};
use accesskit_unix::Adapter;

/// A command of this file only: sets the slider.
pub const SET: i32 = 100;
const ROOT: NodeId = NodeId(1);
const FIRST: u64 = 2;

struct Asks(Line);
impl ActivationHandler for Asks {
    fn request_initial_tree(&mut self) -> Option<TreeUpdate> {
        self.0.say(Word::Read);
        None
    }
}
impl ActionHandler for Asks {
    fn do_action(&mut self, request: ActionRequest) {
        let Some(part) = request.target_node.0.checked_sub(FIRST) else {
            return;
        };
        let part = part as u32;
        // The numbers are those of `paw_input`.
        self.0.say(match (request.action, request.data) {
            (Action::Click, _) => Word::Use(25, part, 0.),
            (Action::Focus, _) => Word::Use(27, part, 0.),
            (Action::Increment, _) => Word::Use(26, part, 1.),
            (Action::Decrement, _) => Word::Use(26, part, -1.),
            (Action::SetValue, Some(ActionData::NumericValue(v))) => Word::Use(SET, part, v as f32),
            _ => return,
        });
    }
}
impl DeactivationHandler for Asks {
    fn deactivate_accessibility(&mut self) {}
}

/// Moves the slider in its own steps until it is there.
pub fn set(part: u32, value: f32) {
    for _ in 0..100 {
        let far = value - paw_part(part).value as f32;
        if far.abs() < 2. {
            break;
        }
        paw_input(26, part as f32, far.signum());
    }
}

fn name(part: &Part) -> String {
    let text = unsafe { std::slice::from_raw_parts(part.label, part.length as usize) };
    String::from_utf8_lossy(text).into_owned()
}
fn describe(scale: f32) -> TreeUpdate {
    use crate::model::Settings;
    let mut nodes = vec![];
    let mut ids = vec![];
    for i in 0.. {
        let part = paw_part(i);
        if part.w <= 0. {
            break;
        }
        let mut node = Node::new(match part.role {
            1 => Role::RadioButton,
            2 => Role::Switch,
            3 => Role::Slider,
            _ => Role::Button,
        });
        node.set_label(name(&part));
        node.set_bounds(Rect {
            x0: part.x as f64,
            y0: part.y as f64,
            x1: (part.x + part.w) as f64,
            y1: (part.y + part.h) as f64,
        });
        node.add_action(Action::Focus);
        match part.role {
            1 | 2 => {
                node.set_toggled(Toggled::from(part.on != 0));
                node.add_action(Action::Click);
            }
            3 => {
                node.set_numeric_value(part.value as f64);
                node.set_min_numeric_value(Settings::MIN as f64);
                node.set_max_numeric_value(Settings::MAX as f64);
                node.set_numeric_value_step(2.);
                node.add_action(Action::Increment);
                node.add_action(Action::Decrement);
                node.add_action(Action::SetValue);
            }
            _ => node.add_action(Action::Click),
        }
        let id = NodeId(FIRST + i as u64);
        ids.push(id);
        nodes.push((id, node));
    }
    let mut root = Node::new(Role::Window);
    root.set_label("Pawskip");
    root.set_transform(Affine::scale(scale as f64));
    root.set_children(ids);
    root.set_bounds(Rect {
        x0: 0.,
        y0: 0.,
        x1: SIZE.0 as f64,
        y1: SIZE.1 as f64,
    });
    nodes.push((ROOT, root));
    let focus = cmd(28);
    TreeUpdate {
        nodes,
        tree: Some(TreeInfo::new(ROOT)),
        tree_id: TreeId::ROOT,
        focus: if focus < 0 {
            ROOT
        } else {
            NodeId(FIRST + focus as u64)
        },
    }
}

/// It waits on the bus and costs nothing until a screen reader comes.
pub struct Reader(Adapter);
impl Reader {
    pub fn new(line: Line) -> Self {
        let asks = || Asks(line.clone());
        Self(Adapter::new(asks(), asks(), asks()))
    }
    pub fn focus(&mut self, on: bool) {
        self.0.update_window_focus_state(on);
    }
    /// Says what changed.
    pub fn update(&mut self, scale: f32) {
        self.0.update_if_active(|| describe(scale));
    }
    /// Where the panel is on the screen, in pixels.
    pub fn place(&mut self, at: [f64; 4]) {
        let [x, y, w, h] = at;
        let all = Rect {
            x0: x,
            y0: y,
            x1: x + w,
            y1: y + h,
        };
        self.0.set_root_window_bounds(all, all);
    }
}
