use laravel::model::{BelongsTo, BelongsToMany, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;

use crate::models::{Group, List, Store};

#[model]
pub struct Item {
    pub id: i64,
    pub list_id: i64,
    pub name: String,
    pub quantity: Decimal,
    #[default]
    pub purchased: bool,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,

    #[belongs_to]
    pub list: BelongsTo<List>,
    #[belongs_to_many]
    pub groups: BelongsToMany<Group>,
    #[belongs_to_many]
    pub stores: BelongsToMany<Store>,
}
