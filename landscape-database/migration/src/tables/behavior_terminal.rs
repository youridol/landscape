use sea_orm_migration::prelude::*;

#[derive(Iden)]
pub enum BehaviorTerminal {
    Table,
    Id,
    Mac,
    Ip,
    Name,
    Brand,
    Model,
    DeviceType,
    Online,
    FirstSeenMs,
    LastSeenMs,
    SharedFlag,
}
