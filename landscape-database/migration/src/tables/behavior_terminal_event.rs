use sea_orm_migration::prelude::*;

#[derive(Iden)]
pub enum BehaviorTerminalEvent {
    Table,
    Id,
    Mac,
    Ip,
    Kind,
    TsMs,
}
