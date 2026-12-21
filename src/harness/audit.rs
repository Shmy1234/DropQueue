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
    pub inventory_mismatch: u64,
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
    let mismatches: i64 = client
        .query_one(
            "select count(*) from audit_holds h where h.drop_id = $1 and (
                (h.state = 'confirmed') <> (h.confirmations = 1)
                or (select count(*) from audit_units u where u.hold_id = h.hold_id
                    and u.drop_id = h.drop_id and u.state = h.state)
                    <> case when h.state in ('held', 'confirmed') then h.quantity else 0 end
                or exists (select 1 from audit_units u where u.hold_id = h.hold_id
                    and (u.drop_id <> h.drop_id or u.state <> h.state)))",
            &[&drop_id],
        )
        .await
        .map_err(failed)?
        .get(0);
    let excess = |value: i64| u64::try_from(value.max(0)).unwrap_or(0);
    Ok(DatabaseViolations {
        inventory_mismatch: excess(mismatches),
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

#[cfg(test)]
mod tests {
    use super::*;

    const SEED_SQL: &str = "
        insert into drops (id, name, units, unit_price_minor, currency, opens_at,
            lottery_window_seconds, hold_ttl_seconds, admission_ttl_seconds, max_units_per_customer,
            admission_batch, seed, seed_commitment, admission_frontier, created_at)
        values ('d1', 'drop', 3, 2500, 'USD', '2030-01-01T00:00:00Z', 120, 180, 120, 2, 5,
            repeat('00', 32),
            '66687aadf862bd776c8fc18b8e9f8e20089714856ee233b3902a591d0d5f2925', 5,
            '2030-01-01T00:00:00Z');
        insert into entries (id, drop_id, customer_ref, arrival, position, admitted_at, status, created_at)
        values ('e1', 'd1', 'alice', 'lottery', 1, '2030-01-01T00:00:00Z', 'holding', '2030-01-01T00:00:00Z'),
               ('e2', 'd1', 'bob', 'lottery', 2, '2030-01-01T00:00:00Z', 'holding', '2030-01-01T00:00:00Z');
        insert into holds (id, drop_id, entry_id, quantity, amount_minor, currency, state, expires_at, created_at)
        values ('h1', 'd1', 'e1', 1, 2500, 'USD', 'held', '2030-01-01T00:03:00Z', '2030-01-01T00:00:00Z'),
               ('h2', 'd1', 'e2', 1, 2500, 'USD', 'held', '2030-01-01T00:03:00Z', '2030-01-01T00:00:00Z');
        insert into units (id, drop_id, state, hold_id) values
            ('u2', 'd1', 'held', 'h2'), ('u3', 'd1', 'available', null);
    ";

    async fn seeded(name: &str) -> Res<Option<Client>> {
        let Ok(admin_url) = std::env::var("DATABASE_URL") else {
            return Ok(None);
        };
        let url = fresh_database(
            &admin_url,
            &format!("dq_audit_{}_{name}", std::process::id()),
        )
        .await?;
        let pool = dropqueue_db::connect(&url, 1).await.map_err(failed)?;
        dropqueue_db::migrate(&pool).await.map_err(failed)?;
        let client = connect(&url).await?;
        client.batch_execute(SEED_SQL).await.map_err(failed)?;
        Ok(Some(client))
    }

    #[tokio::test]
    async fn confirmed_hold_without_matching_inventory_is_detected() -> Res<()> {
        let Some(client) = seeded("missing").await? else {
            return Ok(());
        };
        client
            .batch_execute(
                "update holds set state = 'confirmed' where id = 'h1';
             insert into confirmations values ('h1', 'evt', '2030-01-01T00:01:00Z');
             insert into units (id, drop_id, state) values ('u1', 'd1', 'available')",
            )
            .await
            .map_err(failed)?;
        assert_eq!(violations(&client, "d1", 3).await?.inventory_mismatch, 1);
        Ok(())
    }

    #[tokio::test]
    async fn consistent_rows_report_no_violations() -> Res<()> {
        let Some(client) = seeded("clean").await? else {
            return Ok(());
        };
        client
            .batch_execute(
                "insert into units (id, drop_id, state, hold_id) values ('u1', 'd1', 'held', 'h1')",
            )
            .await
            .map_err(failed)?;
        assert_eq!(
            violations(&client, "d1", 3).await?,
            DatabaseViolations::default()
        );
        Ok(())
    }

    #[tokio::test]
    async fn oversold_units_are_counted() -> Res<()> {
        let Some(client) = seeded("oversell").await? else {
            return Ok(());
        };
        client
            .batch_execute(
                "insert into units (id, drop_id, state, hold_id) values ('u1', 'd1', 'held', 'h1')",
            )
            .await
            .map_err(failed)?;
        let found = violations(&client, "d1", 1).await?;
        assert_eq!(
            found,
            DatabaseViolations {
                inventory_mismatch: 0,
                oversell: 4,
                double_confirmation: 0
            }
        );
        Ok(())
    }

    #[tokio::test]
    async fn a_confirmed_unit_under_an_unconfirmed_hold_is_a_double_confirmation() -> Res<()> {
        let Some(client) = seeded("double").await? else {
            return Ok(());
        };
        client
            .batch_execute(
                "insert into confirmations (hold_id, event_id, confirmed_at) values ('h1', 'evt-1', '2030-01-01T00:01:00Z');
                 insert into units (id, drop_id, state, hold_id, confirmation_hold_id) values ('u1', 'd1', 'confirmed', 'h1', 'h1')",
            )
            .await
            .map_err(failed)?;
        let found = violations(&client, "d1", 3).await?;
        assert_eq!(
            found,
            DatabaseViolations {
                inventory_mismatch: 1,
                oversell: 0,
                double_confirmation: 1
            }
        );
        Ok(())
    }
}
