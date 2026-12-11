use tokio_postgres::{Client, NoTls};

use super::service::{Res, failed};

pub async fn connect(url: &str) -> Res<Client> {
    let (client, connection) = tokio_postgres::connect(url, NoTls).await.map_err(failed)?;
    tokio::spawn(connection);
    Ok(client)
}

pub fn with_database(url: &str, database: &str) -> String {
    let (base, query) = url
        .split_once('?')
        .map_or((url, None), |(base, query)| (base, Some(query)));
    let server = base.rsplit_once('/').map_or(base, |(server, _)| server);
    match query {
        Some(query) => format!("{server}/{database}?{query}"),
        None => format!("{server}/{database}"),
    }
}

pub async fn fresh_database(admin_url: &str, name: &str) -> Res<String> {
    let admin = connect(admin_url).await?;
    admin
        .batch_execute(&format!("drop database if exists {name} with (force)"))
        .await
        .map_err(failed)?;
    admin
        .batch_execute(&format!("create database {name}"))
        .await
        .map_err(failed)?;
    Ok(with_database(admin_url, name))
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct DatabaseViolations {
    pub oversell: u64,
    pub double_confirmation: u64,
}

pub async fn violations(client: &Client, drop_id: &str, units: i64) -> Res<DatabaseViolations> {
    let counts = client
        .query_one(
            "select count(*) filter (where state = 'confirmed'),
                    count(*) filter (where state = 'held'),
                    count(*)
             from audit_units where drop_id = $1",
            &[&drop_id],
        )
        .await
        .map_err(failed)?;
    let (confirmed, held, total): (i64, i64, i64) = (counts.get(0), counts.get(1), counts.get(2));
    let claimed: i64 = client
        .query_one(
            "select coalesce(sum(quantity), 0)::bigint from audit_holds
             where drop_id = $1 and state in ('held', 'confirmed')",
            &[&drop_id],
        )
        .await
        .map_err(failed)?
        .get(0);
    let doubled: i64 = client
        .query_one(
            "select (select count(*) from audit_holds where drop_id = $1 and confirmations > 1)
                  + (select count(*) from audit_units u join audit_holds h on h.hold_id = u.hold_id
                     where u.drop_id = $1 and u.state = 'confirmed'
                       and (h.state <> 'confirmed' or h.confirmations <> 1))",
            &[&drop_id],
        )
        .await
        .map_err(failed)?
        .get(0);
    let excess = |value: i64| u64::try_from(value.max(0)).unwrap_or(0);
    Ok(DatabaseViolations {
        oversell: excess(confirmed + held - units)
            + excess(claimed - units)
            + excess((total - units).abs()),
        double_confirmation: excess(doubled),
    })
}

pub async fn hold_state(client: &Client, hold_id: &str) -> Res<String> {
    let row = client
        .query_one(
            "select state from audit_holds where hold_id = $1",
            &[&hold_id],
        )
        .await
        .map_err(failed)?;
    Ok(row.get(0))
}
