use sea_orm_migration::prelude::*;

#[derive(Iden)]
pub enum BehaviorRuntimeState {
    Table,
    Id,
    Epoch,
    UpdatedAt,
}
