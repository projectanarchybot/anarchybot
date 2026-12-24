//! What comes next on a path, worked out from where each of its steps stands and nothing else.
//! A way only leads to a later step, so one pass in order settles every step.

use super::Way;
use crate::{RunState, Stand};

/// Steps of one run that may be under way together.
pub const MOST_AT_ONCE: usize = 5;

/// A step, as far as what comes next goes.
#[derive(Debug, Clone)]
pub(super) struct Node {
    pub(super) ways: Vec<Way>,
    pub(super) stand: Stand,
    /// Which way it was left by, where there was one to choose.
    pub(super) chosen: Option<u32>,
}

/// The steps to begin now, and those no way reaches any more.
#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Next {
    pub(super) begin: Vec<u32>,
    pub(super) off: Vec<u32>,
}

/// Whether the ways are one to choose between, and not all to be taken at once: those say when.
pub fn chooses(ways: &[Way]) -> bool {
    ways.len() > 1 && ways.iter().any(|way| way.when.is_some())
}

/// Whether a way out of a step that is done was walked.
fn walks(from: &Node, way: &Way) -> bool {
    !chooses(&from.ways) || from.chosen == Some(way.to)
}

/// A step begins when everything that leads to it ended and some of it was walked.
pub(super) fn next(nodes: &[Node]) -> Next {
    let mut stands: Vec<Stand> = nodes.iter().map(|node| node.stand).collect();
    let mut at_once = stands.iter().filter(|stand| **stand == Stand::On).count();
    let mut next = Next::default();
    for position in 0..nodes.len() {
        if stands[position] != Stand::Wait {
            continue;
        }
        let to = u32::try_from(position).unwrap_or(u32::MAX);
        let mut walked = position == 0;
        let mut open = false;
        for (from, source) in nodes.iter().enumerate().take(position) {
            for way in source.ways.iter().filter(|way| way.to == to) {
                match stands[from] {
                    Stand::Done => walked |= walks(source, way),
                    Stand::Off => {}
                    Stand::Wait | Stand::On | Stand::Failed | Stand::Stopped => open = true,
                }
            }
        }
        if open {
            continue;
        }
        if !walked {
            stands[position] = Stand::Off;
            next.off.push(to);
        } else if at_once < MOST_AT_ONCE {
            at_once += 1;
            stands[position] = Stand::On;
            next.begin.push(to);
        }
    }
    next
}

/// How a run with nothing left under way ended. `None` while it goes on.
pub(super) fn ended(stands: impl IntoIterator<Item = Stand>) -> Option<RunState> {
    let mut state = RunState::Done;
    for stand in stands {
        match stand {
            Stand::On => return None,
            Stand::Stopped => state = RunState::Stopped,
            Stand::Failed if state == RunState::Done => state = RunState::Failed,
            Stand::Failed | Stand::Wait | Stand::Done | Stand::Off => {}
        }
    }
    Some(state)
}

/// Which steps are on some way from `from`, itself among them.
fn after(nodes: &[Node], from: usize) -> Vec<bool> {
    let mut reached = vec![false; nodes.len()];
    if let Some(first) = reached.get_mut(from) {
        *first = true;
    }
    for position in from..nodes.len() {
        if reached[position] {
            for way in &nodes[position].ways {
                if let Some(next) = reached.get_mut(way.to as usize) {
                    *next = true;
                }
            }
        }
    }
    reached
}

/// Which steps have a way that gets to `to`, itself among them.
pub fn leading_to(ways: &[&[Way]], to: usize) -> Vec<bool> {
    let mut leads = vec![false; ways.len()];
    for position in (0..ways.len()).rev() {
        leads[position] = position == to
            || ways[position]
                .iter()
                .any(|way| leads.get(way.to as usize) == Some(&true));
    }
    leads
}

/// The steps to do again when `from` sends back to `to`: `to`, those between the two, and those
/// after `to` that did not happen. What is ready on another way stays, and is not done again.
pub(super) fn again(nodes: &[Node], from: u32, to: u32) -> Vec<u32> {
    let ways: Vec<&[Way]> = nodes.iter().map(|node| node.ways.as_slice()).collect();
    let between = leading_to(&ways, from as usize);
    let after = after(nodes, to as usize);
    (0_u32..)
        .zip(nodes)
        .zip(between.into_iter().zip(after))
        .filter(|((_, node), (between, after))| {
            *after && (*between || matches!(node.stand, Stand::Wait | Stand::Off))
        })
        .map(|((position, _), _)| position)
        .collect()
}

#[cfg(test)]
mod tests {
    use anyhow::{Result, ensure};

    use super::*;

    fn node(to: &[u32]) -> Node {
        Node {
            ways: to.iter().map(|&to| Way::new(to, "")).collect(),
            stand: Stand::Wait,
            chosen: None,
        }
    }

    fn with(mut node: Node, stand: Stand) -> Node {
        node.stand = stand;
        node
    }

    #[test]
    fn steps_that_begin_at_once_are_joined_when_all_of_them_ended() {
        let mut nodes = [node(&[1, 2]), node(&[3]), node(&[3]), node(&[])];
        nodes[0].stand = Stand::Done;
        assert_eq!(next(&nodes).begin, [1, 2]);

        nodes[1].stand = Stand::Done;
        nodes[2].stand = Stand::On;
        assert_eq!(next(&nodes), Next::default());

        nodes[2].stand = Stand::Done;
        assert_eq!(next(&nodes).begin, [3]);
    }

    #[test]
    fn a_way_not_chosen_is_off_and_holds_nothing_back() {
        let mut first = with(node(&[1, 2]), Stand::Done);
        for (way, when) in first.ways.iter_mut().zip(["a", "b"]) {
            way.when = Some(when.to_owned());
        }
        first.chosen = Some(2);
        let nodes = [first, node(&[3]), node(&[3]), node(&[])];

        let found = next(&nodes);

        assert_eq!((found.off, found.begin), (vec![1], vec![2]));
    }

    #[test]
    fn no_more_than_five_are_under_way() {
        let nodes: Vec<Node> = std::iter::once(with(node(&[1, 2, 3, 4, 5, 6]), Stand::Done))
            .chain((0..6).map(|_| node(&[])))
            .collect();

        assert_eq!(next(&nodes).begin, [1, 2, 3, 4, 5]);
    }

    #[test]
    fn going_back_leaves_what_is_ready_on_the_other_way() {
        let nodes = [
            with(node(&[1, 2]), Stand::Done),
            with(node(&[3]), Stand::Done),
            with(node(&[3]), Stand::Done),
            with(node(&[4]), Stand::On),
            node(&[]),
        ];

        assert_eq!(again(&nodes, 3, 1), [1, 3, 4]);
        assert_eq!(again(&nodes, 3, 0), [0, 1, 2, 3, 4]);
    }

    #[test]
    fn a_failure_is_how_it_ends_unless_the_person_stopped_it() {
        assert_eq!(ended([Stand::Done, Stand::On, Stand::Failed]), None);
        assert_eq!(ended([Stand::Failed, Stand::Wait]), Some(RunState::Failed));
        assert_eq!(
            ended([Stand::Stopped, Stand::Failed]),
            Some(RunState::Stopped)
        );
        assert_eq!(ended([Stand::Done, Stand::Off]), Some(RunState::Done));
    }

    /// Numbers that look like chance and come out the same every time.
    struct Chance(u64);

    impl Chance {
        fn below(&mut self, most: u64) -> u64 {
            self.0 ^= self.0 << 13;
            self.0 ^= self.0 >> 7;
            self.0 ^= self.0 << 17;
            self.0 % most
        }
    }

    /// A step of a made-up path, with where it sends back to and how many times.
    struct Made {
        node: Node,
        back: Option<(u32, u32)>,
    }

    /// A path of 1 to 12 steps as the server takes them: every step on a way from the first.
    fn path(chance: &mut Chance) -> Vec<Made> {
        let count = 1 + chance.below(12) as u32;
        let mut tos: Vec<Vec<u32>> = vec![Vec::new(); count as usize];
        for to in 1..count {
            tos[chance.below(u64::from(to)) as usize].push(to);
            let other = chance.below(u64::from(to)) as usize;
            if chance.below(3) == 0 && !tos[other].contains(&to) {
                tos[other].push(to);
            }
        }
        let chosen: Vec<bool> = tos.iter().map(|_| chance.below(2) == 0).collect();
        let mut made: Vec<Made> = tos
            .iter()
            .zip(chosen)
            .map(|(to, choice)| {
                let mut node = node(to);
                if choice {
                    for way in &mut node.ways {
                        way.when = Some(format!("{}", way.to));
                    }
                }
                Made { node, back: None }
            })
            .collect();
        let ways: Vec<Vec<Way>> = made.iter().map(|one| one.node.ways.clone()).collect();
        let ways: Vec<&[Way]> = ways.iter().map(Vec::as_slice).collect();
        for position in 1..count {
            let leads = leading_to(&ways, position as usize);
            let to = chance.below(u64::from(position)) as u32;
            if leads[to as usize] && chance.below(3) == 0 {
                made[position as usize].back = Some((to, 1 + chance.below(5) as u32));
            }
        }
        made
    }

    /// Walks a path as the server does, with what each step does left to chance. Returns how many
    /// times a step ended.
    fn walk(made: &[Made], chance: &mut Chance) -> Result<(RunState, usize)> {
        let mut nodes: Vec<Node> = made.iter().map(|one| one.node.clone()).collect();
        let mut sent = vec![0; nodes.len()];
        let mut turns = 0;
        loop {
            let found = next(&nodes);
            for &position in &found.off {
                nodes[position as usize].stand = Stand::Off;
            }
            for &position in &found.begin {
                nodes[position as usize].stand = Stand::On;
            }
            let on: Vec<usize> = (0..nodes.len())
                .filter(|&at| nodes[at].stand == Stand::On)
                .collect();
            ensure!(on.len() <= MOST_AT_ONCE, "too many under way");
            if on.is_empty() {
                let state = ended(nodes.iter().map(|node| node.stand));
                return Ok((state.unwrap_or(RunState::Running), turns));
            }
            turns += 1;
            ensure!(turns <= 12 * 61, "a run that goes round");
            let at = on[chance.below(on.len() as u64) as usize];
            match (chance.below(12), made[at].back) {
                (0, _) => nodes[at].stand = Stand::Failed,
                (1, _) => nodes[at].stand = Stand::Stopped,
                (2..=8, Some((to, times))) if sent[at] < times => {
                    sent[at] += 1;
                    for position in again(&nodes, at as u32, to) {
                        nodes[position as usize].stand = Stand::Wait;
                        nodes[position as usize].chosen = None;
                    }
                }
                _ => {
                    let ways = &nodes[at].ways;
                    if chooses(ways) {
                        let way = chance.below(ways.len() as u64) as usize;
                        nodes[at].chosen = Some(ways[way].to);
                    }
                    nodes[at].stand = Stand::Done;
                }
            }
        }
    }

    #[test]
    fn any_path_walked_any_way_ends() -> Result<()> {
        for seed in 1..=4_000_u64 {
            let mut chance = Chance(seed.wrapping_mul(0x9E37_79B9_7F4A_7C15));
            let made = path(&mut chance);
            let (state, _) = walk(&made, &mut chance)?;
            ensure!(state != RunState::Running, "seed {seed} did not end");
        }
        Ok(())
    }
}
