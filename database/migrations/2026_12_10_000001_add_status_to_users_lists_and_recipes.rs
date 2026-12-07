use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    for name in ["users", "lists", "recipes"] {
        tx.schema()
            .alter(name, |table| {
                table.integer("status").default(10);
            })
            .await?;
    }

    // Deleted rows keep their name and email, so uniqueness covers the rest only...
    tx.schema()
        .alter("users", |table| {
            table.drop_unique(["email"]);
        })
        .await?;

    tx.query("CREATE UNIQUE INDEX users_email_unique ON users (email) WHERE status <> -1")
        .statement()
        .await?;

    tx.query("DROP INDEX recipes_name_lower_unique").statement().await?;

    tx.query("CREATE UNIQUE INDEX recipes_name_lower_unique ON recipes (lower(name)) WHERE status <> -1")
        .statement()
        .await?;

    Ok(())
}
