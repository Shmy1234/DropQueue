use dropqueue_app::{DropCreated, DropSettings, UnitCounts};
use dropqueue_domain::Currency;
use sqlx::postgres::PgRow;
use sqlx::{PgConnection, Row};
use time::OffsetDateTime;

use crate::DbError;

const SELECT_DROP: &str = "select id, name, units, unit_price_minor, currency, opens_at,
    lottery_window_seconds, hold_ttl_seconds, admission_ttl_seconds, max_units_per_customer,
    admission_batch, seed, seed_commitment, admission_frontier, lottery_finalized
    from drops where id = $1 for update";

#[derive(Debug, Clone)]
pub struct DropRow {
    pub id: String,
    pub settings: DropSettings,
    pub seed: String,
    pub seed_commitment: String,
    pub frontier: i32,
    pub finalized: bool,
}

impl DropRow {
    pub fn created(&self) -> DropCreated {
        DropCreated {
            drop_id: self.id.clone(),
            settings: self.settings.clone(),
            seed_commitment: self.seed_commitment.clone(),
        }
    }

    pub fn window_closes_at(&self) -> OffsetDateTime {
        self.settings.window_closes_at()
    }

    fn from_row(row: &PgRow) -> Result<Self, DbError> {
        let currency: String = row.try_get("currency")?;
        let settings = DropSettings {
            name: row.try_get("name")?,
            units: row.try_get("units")?,
            unit_price_minor: row.try_get("unit_price_minor")?,
            currency: Currency::parse(&currency).map_err(|_| DbError::Corrupt)?,
            opens_at: row.try_get("opens_at")?,
            lottery_window_seconds: row.try_get("lottery_window_seconds")?,
            hold_ttl_seconds: row.try_get("hold_ttl_seconds")?,
            admission_ttl_seconds: row.try_get("admission_ttl_seconds")?,
            max_units_per_customer: row.try_get("max_units_per_customer")?,
            admission_batch: row.try_get("admission_batch")?,
        };
        Ok(Self {
            id: row.try_get("id")?,
            settings,
            seed: row.try_get("seed")?,
            seed_commitment: row.try_get("seed_commitment")?,
            frontier: row.try_get("admission_frontier")?,
            finalized: row.try_get("lottery_finalized")?,
        })
    }
}

pub async fn lock_drop(conn: &mut PgConnection, drop_id: &str) -> Result<Option<DropRow>, DbError> {
    let row = sqlx::query(SELECT_DROP)
        .bind(drop_id)
        .fetch_optional(&mut *conn)
        .await?;
    row.as_ref().map(DropRow::from_row).transpose()
}

pub async fn unit_counts(conn: &mut PgConnection, drop_id: &str) -> Result<UnitCounts, DbError> {
    let (total, available, held, confirmed): (i64, i64, i64, i64) = sqlx::query_as(
        "select count(*),
                count(*) filter (where state = 'available'),
                count(*) filter (where state = 'held'),
                count(*) filter (where state = 'confirmed')
         from units where drop_id = $1",
    )
    .bind(drop_id)
    .fetch_one(&mut *conn)
    .await?;
    Ok(UnitCounts {
        total,
        available,
        held,
        confirmed,
    })
}
