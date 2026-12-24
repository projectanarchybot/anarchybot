//! Formulas counted here: sums and the like over the cells of the same tab. One this does not know
//! is shown with what the file last counted of it, and is never changed.

use std::{borrow::Cow, collections::HashMap, fmt::Write as _};

use super::grid::{Grid, Value, address, column_name};

/// How much a formula may nest.
const DEEPEST: usize = 64;
/// Cells read by all the formulas of one request.
const MOST_READS: usize = 20_000_000;
pub(super) const CYCLE: &str = "#CYCLE";

/// A formula as a tree.
#[derive(Debug)]
enum Node {
    Value(Value),
    Cell(u32, u32),
    /// Its two corners.
    Range((u32, u32), (u32, u32)),
    Call(String, Vec<Node>),
    Negate(Box<Node>),
    Both(&'static str, Box<Node>, Box<Node>),
}

struct Reading<'a> {
    rest: &'a str,
    depth: usize,
}

const BINARY: [&[&str]; 4] = [
    &["<>", "<=", ">=", "=", "<", ">"],
    &["&"],
    &["+", "-"],
    &["*", "/", "^"],
];

impl Reading<'_> {
    fn space(&mut self) {
        self.rest = self.rest.trim_start();
    }

    fn take(&mut self, mark: &str) -> bool {
        self.space();
        let found = self.rest.strip_prefix(mark);
        if let Some(rest) = found {
            self.rest = rest;
        }
        found.is_some()
    }

    fn level(&mut self, at: usize) -> Option<Node> {
        let Some(marks) = BINARY.get(at) else {
            return self.one();
        };
        let mut left = self.level(at + 1)?;
        while let Some(mark) = marks.iter().copied().find(|mark| self.take(mark)) {
            let right = self.level(at + 1)?;
            left = Node::Both(mark, Box::new(left), Box::new(right));
        }
        Some(left)
    }

    fn one(&mut self) -> Option<Node> {
        self.depth += 1;
        if self.depth > DEEPEST {
            return None;
        }
        let node = self.inner();
        self.depth -= 1;
        let node = node?;
        Some(if self.take("%") {
            let hundred = Node::Value(Value::Number(100.0));
            Node::Both("/", Box::new(node), Box::new(hundred))
        } else {
            node
        })
    }

    fn inner(&mut self) -> Option<Node> {
        if self.take("-") {
            return Some(Node::Negate(Box::new(self.one()?)));
        }
        if self.take("+") {
            return self.one();
        }
        if self.take("(") {
            let node = self.level(0)?;
            return self.take(")").then_some(node);
        }
        if let Some(text) = self.rest.strip_prefix('"') {
            let end = text.find('"')?;
            self.rest = &text[end + 1..];
            return Some(Node::Value(Value::Text(text[..end].to_owned())));
        }
        let end = self
            .rest
            .find(|one: char| !(one.is_ascii_alphanumeric() || matches!(one, '$' | '.' | '_')))
            .unwrap_or(self.rest.len());
        let (word, rest) = self.rest.split_at(end);
        self.rest = rest;
        if word.is_empty() {
            return None;
        }
        if self.take("(") {
            let mut inputs = Vec::new();
            if !self.take(")") {
                loop {
                    inputs.push(self.level(0)?);
                    if self.take(")") {
                        break;
                    }
                    if !(self.take(",") || self.take(";")) {
                        return None;
                    }
                }
            }
            return Some(Node::Call(word.to_ascii_uppercase(), inputs));
        }
        if let Ok(number) = word.parse::<f64>() {
            return Some(Node::Value(Value::Number(number)));
        }
        if word.eq_ignore_ascii_case("true") || word.eq_ignore_ascii_case("false") {
            return Some(Node::Value(Value::Bool(word.len() == 4)));
        }
        let from = address(word)?;
        if self.take(":") {
            let end = self
                .rest
                .find(|one: char| !(one.is_ascii_alphanumeric() || one == '$'))
                .unwrap_or(self.rest.len());
            let (word, rest) = self.rest.split_at(end);
            self.rest = rest;
            return Some(Node::Range(from, address(word)?));
        }
        Some(Node::Cell(from.0, from.1))
    }
}

fn parse(formula: &str) -> Option<Node> {
    let mut reading = Reading {
        rest: formula,
        depth: 0,
    };
    let node = reading.level(0)?;
    reading.space();
    reading.rest.is_empty().then_some(node)
}

/// The cells of a range that exist, row by row.
fn inside(grid: &Grid, from: (u32, u32), to: (u32, u32)) -> impl Iterator<Item = (u32, u32)> {
    let rows = from.0.min(to.0)
        ..=from
            .0
            .max(to.0)
            .min(grid.rows.len().saturating_sub(1) as u32);
    let columns = from.1.min(to.1)..=from.1.max(to.1).min(grid.columns() - 1);
    rows.flat_map(move |row| columns.clone().map(move |column| (row, column)))
}

fn reads(node: &Node, grid: &Grid, into: &mut Vec<(u32, u32)>) {
    let formula = |&(row, column): &(u32, u32)| {
        grid.cell(row, column)
            .is_some_and(|cell| cell.formula.is_some())
    };
    match node {
        Node::Value(_) => {}
        Node::Cell(row, column) => into.extend(Some((*row, *column)).filter(formula)),
        Node::Range(from, to) => into.extend(inside(grid, *from, *to).filter(formula)),
        Node::Call(_, inputs) => inputs.iter().for_each(|one| reads(one, grid, into)),
        Node::Negate(one) => reads(one, grid, into),
        Node::Both(_, left, right) => {
            reads(left, grid, into);
            reads(right, grid, into);
        }
    }
}

/// What the formulas asked about come to, each counted once.
pub(super) struct Counting<'a> {
    grid: &'a Grid,
    counted: HashMap<(u32, u32), Value>,
    /// Those being counted now: one that comes back to them goes in a circle.
    open: HashMap<(u32, u32), Option<Node>>,
    reads: usize,
}

/// A formula that cannot be counted here.
struct Unknown;

impl<'a> Counting<'a> {
    pub(super) fn new(grid: &'a Grid) -> Self {
        Self {
            grid,
            counted: HashMap::new(),
            open: HashMap::new(),
            reads: 0,
        }
    }

    /// The value of a cell: what its formula comes to, or what is written in it. One formula may
    /// read another of a long column: a list is walked, never the stack of the program.
    pub(super) fn value(&mut self, row: u32, column: u32) -> Value {
        let mut waiting = vec![(row, column)];
        while let Some(&at) = waiting.last() {
            let Some(cell) = self.grid.cell(at.0, at.1) else {
                waiting.pop();
                continue;
            };
            let Some(formula) = &cell.formula else {
                waiting.pop();
                continue;
            };
            if self.counted.contains_key(&at) {
                waiting.pop();
            } else if let Some(node) = self.open.remove(&at) {
                // All it reads was counted.
                let value = match node.as_ref().map(|node| self.count(node)) {
                    Some(Ok(value)) => value,
                    Some(Err(Unknown)) | None => cell.value.clone(),
                };
                self.counted.insert(at, value);
                waiting.pop();
            } else {
                let node = parse(formula);
                let mut needed = Vec::new();
                if let Some(node) = &node {
                    reads(node, self.grid, &mut needed);
                }
                self.reads += needed.len();
                needed.retain(|one| !self.counted.contains_key(one));
                let circle = needed
                    .iter()
                    .any(|one| *one == at || self.open.contains_key(one));
                if circle || self.reads > MOST_READS {
                    let value = if circle {
                        Value::Error(CYCLE.to_owned())
                    } else {
                        cell.value.clone()
                    };
                    self.counted.insert(at, value);
                    waiting.pop();
                } else {
                    self.open.insert(at, node);
                    waiting.extend(needed);
                }
            }
        }
        self.known((row, column)).into_owned()
    }

    fn known(&self, at: (u32, u32)) -> Cow<'_, Value> {
        match self.counted.get(&at) {
            Some(value) => Cow::Borrowed(value),
            None => self
                .grid
                .cell(at.0, at.1)
                .map_or(Cow::Owned(Value::Empty), |cell| Cow::Borrowed(&cell.value)),
        }
    }

    /// Each value of an input: those of a range, or the one it comes to.
    fn spread(&mut self, node: &Node) -> Result<Vec<Value>, Unknown> {
        let Node::Range(from, to) = node else {
            return Ok(vec![self.count(node)?]);
        };
        let grid = self.grid;
        let values: Vec<Value> = inside(grid, *from, *to)
            .map(|at| self.known(at).into_owned())
            .collect();
        self.reads += values.len();
        Ok(values)
    }

    /// The numbers of the inputs, ignoring words as a sheet does; an error in one is the answer.
    fn numbers(&mut self, inputs: &[Node]) -> Result<Result<Vec<f64>, Value>, Unknown> {
        let mut numbers = Vec::new();
        for input in inputs {
            for value in self.spread(input)? {
                match value {
                    Value::Number(number) => numbers.push(number),
                    Value::Bool(truth) if !matches!(input, Node::Range(..)) => {
                        numbers.push(f64::from(u8::from(truth)));
                    }
                    Value::Error(error) => return Ok(Err(Value::Error(error))),
                    _ => {}
                }
            }
        }
        Ok(Ok(numbers))
    }

    fn count(&mut self, node: &Node) -> Result<Value, Unknown> {
        Ok(match node {
            Node::Value(value) => value.clone(),
            Node::Cell(row, column) => self.known((*row, *column)).into_owned(),
            Node::Range(..) => return Err(Unknown),
            Node::Negate(one) => match number(&self.count(one)?) {
                Ok(number) => Value::Number(-number),
                Err(error) => error,
            },
            Node::Both(mark, left, right) => {
                let (left, right) = (self.count(left)?, self.count(right)?);
                both(mark, &left, &right)
            }
            Node::Call(name, inputs) => self.call(name, inputs)?,
        })
    }

    fn call(&mut self, name: &str, inputs: &[Node]) -> Result<Value, Unknown> {
        let whole = |result: Result<f64, Value>| result.map_or_else(|error| error, Value::Number);
        let first = |counting: &mut Self| match inputs.first() {
            Some(node) => counting.count(node),
            None => Err(Unknown),
        };
        Ok(match name {
            "IF" => {
                let truth = match number(&first(self)?) {
                    Ok(number) => number != 0.0,
                    Err(error) => return Ok(error),
                };
                match inputs.get(if truth { 1 } else { 2 }) {
                    Some(node) => self.count(node)?,
                    None => Value::Bool(truth),
                }
            }
            "IFERROR" => match (first(self)?, inputs.get(1)) {
                (Value::Error(_), Some(other)) => self.count(other)?,
                (value, _) => value,
            },
            "NOT" => match number(&first(self)?) {
                Ok(number) => Value::Bool(number == 0.0),
                Err(error) => error,
            },
            "ABS" => whole(number(&first(self)?).map(f64::abs)),
            "INT" => whole(number(&first(self)?).map(f64::floor)),
            "ROUND" | "MOD" => {
                let second = match inputs.get(1) {
                    Some(node) => self.count(node)?,
                    None => Value::Number(0.0),
                };
                match (number(&first(self)?), number(&second)) {
                    (Ok(_), Ok(other)) if name == "MOD" && other == 0.0 => {
                        Value::Error("#DIV/0!".to_owned())
                    }
                    (Ok(value), Ok(other)) if name == "MOD" => {
                        Value::Number(value - other * (value / other).floor())
                    }
                    (Ok(value), Ok(places)) => {
                        let scale = 10f64.powf(places.trunc().clamp(-12.0, 12.0));
                        Value::Number((value * scale).round() / scale)
                    }
                    (Err(error), _) | (_, Err(error)) => error,
                }
            }
            "CONCATENATE" => {
                let mut all = String::new();
                for input in inputs {
                    let _ = write!(all, "{}", words(&self.count(input)?));
                }
                Value::Text(all)
            }
            "COUNTA" => {
                let mut filled = 0;
                for input in inputs {
                    let values = self.spread(input)?;
                    filled += values.iter().filter(|one| **one != Value::Empty).count();
                }
                Value::Number(filled as f64)
            }
            "SUM" | "AVERAGE" | "MIN" | "MAX" | "MEDIAN" | "COUNT" | "AND" | "OR" => {
                let mut numbers = match self.numbers(inputs)? {
                    Ok(numbers) => numbers,
                    Err(error) => return Ok(error),
                };
                let many = numbers.len() as f64;
                let none = || Value::Error("#DIV/0!".to_owned());
                match name {
                    "SUM" => Value::Number(numbers.iter().sum()),
                    "COUNT" => Value::Number(many),
                    "AND" => Value::Bool(numbers.iter().all(|one| *one != 0.0)),
                    "OR" => Value::Bool(numbers.iter().any(|one| *one != 0.0)),
                    "AVERAGE" if numbers.is_empty() => none(),
                    "AVERAGE" => Value::Number(numbers.iter().sum::<f64>() / many),
                    "MEDIAN" => {
                        numbers.sort_by(f64::total_cmp);
                        match numbers.len() {
                            0 => none(),
                            length if length % 2 == 1 => Value::Number(numbers[length / 2]),
                            length => {
                                let two = numbers[length / 2 - 1] + numbers[length / 2];
                                Value::Number(two / 2.0)
                            }
                        }
                    }
                    "MIN" => Value::Number(numbers.into_iter().reduce(f64::min).unwrap_or(0.0)),
                    _ => Value::Number(numbers.into_iter().reduce(f64::max).unwrap_or(0.0)),
                }
            }
            _ => return Err(Unknown),
        })
    }
}

fn number(value: &Value) -> Result<f64, Value> {
    match value {
        Value::Empty => Ok(0.0),
        Value::Number(number) => Ok(*number),
        Value::Bool(truth) => Ok(f64::from(u8::from(*truth))),
        Value::Text(text) => text
            .trim()
            .parse()
            .map_err(|_| Value::Error("#VALUE!".to_owned())),
        Value::Error(error) => Err(Value::Error(error.clone())),
    }
}

fn words(value: &Value) -> Cow<'_, str> {
    match value {
        Value::Empty => Cow::Borrowed(""),
        Value::Number(number) => Cow::Owned(number.to_string()),
        Value::Text(text) | Value::Error(text) => Cow::Borrowed(text),
        Value::Bool(truth) => Cow::Borrowed(if *truth { "TRUE" } else { "FALSE" }),
    }
}

fn both(mark: &str, left: &Value, right: &Value) -> Value {
    if let Value::Error(error) = left {
        return Value::Error(error.clone());
    }
    if let Value::Error(error) = right {
        return Value::Error(error.clone());
    }
    if mark == "&" {
        return Value::Text(format!("{}{}", words(left), words(right)));
    }
    if matches!(mark, "=" | "<>" | "<" | ">" | "<=" | ">=") {
        let order = match (left, right) {
            (Value::Text(left), Value::Text(right)) => {
                left.to_lowercase().cmp(&right.to_lowercase())
            }
            _ => match (number(left), number(right)) {
                (Ok(left), Ok(right)) => left.total_cmp(&right),
                (Err(error), _) | (_, Err(error)) => return error,
            },
        };
        return Value::Bool(match mark {
            "=" => order.is_eq(),
            "<>" => order.is_ne(),
            "<" => order.is_lt(),
            ">" => order.is_gt(),
            "<=" => order.is_le(),
            _ => order.is_ge(),
        });
    }
    match (number(left), number(right)) {
        (Ok(_), Ok(zero)) if mark == "/" && zero == 0.0 => Value::Error("#DIV/0!".to_owned()),
        (Ok(left), Ok(right)) => Value::Number(match mark {
            "+" => left + right,
            "-" => left - right,
            "*" => left * right,
            "/" => left / right,
            _ => left.powf(right),
        }),
        (Err(error), _) | (_, Err(error)) => error,
    }
}

/// A formula written for one cell, as it reads in the cell `down` rows and `across` columns away:
/// what has no `$` moves with it.
pub(super) fn shifted(formula: &str, down: i64, across: i64) -> String {
    let mut moved = String::with_capacity(formula.len());
    let mut rest = formula;
    while let Some(first) = rest.chars().next() {
        if first == '"' {
            let end = rest[1..].find('"').map_or(rest.len(), |end| end + 2);
            moved.push_str(&rest[..end]);
            rest = &rest[end..];
            continue;
        }
        let word = |one: char| one.is_ascii_alphanumeric() || matches!(one, '$' | '_' | '.');
        if !word(first) {
            moved.push(first);
            rest = &rest[first.len_utf8()..];
            continue;
        }
        let end = rest.find(|one| !word(one)).unwrap_or(rest.len());
        let (taken, after) = rest.split_at(end);
        rest = after;
        match address(taken).filter(|_| !after.starts_with(['(', '!'])) {
            Some((row, column)) => {
                let fixed_column = taken.starts_with('$');
                let fixed_row = taken.get(1..).is_some_and(|rest| rest.contains('$'));
                let move_by = |at: u32, by: i64, fixed: bool| {
                    let by = if fixed { 0 } else { by };
                    u32::try_from(i64::from(at) + by).unwrap_or(0)
                };
                let (row, column) = (
                    move_by(row, down, fixed_row),
                    move_by(column, across, fixed_column),
                );
                let mark = |fixed| if fixed { "$" } else { "" };
                let _ = write!(
                    moved,
                    "{}{}{}{}",
                    mark(fixed_column),
                    column_name(column),
                    mark(fixed_row),
                    row + 1
                );
            }
            None => moved.push_str(taken),
        }
    }
    moved
}

#[cfg(test)]
mod tests {
    use super::{super::grid::Cell, *};

    fn grid(cells: &[(&str, &str)]) -> Grid {
        let mut grid = Grid::default();
        for (at, written) in cells {
            let Some((row, column)) = address(at) else {
                continue;
            };
            let mut cell = Cell::default();
            match written.strip_prefix('=') {
                Some(formula) => cell.formula = Some(formula.to_owned()),
                None => {
                    cell.value = written
                        .parse()
                        .map_or_else(|_| Value::Text((*written).to_owned()), Value::Number);
                }
            }
            grid.set(row, column, cell);
        }
        grid
    }

    #[test]
    fn the_common_formulas_are_counted_and_the_others_keep_what_they_had() {
        let mut sheet = grid(&[
            ("A1", "890"),
            ("A2", "640"),
            ("A3", "1120"),
            ("A4", "720"),
            ("A5", "=ROUND(AVERAGE(A1:A4),0)"),
            ("B1", "=SUM(A1:A2)*2+10%"),
            ("B2", "=IF(A1>A2,\"mais\",\"menos\")&\" caro\""),
            ("B3", "=XLOOKUP(1,A1:A2,A1:A2)"),
            ("B4", "=1/0"),
        ]);
        sheet.rows[2][1].value = Value::Number(7.0);
        let mut counting = Counting::new(&sheet);

        assert_eq!(counting.value(4, 0), Value::Number(843.0));
        assert_eq!(counting.value(0, 1), Value::Number(3060.1));
        assert_eq!(counting.value(1, 1), Value::Text("mais caro".to_owned()));
        assert_eq!(counting.value(2, 1), Value::Number(7.0));
        assert_eq!(counting.value(3, 1), Value::Error("#DIV/0!".to_owned()));
    }

    #[test]
    fn a_circle_of_formulas_is_said_and_a_long_chain_is_counted() {
        let sheet = grid(&[("A1", "=B1+1"), ("B1", "=A1+1"), ("C1", "=C1")]);
        let mut counting = Counting::new(&sheet);
        for column in 0..3 {
            assert_eq!(counting.value(0, column), Value::Error(CYCLE.to_owned()));
        }

        let mut long = grid(&[("A1", "1")]);
        for row in 1..100_000 {
            let formula = format!("A{row}+1");
            long.set(
                row,
                0,
                Cell {
                    formula: Some(formula),
                    ..Cell::default()
                },
            );
        }
        assert_eq!(
            Counting::new(&long).value(99_999, 0),
            Value::Number(100_000.0)
        );
    }

    #[test]
    fn a_shared_formula_moves_with_its_cell() {
        assert_eq!(
            shifted("A1+$B$2*SUM(C$3:$D4)", 2, 1),
            "B3+$B$2*SUM(D$3:$D6)"
        );
        assert_eq!(
            shifted("IF(A1=\"A1\",LOG10(A2),0)", 1, 0),
            "IF(A2=\"A1\",LOG10(A3),0)"
        );
    }
}
