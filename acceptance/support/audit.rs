use std::collections::{BTreeMap, BTreeSet};

use tokio_postgres::{Client, NoTls};

use super::Res;

pub struct Audit {
    client: Client,
}

#[derive(Debug, Clone)]
pub struct HoldRow {
    pub hold_id: String,
    pub state: String,
    pub quantity: i32,
    pub confirmations: i32,
}

impl Audit {
    pub async fn connect(database_url: &str) -> Res<Self> {
        let (client, connection) = tokio_postgres::connect(database_url, NoTls).await?;
        tokio::spawn(connection);
        Ok(Self { client })
    }

    pub async fn unit_counts(&self, drop_id: &str) -> Res<BTreeMap<String, i64>> {
        let rows = self
            .client
            .query(
                "SELECT state, count(*) FROM audit_units WHERE drop_id = $1 GROUP BY state",
                &[&drop_id],
            )
            .await?;
        Ok(rows.iter().map(|row| (row.get(0), row.get(1))).collect())
    }

    pub async fn holds(&self, drop_id: &str) -> Res<Vec<HoldRow>> {
        let rows = self
            .client
            .query(
                "SELECT hold_id, state, quantity, confirmations FROM audit_holds \
                 WHERE drop_id = $1 ORDER BY hold_id",
                &[&drop_id],
            )
            .await?;
        Ok(rows
            .iter()
            .map(|row| HoldRow {
                hold_id: row.get(0),
                state: row.get(1),
                quantity: row.get(2),
                confirmations: row.get(3),
            })
            .collect())
    }

    pub async fn violations(&self, drop_id: &str, units_total: i64) -> Res<Vec<String>> {
        let units = self.units(drop_id).await?;
        let holds = self.holds(drop_id).await?;
        let mut found = unit_violations(&units, units_total);
        found.extend(hold_violations(&units, &holds));
        Ok(found)
    }

    async fn units(&self, drop_id: &str) -> Res<Vec<(String, String, Option<String>)>> {
        let rows = self
            .client
            .query(
                "SELECT unit_id, state, hold_id FROM audit_units WHERE drop_id = $1",
                &[&drop_id],
            )
            .await?;
        Ok(rows
            .iter()
            .map(|row| (row.get(0), row.get(1), row.get(2)))
            .collect())
    }
}

fn unit_violations(units: &[(String, String, Option<String>)], units_total: i64) -> Vec<String> {
    let mut found = Vec::new();
    let distinct: BTreeSet<&String> = units.iter().map(|(id, _, _)| id).collect();
    if i64::try_from(units.len()).ok() != Some(units_total) || distinct.len() != units.len() {
        found.push(format!(
            "expected {units_total} distinct units, found {}",
            units.len()
        ));
    }
    for (unit_id, state, hold_id) in units {
        let valid = match state.as_str() {
            "available" => hold_id.is_none(),
            "held" | "confirmed" => hold_id.is_some(),
            _ => false,
        };
        if !valid {
            found.push(format!(
                "unit {unit_id} in state {state} with hold {hold_id:?}"
            ));
        }
    }
    found
}

fn hold_violations(units: &[(String, String, Option<String>)], holds: &[HoldRow]) -> Vec<String> {
    let mut found = Vec::new();
    for hold in holds {
        let claimed = units
            .iter()
            .filter(|(_, _, hold_id)| hold_id.as_deref() == Some(hold.hold_id.as_str()))
            .map(|(_, state, _)| state.as_str())
            .collect::<Vec<_>>();
        let expected_state = match hold.state.as_str() {
            "held" => Some("held"),
            "confirmed" => Some("confirmed"),
            _ => None,
        };
        let expected_count = expected_state.map_or(0, |_| hold.quantity);
        let consistent = i32::try_from(claimed.len()).ok() == Some(expected_count)
            && claimed.iter().all(|state| Some(*state) == expected_state);
        if !consistent {
            found.push(format!(
                "hold {} ({}) claims units {claimed:?}",
                hold.hold_id, hold.state
            ));
        }
        if hold.confirmations > 1 || (hold.state == "confirmed") != (hold.confirmations == 1) {
            found.push(format!(
                "hold {} has {} confirmations",
                hold.hold_id, hold.confirmations
            ));
        }
    }
    found
}
