//! A number a person wrote, as it is kept.

use std::collections::BTreeMap;

use anarchy_store::{BotTableId, Column, ColumnKind, RowChange};
use anyhow::Context;
use serde_json::{Value, json};

use super::*;

#[tokio::test]
async fn a_point_of_thousands_is_not_a_comma_in_a_table() -> Result<()> {
    let (team, nina) = team_of_one(Engine::Claude, 4).await?;
    let table = BotTableId::random();
    let column = |name: &str, kind, currency: Option<&str>| Column {
        name: name.to_owned(),
        kind,
        currency: currency.map(str::to_owned),
    };
    let columns = vec![
        column("Km", ColumnKind::Number, None),
        column("Valor", ColumnKind::Money, Some("BRL")),
    ];
    team.core
        .put_table(nina, table.clone(), "Carro", columns)
        .await?;
    let cells = [(0, json!("1.500")), (1, json!("1.500"))];
    let change = RowChange {
        id: None,
        cells: BTreeMap::from(cells),
    };

    team.core.put_rows(table.clone(), vec![change]).await?;

    let (_, rows) = team.core.table(table).await?;
    let kept: &[Value] = &rows.first().context("no row")?.cells;
    assert_eq!(kept, [json!(1500.0), json!(150_000)]);
    Ok(())
}
