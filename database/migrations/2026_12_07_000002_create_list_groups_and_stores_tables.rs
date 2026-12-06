use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("group_list", |table| {
            table.foreign_id("list_id").references("lists").cascade_on_delete();
            table.foreign_id("group_id").references("groups").cascade_on_delete();
            table.primary(["list_id", "group_id"]);
        })
        .await?;

    tx.schema()
        .create("list_store", |table| {
            table.foreign_id("list_id").references("lists").cascade_on_delete();
            table.foreign_id("store_id").references("stores").cascade_on_delete();
            table.primary(["list_id", "store_id"]);
        })
        .await
}
