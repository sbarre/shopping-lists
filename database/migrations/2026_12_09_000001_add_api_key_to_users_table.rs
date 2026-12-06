use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("users", |table| {
            table.string("api_key").nullable().unique();
        })
        .await?;

    // New users get theirs from `User::creating`; existing ones need one now.
    tx.query("UPDATE users SET api_key = lower(hex(randomblob(20))) WHERE api_key IS NULL")
        .statement()
        .await?;

    Ok(())
}
