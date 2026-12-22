use sea_orm_migration::prelude::*;

#[derive(Iden)]
pub enum BehaviorModuleRecord {
    Table,
    Id,
    Module,
    Payload,
    UpdatedAt,
}
