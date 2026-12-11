use dropqueue_app::StoreError;

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error("database error: {0}")]
    Sql(#[from] sqlx::Error),
    #[error("stored data does not match the domain rules")]
    Corrupt,
}

impl From<DbError> for StoreError {
    fn from(_: DbError) -> Self {
        StoreError
    }
}
