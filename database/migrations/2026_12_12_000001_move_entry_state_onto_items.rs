use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .alter("items", |table| {
            table.decimal("quantity", 8, 3).default(1);
            table.boolean("purchased").default(false);
            table.text("notes").nullable();
        })
        .await?;

    // An item on several lists takes everything from its most recently changed entry...
    tx.query(
        "UPDATE items SET
            quantity = (SELECT quantity FROM item_list WHERE item_id = items.id ORDER BY updated_at DESC, list_id DESC LIMIT 1),
            purchased = (SELECT purchased FROM item_list WHERE item_id = items.id ORDER BY updated_at DESC, list_id DESC LIMIT 1),
            notes = (SELECT notes FROM item_list WHERE item_id = items.id ORDER BY updated_at DESC, list_id DESC LIMIT 1)
         WHERE EXISTS (SELECT 1 FROM item_list WHERE item_id = items.id)",
    )
    .statement()
    .await?;

    tx.schema()
        .alter("item_list", |table| {
            table.drop_column(["quantity", "purchased", "notes"]);
        })
        .await
}
