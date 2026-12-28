//! The process list as the user arranged it: sort, tree, filter, selection,
//! and the question before a process is ended. Behaviour is `systemPanel()`
//! in `docs/design/reference/src/6-system-game.js`.

use super::order::{Act, Order, Signal};
use super::process::Process;
use std::cmp::Ordering;
use std::collections::HashMap;
use std::time::Duration;

/// How long a button says `sure?`.
pub const SURE: Duration = Duration::from_millis(2500);

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Column {
    Pid,
    Program,
    Threads,
    User,
    Memory,
    #[default]
    Cpu,
}

impl Column {
    /// From left to right.
    pub const ALL: [Column; 6] =
        [Column::Pid, Column::Program, Column::Threads, Column::User, Column::Memory, Column::Cpu];

    pub fn name(self) -> &'static str {
        match self {
            Column::Pid => "pid",
            Column::Program => "program",
            Column::Threads => "threads",
            Column::User => "user",
            Column::Memory => "memory",
            Column::Cpu => "cpu",
        }
    }

    /// Names and pids go up, amounts go down.
    fn compare(self, a: &Process, b: &Process) -> Ordering {
        match self {
            Column::Pid => a.pid.cmp(&b.pid),
            Column::Program => caseless(&a.name, &b.name),
            Column::User => caseless(&a.user, &b.user),
            Column::Threads => b.threads.cmp(&a.threads),
            Column::Memory => b.memory.cmp(&a.memory),
            Column::Cpu => b.cpu.unwrap_or(0.0).total_cmp(&a.cpu.unwrap_or(0.0)),
        }
    }
}

fn caseless(a: &str, b: &str) -> Ordering {
    a.chars().flat_map(char::to_lowercase).cmp(b.chars().flat_map(char::to_lowercase))
}

/// The two buttons that ask before they act.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum End {
    Terminate,
    Kill,
}

/// The list. Every change arranges the rows again; reading them is free.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Table {
    processes: Vec<Process>,
    /// Which process is on each row, and how deep it hangs in the tree.
    rows: Vec<(usize, usize)>,
    cores: usize,
    sort: Column,
    reverse: bool,
    tree: bool,
    per_core: bool,
    filter: String,
    /// Pid and start.
    selected: Option<(i32, u64)>,
    /// The user picked it. A row the list selected by itself gets no orders.
    picked: bool,
    /// The button that asks, and until when.
    sure: Option<(End, Duration)>,
}

impl Table {
    /// The processes of a new tick. `cores` is the number of cpu threads.
    pub fn replace(&mut self, processes: Vec<Process>, cores: usize) {
        self.cores = cores;
        let old = std::mem::replace(&mut self.processes, processes);
        if self.selected.is_some() && self.selected().is_none() {
            // It ended. The next row takes its place, or the one before.
            let was = self.rows.iter().position(|&(i, _)| Some(id(&old[i])) == self.selected);
            let next = was.and_then(|at| {
                let (above, below) = self.rows.split_at(at);
                below.iter().chain(above.iter().rev()).map(|&(i, _)| id(&old[i])).find(|&id| self.find(id).is_some())
            });
            self.set_selected(next);
            self.picked = false;
        }
        self.arrange();
    }

    fn arrange(&mut self) {
        let words = self.filter.trim().to_lowercase();
        let found = |p: &Process| {
            words.is_empty() || format!("{} {} {} {}", p.name, p.command, p.user, p.pid).to_lowercase().contains(&words)
        };
        let mut order: Vec<usize> = (0..self.processes.len()).filter(|&i| found(&self.processes[i])).collect();
        order.sort_unstable_by(|&a, &b| {
            let (a, b) = (&self.processes[a], &self.processes[b]);
            let by = self.sort.compare(a, b);
            // Equal rows go by pid, so they do not change places every second.
            (if self.reverse { by.reverse() } else { by }).then(a.pid.cmp(&b.pid))
        });
        self.rows = if self.tree && words.is_empty() { self.hang(&order) } else { order.iter().map(|&i| (i, 0)).collect() };
    }

    /// The sorted processes as a tree: each one's children follow it.
    fn hang(&self, order: &[usize]) -> Vec<(usize, usize)> {
        let index: HashMap<i32, usize> = self.processes.iter().enumerate().map(|(i, p)| (p.pid, i)).collect();
        let mut children = vec![Vec::new(); self.processes.len()];
        let mut roots = Vec::new();
        for &i in order {
            match index.get(&self.processes[i].parent) {
                Some(&parent) if parent != i => children[parent].push(i),
                _ => roots.push(i),
            }
        }
        let mut rows = Vec::with_capacity(order.len());
        let mut placed = vec![false; self.processes.len()];
        // The second pass over `order` finds only rings, which have no root.
        for &root in roots.iter().chain(order) {
            let mut stack = vec![(root, 0)];
            while let Some((i, depth)) = stack.pop() {
                if !std::mem::replace(&mut placed[i], true) {
                    rows.push((i, depth));
                    stack.extend(children[i].iter().rev().map(|&child| (child, depth + 1)));
                }
            }
        }
        rows
    }

    /// The rows from top to bottom, with their depth in the tree.
    pub fn rows(&self) -> impl ExactSizeIterator<Item = (&Process, usize)> {
        self.rows.iter().map(|&(i, depth)| (&self.processes[i], depth))
    }

    /// How many processes there are, filtered out or not.
    pub fn total(&self) -> usize {
        self.processes.len()
    }

    /// The number in the cpu column: percent of the machine, or of one
    /// thread with `per core`.
    pub fn cpu(&self, process: &Process) -> Option<f32> {
        process.cpu.map(|cpu| if self.per_core { cpu * self.cores as f32 } else { cpu })
    }

    pub fn sort(&self) -> Column {
        self.sort
    }

    pub fn reverse(&self) -> bool {
        self.reverse
    }

    pub fn tree(&self) -> bool {
        self.tree
    }

    pub fn per_core(&self) -> bool {
        self.per_core
    }

    pub fn filter(&self) -> &str {
        &self.filter
    }

    /// A click on a header: sort by it, or turn it around if it already is.
    pub fn click_column(&mut self, column: Column) {
        self.reverse ^= self.sort == column;
        self.sort = column;
        self.arrange();
    }

    /// `h` and `l`: the column to the left (-1) or right (1), around the ends.
    pub fn shift_column(&mut self, by: isize) {
        let at = Column::ALL.iter().position(|c| *c == self.sort).unwrap_or(0) as isize;
        self.sort = Column::ALL[(at + by).rem_euclid(Column::ALL.len() as isize) as usize];
        self.arrange();
    }

    pub fn toggle_reverse(&mut self) {
        self.reverse ^= true;
        self.arrange();
    }

    pub fn toggle_tree(&mut self) {
        self.tree ^= true;
        self.arrange();
    }

    pub fn toggle_per_core(&mut self) {
        self.per_core ^= true;
    }

    /// Looks in name, command, user and pid. The tree is flat meanwhile.
    pub fn set_filter(&mut self, filter: String) {
        self.filter = filter;
        self.arrange();
    }

    fn find(&self, wanted: (i32, u64)) -> Option<&Process> {
        self.processes.iter().find(|p| id(p) == wanted)
    }

    /// Also when the filter hides its row: the detail still shows it.
    pub fn selected(&self) -> Option<&Process> {
        self.find(self.selected?)
    }

    pub fn selected_row(&self) -> Option<usize> {
        self.rows().position(|(p, _)| Some(id(p)) == self.selected)
    }

    /// The parent of the selected one.
    pub fn parent(&self) -> Option<&Process> {
        let parent = self.selected()?.parent;
        self.processes.iter().find(|p| p.pid == parent)
    }

    fn set_selected(&mut self, selected: Option<(i32, u64)>) {
        self.selected = selected;
        self.picked = true;
        self.sure = None;
    }

    /// A click on a row. A pid that is not there changes nothing.
    pub fn select(&mut self, pid: i32) {
        if let Some(found) = self.processes.iter().find(|p| p.pid == pid).map(id) {
            self.set_selected(Some(found));
        }
    }

    fn select_row(&mut self, row: usize) {
        if let Some(&(i, _)) = self.rows.get(row.min(self.rows.len().saturating_sub(1))) {
            self.set_selected(Some(id(&self.processes[i])));
        }
    }

    /// `j` and `k`: down (1) or up (-1), not past the ends. With nothing
    /// selected it starts at the first row.
    pub fn step(&mut self, by: isize) {
        self.select_row(self.selected_row().map_or(0, |row| row.saturating_add_signed(by)));
    }

    /// `g`, and enter in the filter.
    pub fn first(&mut self) {
        self.select_row(0);
    }

    /// The first row, before the user picked one: it shows, no more.
    pub fn suggest(&mut self) {
        self.first();
        self.picked = false;
    }

    /// `G`.
    pub fn last(&mut self) {
        self.select_row(usize::MAX);
    }

    fn order(&self, act: Act) -> Option<Order> {
        self.selected().filter(|_| self.picked).map(|p| Order { pid: p.pid, start: p.start, act })
    }

    /// `t`, `K` and their buttons. The first press asks, a second one within
    /// [`SURE`] gives the order.
    pub fn press(&mut self, end: End, now: Duration) -> Option<Order> {
        let order = self.order(Act::Signal(match end {
            End::Terminate => Signal::Term,
            End::Kill => Signal::Kill,
        }))?;
        if self.sure(now) == Some(end) {
            self.sure = None;
            return Some(order);
        }
        self.sure = Some((end, now + SURE));
        None
    }

    /// The button that says `sure?` now.
    pub fn sure(&self, now: Duration) -> Option<End> {
        self.sure.filter(|(_, until)| now < *until).map(|(end, _)| end)
    }

    /// When to draw again to take the question away.
    pub fn sure_until(&self) -> Option<Duration> {
        self.sure.map(|(_, until)| until)
    }

    /// `send`: does not ask, as in the reference.
    pub fn signal(&self, signal: Signal) -> Option<Order> {
        self.order(Act::Signal(signal))
    }

    /// The `nice` option.
    pub fn renice(&self, nice: i32) -> Option<Order> {
        self.order(Act::Nice(nice))
    }
}

fn id(p: &Process) -> (i32, u64) {
    (p.pid, p.start)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::system::process::State;

    fn p(pid: i32, parent: i32, name: &str, memory: u64, cpu: f32) -> Process {
        Process {
            pid,
            start: pid as u64 * 10,
            name: name.into(),
            command: format!("--{pid}").into(),
            user: if pid < 3 { "root" } else { "ann" }.into(),
            threads: 1,
            memory,
            cpu: Some(cpu),
            parent,
            nice: 0,
            state: State::Sleeping,
            age: 60,
        }
    }

    fn some() -> Vec<Process> {
        vec![p(1, 0, "init", 10, 0.0), p(5, 1, "Shell", 30, 1.0), p(7, 5, "editor", 20, 3.0), p(9, 1, "bar", 40, 2.0)]
    }

    fn table() -> Table {
        let mut t = Table::default();
        t.replace(some(), 4);
        t
    }

    fn pids(t: &Table) -> Vec<i32> {
        t.rows().map(|(p, _)| p.pid).collect()
    }

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn starts_with_the_busiest_first() {
        let t = table();
        assert_eq!((t.sort(), t.reverse()), (Column::Cpu, false));
        assert_eq!(pids(&t), [7, 9, 5, 1]);
        assert_eq!(t.total(), 4);
    }

    #[test]
    fn each_column_has_its_own_direction() {
        let mut t = table();
        for (column, order) in [
            (Column::Pid, [1, 5, 7, 9]),
            (Column::Program, [9, 7, 1, 5]), // no difference between S and s
            (Column::Memory, [9, 5, 7, 1]),
            (Column::User, [5, 7, 9, 1]), // equal users by pid
            (Column::Threads, [1, 5, 7, 9]),
        ] {
            t.click_column(column);
            assert_eq!(pids(&t), order, "{column:?}");
        }
    }

    #[test]
    fn a_second_click_on_a_column_reverses_it() {
        let mut t = table();
        t.click_column(Column::Cpu);
        assert!(t.reverse());
        assert_eq!(pids(&t), [1, 5, 9, 7]);
        // The direction stays when the column changes, as in the prototype.
        t.click_column(Column::Pid);
        assert_eq!(pids(&t), [9, 7, 5, 1]);
    }

    #[test]
    fn the_sort_column_moves_and_wraps() {
        let mut t = table();
        t.shift_column(1);
        assert_eq!(t.sort(), Column::Pid);
        t.shift_column(-1);
        t.shift_column(-1);
        assert_eq!(t.sort(), Column::Memory);
    }

    #[test]
    fn the_tree_hangs_children_under_their_parent() {
        let mut t = table();
        t.toggle_tree();
        let rows: Vec<_> = t.rows().map(|(p, depth)| (p.pid, depth)).collect();
        assert_eq!(rows, [(1, 0), (9, 1), (5, 1), (7, 2)]);
        // Siblings are sorted; a filter is flat.
        t.set_filter("e".into());
        assert_eq!(t.rows().map(|(_, depth)| depth).max(), Some(0));
        t.set_filter(String::new());
        assert_eq!(t.rows().map(|(_, depth)| depth).max(), Some(2));
    }

    #[test]
    fn a_process_whose_parent_is_not_listed_is_a_root() {
        let mut t = Table::default();
        t.toggle_tree();
        t.replace(vec![p(7, 5, "orphan", 1, 1.0), p(8, 7, "child", 1, 1.0)], 4);
        assert_eq!(t.rows().map(|(p, d)| (p.pid, d)).collect::<Vec<_>>(), [(7, 0), (8, 1)]);
    }

    #[test]
    fn a_ring_of_parents_is_shown_and_ends() {
        // Two parents read at two moments could name each other.
        let mut t = Table::default();
        t.toggle_tree();
        t.replace(vec![p(7, 8, "a", 1, 1.0), p(8, 7, "b", 1, 1.0), p(9, 9, "c", 1, 0.5)], 4);
        assert_eq!(t.rows().len(), 3);
    }

    #[test]
    fn the_filter_looks_at_name_command_user_and_pid() {
        let mut t = table();
        for (filter, found) in [(" EDIT ", vec![7]), ("--9", vec![9]), ("root", vec![1]), ("5", vec![5]), ("zzz", vec![])] {
            t.set_filter(filter.into());
            assert_eq!(pids(&t), found, "{filter:?}");
        }
        assert_eq!(t.total(), 4);
    }

    #[test]
    fn per_core_counts_one_thread_as_a_hundred() {
        let mut t = table();
        assert_eq!(t.cpu(&some()[2]), Some(3.0));
        t.toggle_per_core();
        assert_eq!(t.cpu(&some()[2]), Some(12.0));
    }

    #[test]
    fn nothing_is_selected_until_the_user_moves() {
        let mut t = table();
        assert_eq!(t.selected(), None);
        assert_eq!(t.press(End::Kill, S), None);
        assert_eq!(t.signal(Signal::Hup), None);
        t.step(1);
        assert_eq!(t.selected().unwrap().pid, 7);
    }

    #[test]
    fn the_selection_moves_and_stops_at_the_ends() {
        let mut t = table();
        t.step(-1);
        assert_eq!(t.selected_row(), Some(0));
        t.step(2);
        assert_eq!(t.selected().unwrap().pid, 5);
        t.step(9);
        assert_eq!(t.selected().unwrap().pid, 1);
        t.first();
        assert_eq!(t.selected().unwrap().pid, 7);
        t.last();
        assert_eq!(t.selected().unwrap().pid, 1);
        t.select(9);
        assert_eq!(t.selected_row(), Some(1));
        t.select(1234);
        assert_eq!(t.selected().unwrap().pid, 9);
    }

    #[test]
    fn the_selection_follows_the_process_not_the_row() {
        let mut t = table();
        t.select(5);
        let mut next = some();
        next[1].cpu = Some(50.0);
        t.replace(next, 4);
        assert_eq!((t.selected().unwrap().pid, t.selected_row()), (5, Some(0)));
        assert_eq!(t.parent().unwrap().pid, 1);
    }

    #[test]
    fn when_the_selected_one_ends_the_next_row_is_selected() {
        let mut t = table(); // 7 9 5 1
        t.select(9);
        t.replace(vec![some()[0].clone(), some()[2].clone(), some()[1].clone()], 4);
        assert_eq!(t.selected().unwrap().pid, 5);
        // The last row: the one before it.
        t.last();
        t.replace(vec![some()[2].clone(), some()[1].clone()], 4);
        assert_eq!(t.selected().unwrap().pid, 5);
        t.replace(vec![], 4);
        assert_eq!(t.selected(), None);
    }

    #[test]
    fn a_reused_pid_is_not_the_selected_process() {
        let mut t = table();
        t.select(9);
        let mut next = some();
        next[3].start += 1;
        t.replace(next, 4);
        assert_eq!(t.selected().unwrap().pid, 5);
    }

    #[test]
    fn terminate_asks_once() {
        let mut t = table();
        t.select(9);
        assert_eq!(t.press(End::Terminate, S), None);
        assert_eq!(t.sure(S), Some(End::Terminate));
        assert_eq!(t.sure_until(), Some(S + SURE));
        let order = t.press(End::Terminate, S * 2).unwrap();
        assert_eq!(order, Order { pid: 9, start: 90, act: Act::Signal(Signal::Term) });
        assert_eq!((t.sure(S * 2), t.sure_until()), (None, None));
    }

    #[test]
    fn the_question_ends_after_two_and_a_half_seconds() {
        let mut t = table();
        t.select(9);
        t.press(End::Kill, S);
        assert_eq!(t.sure(S + Duration::from_millis(2499)), Some(End::Kill));
        assert_eq!(t.sure(S + SURE), None);
        assert_eq!(t.press(End::Kill, S + SURE), None, "too late: it asks again");
        assert_eq!(t.press(End::Kill, S + SURE * 2 - S / 10).unwrap().act, Act::Signal(Signal::Kill));
    }

    #[test]
    fn the_other_button_asks_for_itself() {
        let mut t = table();
        t.select(9);
        t.press(End::Terminate, S);
        assert_eq!(t.press(End::Kill, S), None);
        assert_eq!(t.sure(S), Some(End::Kill));
    }

    #[test]
    fn another_selection_takes_the_question_away() {
        let mut t = table();
        t.select(9);
        t.press(End::Kill, S);
        t.step(1);
        assert_eq!(t.press(End::Kill, S), None);
        // Also when the process ended by itself and the next was selected.
        let left: Vec<_> = some().into_iter().filter(|p| p.pid != 5).collect();
        t.replace(left, 4);
        assert_eq!(t.sure(S), None);
        t.select(1);
        assert_eq!(t.press(End::Kill, S), None);
        // The same process a tick later keeps it.
        let same = t.processes.clone();
        t.replace(same, 4);
        assert_eq!(t.sure(S), Some(End::Kill));
    }

    #[test]
    fn signals_and_nice_go_to_the_selected_one() {
        let mut t = table();
        t.select(5);
        assert_eq!(t.signal(Signal::Stop), Some(Order { pid: 5, start: 50, act: Act::Signal(Signal::Stop) }));
        assert_eq!(t.renice(10), Some(Order { pid: 5, start: 50, act: Act::Nice(10) }));
    }

    #[test]
    fn a_selection_the_user_did_not_make_gets_no_orders() {
        let mut t = table(); // 7 9 5 1
        t.select(9);
        assert!(t.signal(Signal::Stop).is_some());
        let left: Vec<_> = some().into_iter().filter(|p| p.pid != 9).collect();
        t.replace(left, 4);
        assert_eq!(t.selected().unwrap().pid, 5, "the neighbour shows");
        assert_eq!((t.signal(Signal::Stop), t.renice(5)), (None, None));
        for end in [End::Terminate, End::Kill] {
            assert_eq!((t.press(end, S), t.press(end, S), t.sure(S)), (None, None, None));
        }
        t.select(5);
        assert_eq!(t.signal(Signal::Stop).unwrap().pid, 5);
    }
}
