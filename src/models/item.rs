use laravel::model::{BelongsToMany, Joined, join_row, model};
use laravel::numeric::Decimal;
use laravel::time::Timestamp;
use serde::Serialize;

use crate::models::{Group, List, Store, User};

/// A thing the household buys, independent of any list.
#[model]
pub struct Item {
    pub id: i64,
    pub name: String,
    #[serde(skip)]
    pub created_at: Timestamp,
    #[serde(skip)]
    pub updated_at: Timestamp,

    #[belongs_to_many]
    pub groups: BelongsToMany<Group>,
    #[belongs_to_many]
    pub stores: BelongsToMany<Store>,
    #[serde(skip)]
    #[belongs_to_many]
    pub lists: BelongsToMany<List, ListEntry>,
}

/// An item on a list: how much, whether it's been bought there, and notes for it.
#[join_row(table = "item_list")]
pub struct ListEntry {
    pub quantity: Decimal,
    #[default]
    pub purchased: bool,
    #[default]
    pub notes: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

/// The API's flat view of an entry: the item's fields with the list's.
#[derive(Clone, Debug, Serialize)]
pub struct Entry {
    pub id: i64,
    pub list_id: i64,
    pub name: String,
    pub quantity: Decimal,
    pub purchased: bool,
    pub notes: Option<String>,
    pub groups: Vec<Group>,
    pub stores: Vec<Store>,
}

impl Entry {
    /// Needs the item's groups and stores loaded.
    pub fn new(list_id: i64, item: &Joined<Item, ListEntry>) -> Self {
        Self {
            id: item.id,
            list_id,
            name: item.name.clone(),
            // Postgres reads back the column's full scale ("2.000"), SQLite what was written ("2")...
            quantity: item.join.quantity.normalized(),
            purchased: item.join.purchased,
            notes: item.join.notes.clone(),
            groups: item.groups.to_vec(),
            stores: item.stores.to_vec(),
        }
    }
}

impl Item {
    /// Visible when it's on a list the user can see, or on no (undeleted) list at all.
    pub async fn is_visible_to(&self, user: &User) -> laravel::Result<bool> {
        let lists = self.lists().query().filter(List::active()).get().await?;

        if lists.is_empty() {
            return Ok(true);
        }

        for list in lists {
            if list.is_visible_to(user).await? {
                return Ok(true);
            }
        }

        Ok(false)
    }
}
