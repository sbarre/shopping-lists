use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("item_events", |table| {
            table.id();
            // Deliberately unconstrained: audit history must outlive the
            // item and the actor, so deletion never cascades here.
            table.integer("item_id");
            table.integer("actor_id");
            table.string("action");
            table.json("changes");
            table.timestamp("at");
        })
        .await
}