//! Which formulas a sheet may carry: sums and the like over its own cells. Nothing that reaches
//! another file, another program or the web when the sheet is opened.

use crate::CoreError;

const FUNCTIONS: [&str; 26] = [
    "ABS",
    "AND",
    "AVERAGE",
    "AVERAGEIF",
    "CONCATENATE",
    "COUNT",
    "COUNTA",
    "COUNTIF",
    "DATE",
    "IF",
    "IFERROR",
    "INDEX",
    "INT",
    "MATCH",
    "MAX",
    "MEDIAN",
    "MIN",
    "MOD",
    "NOT",
    "OR",
    "ROUND",
    "SUM",
    "SUMIF",
    "SUMPRODUCT",
    "TODAY",
    "VLOOKUP",
];
const LONGEST: usize = 500;

const REFUSED: CoreError = CoreError::Invalid(
    "a formula may only calculate over cells of the same sheet, with functions like SUM, AVERAGE, \
     IF, COUNTIF, ROUND or VLOOKUP, and without the `=`",
);

/// A cell like `B12` or `$C$3`, the column of a range like `A:A`, or a truth.
fn is_reference(word: &str) -> bool {
    if ["TRUE", "FALSE"]
        .iter()
        .any(|one| word.eq_ignore_ascii_case(one))
    {
        return true;
    }
    let word = word.trim_start_matches('$');
    let row = word.trim_start_matches(|c: char| c.is_ascii_alphabetic());
    let column = word.len() - row.len();
    let row = row.trim_start_matches('$');
    (1..=3).contains(&column) && row.len() <= 7 && row.bytes().all(|byte| byte.is_ascii_digit())
}

pub(crate) fn check(formula: &str) -> Result<(), CoreError> {
    if formula.is_empty() || formula.len() > LONGEST || formula.starts_with('=') {
        return Err(REFUSED);
    }
    let mut rest = formula;
    while let Some(first) = rest.chars().next() {
        if first == '"' {
            // A text of the formula goes as it is: no function here reads an address.
            let end = rest[1..].find('"').ok_or(REFUSED)?;
            rest = &rest[end + 2..];
            continue;
        }
        let word = |c: char| c.is_ascii_alphanumeric() || matches!(c, '$' | '_' | '.');
        if word(first) {
            let end = rest.find(|c: char| !word(c)).unwrap_or(rest.len());
            let (taken, after) = rest.split_at(end);
            let number = taken.bytes().all(|b| b.is_ascii_digit() || b == b'.');
            let fits = if after.trim_start().starts_with('(') {
                FUNCTIONS.iter().any(|one| taken.eq_ignore_ascii_case(one))
            } else {
                number || is_reference(taken)
            };
            if !fits {
                return Err(REFUSED);
            }
            rest = after;
            continue;
        }
        if !matches!(
            first,
            ' ' | ':'
                | ';'
                | ','
                | '+'
                | '-'
                | '*'
                | '/'
                | '^'
                | '('
                | ')'
                | '%'
                | '<'
                | '>'
                | '='
                | '&'
        ) {
            return Err(REFUSED);
        }
        rest = &rest[first.len_utf8()..];
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_formula_calculates_and_reaches_nowhere() {
        for taken in [
            "SUM(B2:B50000)",
            "ROUND(AVERAGE($C$2:C9)*1.1, 2)",
            "IF(A1>10,\"muito\",\"pouco\")",
            "countif(A:A,\"x\")&\" itens\"",
        ] {
            assert!(check(taken).is_ok(), "{taken}");
        }
        for refused in [
            "",
            "HYPERLINK(\"http://a.example\")",
            "WEBSERVICE(A1)",
            "IMPORTDATA(\"x\")",
            "cmd|' /c calc'!A1",
            "'http://a.example/[b.xlsx]s'!A1",
            "Outra!A1",
            "DDE(\"a\";\"b\")",
            "NomeDefinido+1",
            "SUM(\"aberto)",
            "=SUM(A1)#",
        ] {
            assert!(check(refused).is_err(), "{refused}");
        }
    }
}
