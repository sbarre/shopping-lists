use laravel::model::model;

#[model]
pub struct Store {
    pub id: i64,
    pub name: String,
}
