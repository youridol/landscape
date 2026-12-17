use sea_orm_migration::prelude::*;

#[derive(Iden)]
pub enum LearnedFeature {
    Table,
    Id,
    Fingerprint,
    ProtocolId,
    Status,
    ObservationCount,
    Confidence,
    CreatedAt,
    UpdatedAt,
    DeprecatedAt,
    Kind,
}
