use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("recipes", |table| {
            table.string("source_url").length(2048).nullable();
        })
        .await
}
