use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("item_store", |table| {
            table.foreign_id("item_id").references("items").cascade_on_delete();
            table.foreign_id("store_id").references("stores").cascade_on_delete();
            table.primary(["item_id", "store_id"]);
        })
        .await
}