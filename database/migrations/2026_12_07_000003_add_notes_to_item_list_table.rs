use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("item_list", |table| {
            table.text("notes").nullable();
        })
        .await
}
