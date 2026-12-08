use laravel::db::{AnyTransaction, Driver};

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("api_key").nullable().unique();
        })
        .await?;

    // New users get theirs from `User::creating`; existing ones need one now, from the database's secure random source...
    let sql = match tx.driver() {
        Driver::Postgres => {
            "UPDATE users SET api_key = replace(gen_random_uuid()::text || gen_random_uuid()::text, '-', '') WHERE api_key IS NULL"
        }
        _ => "UPDATE users SET api_key = lower(hex(randomblob(20))) WHERE api_key IS NULL",
    };

    tx.query(sql).statement().await?;

    Ok(())
}
