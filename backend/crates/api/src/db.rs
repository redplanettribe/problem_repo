//! Database schema: the migrations embedded in the binary.

use sqlx::migrate::Migrator;

/// Every migration in `backend/migrations`, embedded at compile time. Forward-only and
/// timestamped; applied by `backend migrate` (ADR 0007) and by `#[sqlx::test]`.
pub static MIGRATOR: Migrator = sqlx::migrate!("../../migrations");
