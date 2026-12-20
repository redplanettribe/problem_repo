let sql = format!("WITH gone AS (DELETE FROM votes RETURNING 1) SELECT {x}");
