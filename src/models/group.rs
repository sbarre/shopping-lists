use laravel::model::model;

#[model]
pub struct Group {
    pub id: i64,
    pub name: String,
}
