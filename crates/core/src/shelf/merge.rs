//! Two texts written over the same one, joined by lines. Nothing either wrote is lost: where both
//! changed the same lines, both stay, one after the other.

/// Lines beyond which the two are not compared one by one.
const MOST_PAIRS: usize = 4_000_000;

/// For each line of `base`, the line of `other` that is it, along the longest run the two share.
fn kept(base: &[&str], other: &[&str]) -> Vec<Option<usize>> {
    let mut kept = vec![None; base.len()];
    let start = base.iter().zip(other).take_while(|(a, b)| a == b).count();
    let end = base[start..]
        .iter()
        .rev()
        .zip(other[start..].iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    for (at, slot) in kept.iter_mut().take(start).enumerate() {
        *slot = Some(at);
    }
    for back in 1..=end {
        kept[base.len() - back] = Some(other.len() - back);
    }
    let (left, right) = (
        &base[start..base.len() - end],
        &other[start..other.len() - end],
    );
    if left.len().saturating_mul(right.len()) > MOST_PAIRS {
        return kept;
    }
    let width = right.len() + 1;
    let mut longest = vec![0_u32; (left.len() + 1) * width];
    for row in (0..left.len()).rev() {
        for column in (0..right.len()).rev() {
            longest[row * width + column] = if left[row] == right[column] {
                longest[(row + 1) * width + column + 1] + 1
            } else {
                longest[(row + 1) * width + column].max(longest[row * width + column + 1])
            };
        }
    }
    let (mut row, mut column) = (0, 0);
    while row < left.len() && column < right.len() {
        if left[row] == right[column] {
            kept[start + row] = Some(start + column);
            row += 1;
            column += 1;
        } else if longest[(row + 1) * width + column] >= longest[row * width + column + 1] {
            row += 1;
        } else {
            column += 1;
        }
    }
    kept
}

/// `base` as it was when both began, `first` what was saved meanwhile and `second` what arrives.
pub(super) fn merge(base: &str, first: &str, second: &str) -> String {
    let lines = |text| str::split_inclusive(text, '\n').collect::<Vec<_>>();
    let (base, first, second) = (lines(base), lines(first), lines(second));
    let (in_first, in_second) = (kept(&base, &first), kept(&base, &second));
    let mut merged = String::new();
    let (mut at, mut one, mut two) = (0, 0, 0);
    loop {
        // The next line of the base that both kept ends what each wrote of its own.
        let next =
            (at..base.len()).find(|&line| in_first[line].is_some() && in_second[line].is_some());
        let (end, first_end, second_end) = match next {
            Some(line) => (
                line,
                in_first[line].unwrap_or(first.len()),
                in_second[line].unwrap_or(second.len()),
            ),
            None => (base.len(), first.len(), second.len()),
        };
        let was = &base[at..end];
        let (mine, theirs) = (&first[one..first_end], &second[two..second_end]);
        if theirs == was || mine == theirs {
            merged.extend(mine.iter().copied());
        } else if mine == was {
            merged.extend(theirs.iter().copied());
        } else {
            merged.extend(mine.iter().copied());
            if !merged.is_empty() && !merged.ends_with('\n') {
                merged.push('\n');
            }
            merged.extend(theirs.iter().copied());
        }
        match next {
            Some(line) => {
                merged.push_str(base[line]);
                (at, one, two) = (line + 1, first_end + 1, second_end + 1);
            }
            None => return merged,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_each_wrote_apart_stays() {
        let base = "um\ndois\ntres\n";
        assert_eq!(
            merge(base, "UM\ndois\ntres\n", "um\ndois\nTRES\n"),
            "UM\ndois\nTRES\n"
        );
        assert_eq!(merge(base, base, "um\ntres\n"), "um\ntres\n");
        assert_eq!(
            merge(base, "um\ndois\ntres\nquatro\n", base),
            "um\ndois\ntres\nquatro\n"
        );
    }

    #[test]
    fn the_same_line_changed_by_both_keeps_both() {
        let merged = merge("um\ndois\n", "um\nde Rui\n", "um\nde Bia");
        assert_eq!(merged, "um\nde Rui\nde Bia");
        assert_eq!(merge("", "a", "b"), "a\nb");
    }
}
