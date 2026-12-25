//! The StateTree (docs/statetree.md): the one way a person decides. States
//! form a tree; what a person is doing is one path from the root down to
//! one leaf, kept in their `Record`, the one record of what they are
//! doing. Interrupts are checked before resuming a task. Outcome
//! transitions are checked after it runs. Both start at the leaf and
//! walk up to the root. Unreal's StateTree is the
//! model: "a general-purpose hierarchical state machine that combines
//! the Selectors from behavior trees with States and Transitions from
//! state machines".
//!
//! The system lives here; a game's tree (its states, their order, their
//! rules) lives with the game.

use glam::Vec3;

use crate::actor::ActorId;
use crate::learn::Choice;
use crate::survival::Need;

/// A state, by its place in the tree's list.
pub type StateId = usize;
/// The first state in a tree's list is its root.
pub const ROOT: StateId = 0;

/// What the active state is about.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum Target {
    #[default]
    None,
    /// A remembered thing: its memory key, where it is, and the need
    /// that sent them, if one did.
    Thing {
        key: u64,
        at: Vec3,
        need: Option<Need>,
    },
    /// A point on the ground.
    Point(Vec3),
    /// Who they fight or run from, and where the fight began.
    Threat { who: ActorId, began_at: Vec3 },
    /// A need met from what they carry.
    Need(Need),
    /// Someone carrying more than they need of what answers `need`, to
    /// trade with (crate::trade): who, and where they were.
    Trader { who: ActorId, at: Vec3, need: Need },
    /// A venue serves this need on arrival. The need reading from departure
    /// lets the same trip survive a save and confirms actual service.
    Service { at: Vec3, need: Need, before: f32 },
    /// A reserved position for an assignment. Ordinary points allow arm's reach.
    Standing(Vec3),
}

/// What a person is doing: the active leaf and what it is about. The
/// consumer keeps it on the person and hands it back each think.
#[derive(Clone, Copy, Debug, Default, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Record {
    pub state: Option<StateId>,
    pub target: Target,
}

impl Record {
    /// Finished tasks retain their target for context until the next selection.
    pub fn active_need(&self) -> Option<Need> {
        self.state?;
        match self.target {
            Target::Service { need, .. } | Target::Trader { need, .. } | Target::Need(need) => {
                Some(need)
            }
            Target::Thing { need, .. } => need,
            _ => None,
        }
    }
}

/// A task's answer each think.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Status {
    Running,
    Succeeded,
    Failed,
}

/// What a tree's rules are handed each think. It may borrow from the
/// person for that think (their memory, their personality), so it is a
/// type for every lifetime.
pub trait Context {
    type Of<'a>;
}

/// Whether a state can be entered now, handed what its parent (or the
/// state left) was about; the answer is what it will be about.
pub type Enter<X> = for<'a, 'b> fn(&'b mut <X as Context>::Of<'a>, &Target) -> Option<Target>;
/// What a leaf does each think.
pub type Task<X> = for<'a, 'b> fn(&'b mut <X as Context>::Of<'a>, &Target) -> Status;
/// Something that holds or not this think.
pub type Holds<X> = for<'a, 'b> fn(&'b mut <X as Context>::Of<'a>, &Target) -> bool;
/// What the person learned: handed the choices open, in the tree's
/// order, it answers the index of the one to take.
pub type Pick<X> = for<'a, 'b> fn(&'b mut <X as Context>::Of<'a>, &[Choice]) -> usize;

/// How a parent tries its children.
pub enum Select<X: Context> {
    /// The first child that can be entered.
    InOrder,
    /// What the person learned picks among the children that can be
    /// entered.
    Learned(Pick<X>),
}

/// When a transition fires.
pub enum When<X: Context> {
    /// The active task succeeded.
    Succeeded,
    /// The active task failed.
    Failed,
    /// Check before resuming a saved task, using fresh perceptions.
    /// Newly selected tasks have already been chosen from those perceptions.
    Interrupt(Holds<X>),
    /// Check after a task runs, including changes made by that task.
    Holds(Holds<X>),
}

/// Leave the active state and choose again, starting at `to`.
pub struct Transition<X: Context> {
    pub when: When<X>,
    pub to: StateId,
}

pub struct StateDef<X: Context> {
    pub name: &'static str,
    pub parent: Option<StateId>,
    /// What choosing this state means to the learning, for a child of a
    /// `Select::Learned` parent.
    pub choice: Option<Choice>,
    /// None: entered whenever asked, about what its parent is about.
    pub enter: Option<Enter<X>>,
    pub select: Select<X>,
    pub task: Option<Task<X>>,
    pub transitions: Vec<Transition<X>>,
}

pub struct StateTree<X: Context> {
    pub states: Vec<StateDef<X>>,
}

impl<X: Context> StateTree<X> {
    pub fn name(&self, state: StateId) -> &'static str {
        self.states[state].name
    }

    /// Whether `state` is `ancestor` or under it.
    pub fn is_under(&self, state: StateId, ancestor: StateId) -> bool {
        self.up_from(state).any(|s| s == ancestor)
    }

    /// `state`, then each parent up to the root.
    fn up_from(&self, state: StateId) -> impl Iterator<Item = StateId> + '_ {
        std::iter::successors(Some(state), |s| self.states[*s].parent)
    }

    fn children(&self, of: StateId) -> impl Iterator<Item = StateId> + '_ {
        (0..self.states.len()).filter(move |s| self.states[*s].parent == Some(of))
    }

    /// Walk down from `from` to a leaf that can be entered, and what it
    /// is about; `chose` gets each learned choice taken on the way.
    fn select(
        &self,
        from: StateId,
        ctx: &mut X::Of<'_>,
        about: &Target,
        chose: &mut Vec<Choice>,
    ) -> Option<(StateId, Target)> {
        let state = &self.states[from];
        let target = match state.enter {
            Some(enter) => enter(ctx, about)?,
            None => *about,
        };
        let children: Vec<StateId> = self.children(from).collect();
        if children.is_empty() {
            return Some((from, target));
        }
        match state.select {
            Select::InOrder => children
                .into_iter()
                .find_map(|c| self.select(c, ctx, &target, chose)),
            Select::Learned(pick) => {
                // Every child that can be entered is a choice; a child with
                // no choice named is never offered.
                let mut open = Vec::new();
                for c in children {
                    let Some(choice) = self.states[c].choice else {
                        continue;
                    };
                    let mut below = Vec::new();
                    if let Some((leaf, t)) = self.select(c, ctx, &target, &mut below) {
                        open.push((choice, leaf, t, below));
                    }
                }
                if open.is_empty() {
                    return None;
                }
                let choices: Vec<Choice> = open.iter().map(|o| o.0).collect();
                let (choice, leaf, t, below) = open.swap_remove(pick(ctx, &choices));
                chose.push(choice);
                chose.extend(below);
                Some((leaf, t))
            }
        }
    }

    /// One think: check for interruption, run the task, then fire the first transition from
    /// the leaf up, and choose again only then, starting where it
    /// points. A state chosen by a transition runs in the same think so
    /// the person acts on it at once; a state already run this think is
    /// not run twice. A task that ends with no transition to take leaves
    /// the person to choose again from the root at their next think (a
    /// failure goes up the tree to it). Answers the learned choices made,
    /// in order.
    pub fn think(&self, ctx: &mut X::Of<'_>, record: &mut Record) -> Vec<Choice> {
        let mut chose = Vec::new();
        let mut ran: Vec<StateId> = Vec::new();
        // Select before emitting actions. A change of destination can
        // select the very same walking leaf again. Running the old task
        // first would leave its action in place under the new target.
        let mut from = match record.state {
            Some(leaf) => self.up_from(leaf).find_map(|state| {
                self.states[state]
                    .transitions
                    .iter()
                    .find_map(|transition| match transition.when {
                        When::Interrupt(holds) if holds(ctx, &record.target) => Some(transition.to),
                        _ => None,
                    })
            }),
            None => Some(ROOT),
        };
        loop {
            if let Some(start) = from.take() {
                *record = match self.select(start, ctx, &record.target, &mut chose) {
                    Some((state, target)) => Record {
                        state: Some(state),
                        target,
                    },
                    None => Record::default(),
                };
            }
            let Some(leaf) = record.state else {
                return chose;
            };
            if ran.contains(&leaf) {
                return chose;
            }
            ran.push(leaf);
            let status = self.states[leaf]
                .task
                .map_or(Status::Succeeded, |task| task(ctx, &record.target));
            let target = record.target;
            let fired = self.up_from(leaf).find_map(|s| {
                self.states[s]
                    .transitions
                    .iter()
                    .find(|t| match t.when {
                        When::Interrupt(_) => false,
                        When::Succeeded => status == Status::Succeeded,
                        When::Failed => status == Status::Failed,
                        When::Holds(holds) => holds(ctx, &target),
                    })
                    .map(|t| t.to)
            });
            match (fired, status) {
                (Some(to), _) => from = Some(to),
                (None, Status::Running) => return chose,
                (None, _) => {
                    record.state = None;
                    return chose;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A test person: what their tasks answer, what holds, and a log of
    /// what ran.
    #[derive(Default)]
    struct Person {
        danger: bool,
        hungry: bool,
        walk: Option<Status>,
        entered: Vec<&'static str>,
        ran: Vec<&'static str>,
        offered: Vec<Choice>,
        take: usize,
    }

    struct Mind;
    impl Context for Mind {
        type Of<'a> = Person;
    }

    fn state(name: &'static str, parent: Option<StateId>) -> StateDef<Mind> {
        StateDef {
            name,
            parent,
            choice: None,
            enter: None,
            select: Select::InOrder,
            task: None,
            transitions: Vec::new(),
        }
    }

    const HIDE: StateId = 1;
    const LIFE: StateId = 2;
    const WALK: StateId = 4;

    fn enter_hide(p: &mut Person, t: &Target) -> Option<Target> {
        p.entered.push("hide");
        p.danger.then_some(*t)
    }
    fn hide(p: &mut Person, _: &Target) -> Status {
        p.ran.push("hide");
        Status::Running
    }
    fn safe(p: &mut Person, _: &Target) -> bool {
        !p.danger
    }
    fn danger(p: &mut Person, _: &Target) -> bool {
        p.danger
    }
    fn learned(p: &mut Person, offered: &[Choice]) -> usize {
        p.offered = offered.to_vec();
        p.take.min(offered.len() - 1)
    }
    fn enter_eat(p: &mut Person, _: &Target) -> Option<Target> {
        p.entered.push("eat");
        p.hungry.then_some(Target::Need(Need::Hunger))
    }
    fn eat(p: &mut Person, _: &Target) -> Status {
        p.ran.push("eat");
        p.hungry = false;
        Status::Succeeded
    }
    fn enter_walk(p: &mut Person, _: &Target) -> Option<Target> {
        p.entered.push("walk");
        Some(Target::Point(Vec3::X))
    }
    fn walk(p: &mut Person, _: &Target) -> Status {
        p.ran.push("walk");
        p.walk.unwrap_or(Status::Running)
    }

    /// root (in order): hide (when in danger), life (learned): eat (when
    /// hungry), walk. Life leaves for the root when danger comes.
    fn tree() -> StateTree<Mind> {
        let root = state("root", None);
        let mut hide_state = state("hide", Some(ROOT));
        hide_state.enter = Some(enter_hide);
        hide_state.task = Some(hide);
        hide_state.transitions.push(Transition {
            when: When::<Mind>::Holds(safe),
            to: ROOT,
        });
        let mut life = state("life", Some(ROOT));
        life.select = Select::<Mind>::Learned(learned);
        life.transitions.push(Transition {
            when: When::<Mind>::Holds(danger),
            to: ROOT,
        });
        let mut eat_state = state("eat", Some(LIFE));
        eat_state.choice = Some(Choice::GoToNeed);
        eat_state.enter = Some(enter_eat);
        eat_state.task = Some(eat);
        let mut walk_state = state("walk", Some(LIFE));
        walk_state.choice = Some(Choice::Wander);
        walk_state.enter = Some(enter_walk);
        walk_state.task = Some(walk);
        StateTree {
            states: vec![root, hide_state, life, eat_state, walk_state],
        }
    }

    #[test]
    fn the_first_child_in_order_that_can_be_entered_is_chosen() {
        let tree = tree();
        let mut p = Person {
            danger: true,
            ..Default::default()
        };
        let mut record = Record::default();
        tree.think(&mut p, &mut record);
        assert_eq!(record.state, Some(HIDE));
        p.danger = false;
        let mut record = Record::default();
        tree.think(&mut p, &mut record);
        assert!(
            tree.is_under(record.state.unwrap(), LIFE),
            "no danger: the day's life"
        );
    }

    #[test]
    fn a_running_task_keeps_its_state_and_nothing_is_chosen_again() {
        let tree = tree();
        let mut p = Person::default();
        let mut record = Record::default();
        tree.think(&mut p, &mut record);
        assert_eq!(record.state, Some(WALK));
        p.entered.clear();
        for _ in 0..5 {
            tree.think(&mut p, &mut record);
        }
        assert_eq!(record.state, Some(WALK));
        assert!(
            p.entered.is_empty(),
            "no state's enter was asked while walking: {:?}",
            p.entered
        );
        assert_eq!(p.ran.iter().filter(|r| **r == "walk").count(), 6);
    }

    #[test]
    fn a_transition_on_a_parent_takes_the_person_out_of_any_child() {
        let tree = tree();
        let mut p = Person::default();
        let mut record = Record::default();
        tree.think(&mut p, &mut record);
        assert_eq!(record.state, Some(WALK));
        p.danger = true;
        tree.think(&mut p, &mut record);
        assert_eq!(
            record.state,
            Some(HIDE),
            "danger on the life takes them out of the walk"
        );
        assert_eq!(
            p.ran.last(),
            Some(&"hide"),
            "and they hide in the same think"
        );
        p.danger = false;
        tree.think(&mut p, &mut record);
        assert!(
            tree.is_under(record.state.unwrap(), LIFE),
            "safe again: they choose again"
        );
    }

    #[test]
    fn a_task_that_ends_chooses_again_from_the_root_at_the_next_think() {
        let tree = tree();
        let mut p = Person {
            hungry: true,
            ..Default::default()
        };
        let mut record = Record::default();
        assert_eq!(tree.think(&mut p, &mut record), vec![Choice::GoToNeed]);
        assert_eq!(p.ran, vec!["eat"]);
        assert_eq!(record.state, None, "ate: nothing more this think");
        assert_eq!(tree.think(&mut p, &mut record), vec![Choice::Wander]);
        assert_eq!(
            record.state,
            Some(WALK),
            "the next think chose again from the root"
        );
        p.walk = Some(Status::Failed);
        tree.think(&mut p, &mut record);
        assert_eq!(record.state, None, "the walk failed");
        p.entered.clear();
        tree.think(&mut p, &mut record);
        assert!(
            p.entered.contains(&"walk"),
            "the failure went up to the root and they chose again"
        );
    }

    #[test]
    fn what_was_learned_picks_among_the_children() {
        let tree = tree();
        let mut p = Person {
            hungry: true,
            take: 1,
            ..Default::default()
        };
        let mut record = Record::default();
        let chose = tree.think(&mut p, &mut record);
        assert_eq!(
            p.offered,
            vec![Choice::GoToNeed, Choice::Wander],
            "offered in the tree's order"
        );
        assert_eq!(chose, vec![Choice::Wander]);
        assert_eq!(
            record,
            Record {
                state: Some(WALK),
                target: Target::Point(Vec3::X)
            }
        );
        assert!(p.hungry, "the eat was offered but not taken");
    }
}
