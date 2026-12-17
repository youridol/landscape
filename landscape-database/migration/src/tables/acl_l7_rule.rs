use sea_orm_migration::prelude::*;

#[derive(Iden)]
pub enum AclL7Rule {
    Table,
    Id,
    Enable,
    Name,
    Prio,
    Action,
    EnforcementPoint,
    OnUnclassified,
    RateLimitScope,
    MatchSet,
    Protocols,
    Source,
    Destination,
    Schedule,
    ValidUntil,
    Remark,
    UpdateAt,
}
