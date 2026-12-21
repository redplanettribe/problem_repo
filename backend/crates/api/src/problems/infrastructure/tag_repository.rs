use domain::members::application::RepositoryError;
use domain::problems::application::{TagRepository, TaggedPosts};
use domain::problems::{Tag, TagRulings};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::storage::{classify, delete_unused_tags, failed};

/// The pool of **Tags** in Postgres, with what maintainers decided about them and the log of
/// those created. The posts that carry a **Tag** are the **Problems** `problem_tags` links to it
/// and the **Solutions** `solution_tags` links to it: one pool for both kinds (ADR 0027).
pub struct PgTagRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgTagRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl TagRepository for PgTagRepository<'_> {
    async fn rulings(&self, typed: &[Tag]) -> Result<TagRulings, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            let folded: Vec<&str> = typed.iter().map(Tag::folded).collect();
            let merged = sqlx::query!(
                "SELECT folded, display FROM merged_tags WHERE folded = ANY($1::text[])",
                &folded as &[&str],
            )
            .fetch_all(&mut *connection)
            .await?
            .into_iter()
            .map(|row| Ok((row.folded, stored_tag(&row.display)?)))
            .collect::<Result<Vec<_>, sqlx::Error>>()?;
            let named: Vec<&str> = folded
                .iter()
                .copied()
                .chain(merged.iter().map(|(_, target)| target.folded()))
                .collect();
            let refused = sqlx::query_scalar!(
                "SELECT folded FROM refused_tags WHERE folded = ANY($1::text[])",
                &named as &[&str],
            )
            .fetch_all(&mut *connection)
            .await?;
            Ok(TagRulings::new(refused, merged))
        };
        read.await
            .map_err(failed("read what maintainers decided about the Tags"))
    }

    async fn refuse(&self, tag: &Tag) -> Result<TaggedPosts, RepositoryError> {
        let refuse = async {
            let mut transaction = self.pool.begin().await?;
            lock_carriers(&mut transaction, &[tag]).await?;
            let carriers = carriers_of(&mut transaction, tag).await?;
            drop_tag(&mut transaction, tag).await?;
            sqlx::query!(
                "INSERT INTO refused_tags (folded) VALUES ($1) ON CONFLICT DO NOTHING",
                tag.folded(),
            )
            .execute(&mut *transaction)
            .await?;
            for post_id in carriers.every_post() {
                classify(&mut transaction, post_id).await?;
            }
            transaction.commit().await?;
            Ok(carriers.counted())
        };
        refuse.await.map_err(failed("refuse the Tag"))
    }

    async fn allow(&self, tag: &Tag) -> Result<bool, RepositoryError> {
        sqlx::query!("DELETE FROM refused_tags WHERE folded = $1", tag.folded())
            .execute(self.pool)
            .await
            .map(|allowed| allowed.rows_affected() == 1)
            .map_err(failed("allow the Tag"))
    }

    async fn merge(&self, from: &Tag, into: &Tag) -> Result<TaggedPosts, RepositoryError> {
        let merge = async {
            let mut transaction = self.pool.begin().await?;
            lock_carriers(&mut transaction, &[from, into]).await?;
            let moved = carriers_of(&mut transaction, from).await?;
            let kept = carriers_of(&mut transaction, into).await?;
            if from == into || moved.is_empty() {
                // Nothing to carry over: the target keeps its row, if it has one, and takes
                // the display form given; a Tag no post carries gets no row.
                sqlx::query!(
                    "UPDATE tags SET display = $2 WHERE folded = $1",
                    into.folded(),
                    into.display(),
                )
                .execute(&mut *transaction)
                .await?;
            } else {
                let into_id = sqlx::query_scalar!(
                    "INSERT INTO tags (id, folded, display) VALUES ($1, $2, $3)
                     ON CONFLICT (folded) DO UPDATE SET display = EXCLUDED.display
                     RETURNING id",
                    Uuid::now_v7(),
                    into.folded(),
                    into.display(),
                )
                .fetch_one(&mut *transaction)
                .await?;
                // A post that carried both keeps the one link it has to `into`.
                sqlx::query!(
                    "INSERT INTO problem_tags (problem_id, tag_id) SELECT unnest($1::uuid[]), $2
                     ON CONFLICT DO NOTHING",
                    &moved.problems,
                    into_id,
                )
                .execute(&mut *transaction)
                .await?;
                sqlx::query!(
                    "INSERT INTO solution_tags (solution_id, tag_id) SELECT unnest($1::uuid[]), $2
                     ON CONFLICT DO NOTHING",
                    &moved.solutions,
                    into_id,
                )
                .execute(&mut *transaction)
                .await?;
            }
            if from != into {
                drop_tag(&mut transaction, from).await?;
            }
            remember_merge(&mut transaction, from, into).await?;
            // The posts that already carried `into` read its display form, which may change.
            let mut touched: Vec<Uuid> = moved.every_post().chain(kept.every_post()).collect();
            touched.sort_unstable();
            touched.dedup();
            for post_id in touched {
                classify(&mut transaction, post_id).await?;
            }
            transaction.commit().await?;
            Ok(moved.counted())
        };
        merge.await.map_err(failed("merge the Tag"))
    }

    async fn forget_creations_before(&self, before: OffsetDateTime) -> Result<(), RepositoryError> {
        sqlx::query!("DELETE FROM tag_creations WHERE created_at <= $1", before)
            .execute(self.pool)
            .await
            .map(|_| ())
            .map_err(failed("forget the Tags created more than a day ago"))
    }

    async fn delete_unused(&self) -> Result<u64, RepositoryError> {
        let delete = async {
            let mut transaction = self.pool.begin().await?;
            let unused = sqlx::query_scalar!(
                "SELECT id FROM tags
                 WHERE NOT EXISTS (SELECT 1 FROM problem_tags WHERE tag_id = tags.id)
                   AND NOT EXISTS (SELECT 1 FROM solution_tags WHERE tag_id = tags.id)"
            )
            .fetch_all(&mut *transaction)
            .await?;
            let deleted = delete_unused_tags(&mut transaction, &unused).await?;
            transaction.commit().await?;
            Ok(deleted)
        };
        delete
            .await
            .map_err(failed("delete the Tags no post carries"))
    }
}

/// Locks every **Problem** that carries one of `tags`, then every **Solution**, a **Hidden** one
/// included, each in order of id, then the rows of `tags` that exist, in order of folded form.
///
/// A post before its Tags, as an edit and a removal of either kind lock them, so a command and
/// an edit of a post it touches never deadlock: one waits for the other, where an edit holding
/// its post and waiting on a Tag would otherwise hold back the rewrite of that post's searched
/// words. A Problem before a Solution, as a statement that one addresses the other locks them.
/// A post a write puts one of `tags` on meanwhile waits on the Tag's lock, and is found by the
/// statements that follow.
async fn lock_carriers(connection: &mut PgConnection, tags: &[&Tag]) -> Result<(), sqlx::Error> {
    let folded: Vec<&str> = tags.iter().map(|tag| tag.folded()).collect();
    sqlx::query!(
        "SELECT id FROM problems
         WHERE id IN (SELECT problem_id FROM problem_tags
                      WHERE tag_id IN (SELECT id FROM tags WHERE folded = ANY($1::text[])))
         ORDER BY id
         FOR UPDATE",
        &folded as &[&str],
    )
    .fetch_all(&mut *connection)
    .await?;
    sqlx::query!(
        "SELECT id FROM solutions
         WHERE id IN (SELECT solution_id FROM solution_tags
                      WHERE tag_id IN (SELECT id FROM tags WHERE folded = ANY($1::text[])))
         ORDER BY id
         FOR UPDATE",
        &folded as &[&str],
    )
    .fetch_all(&mut *connection)
    .await?;
    sqlx::query!(
        "SELECT id FROM tags WHERE folded = ANY($1::text[]) ORDER BY folded FOR UPDATE",
        &folded as &[&str],
    )
    .fetch_all(connection)
    .await?;
    Ok(())
}

/// The posts that carry a **Tag**, a **Hidden** one included, by kind, each in order of id.
struct Carriers {
    problems: Vec<Uuid>,
    solutions: Vec<Uuid>,
}

impl Carriers {
    fn is_empty(&self) -> bool {
        self.problems.is_empty() && self.solutions.is_empty()
    }

    /// The id of every post, of either kind: ids are unique across both tables, so the searched
    /// words of each are rewritten by its id alone.
    fn every_post(&self) -> impl Iterator<Item = Uuid> + '_ {
        self.problems.iter().chain(&self.solutions).copied()
    }

    fn counted(&self) -> TaggedPosts {
        let count = |posts: &[Uuid]| u64::try_from(posts.len()).unwrap_or(u64::MAX);
        TaggedPosts {
            problems: count(&self.problems),
            solutions: count(&self.solutions),
        }
    }
}

/// The posts that carry `tag`, a **Hidden** one included.
async fn carriers_of(connection: &mut PgConnection, tag: &Tag) -> Result<Carriers, sqlx::Error> {
    let problems = sqlx::query_scalar!(
        "SELECT problem_id FROM problem_tags
         WHERE tag_id IN (SELECT id FROM tags WHERE folded = $1)
         ORDER BY problem_id",
        tag.folded(),
    )
    .fetch_all(&mut *connection)
    .await?;
    let solutions = sqlx::query_scalar!(
        "SELECT solution_id FROM solution_tags
         WHERE tag_id IN (SELECT id FROM tags WHERE folded = $1)
         ORDER BY solution_id",
        tag.folded(),
    )
    .fetch_all(connection)
    .await?;
    Ok(Carriers {
        problems,
        solutions,
    })
}

/// Takes `tag` off every post of either kind and deletes its row, as a refusal and a merge do.
async fn drop_tag(connection: &mut PgConnection, tag: &Tag) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "DELETE FROM problem_tags WHERE tag_id IN (SELECT id FROM tags WHERE folded = $1)",
        tag.folded(),
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!(
        "DELETE FROM solution_tags WHERE tag_id IN (SELECT id FROM tags WHERE folded = $1)",
        tag.folded(),
    )
    .execute(&mut *connection)
    .await?;
    sqlx::query!("DELETE FROM tags WHERE folded = $1", tag.folded())
        .execute(connection)
        .await?;
    Ok(())
}

/// Records that `from` stands for `into` from then on, and so does every folded form that stood
/// for `from` or for `into`, so a merge of a merge's target moves what was merged into it along;
/// `into` itself stands for nothing else any more, so merging back undoes a merge. When the two
/// fold alike, nothing stands for `from` but itself.
async fn remember_merge(
    connection: &mut PgConnection,
    from: &Tag,
    into: &Tag,
) -> Result<(), sqlx::Error> {
    sqlx::query!("DELETE FROM merged_tags WHERE folded = $1", into.folded())
        .execute(&mut *connection)
        .await?;
    // SQL never folds a Tag, so the targets are folded here, from their display forms.
    let recorded = sqlx::query!("SELECT folded, display FROM merged_tags FOR UPDATE")
        .fetch_all(&mut *connection)
        .await?;
    let mut moved = Vec::new();
    for row in recorded {
        let target = stored_tag(&row.display)?;
        if target == *from || target == *into {
            moved.push(row.folded);
        }
    }
    sqlx::query!(
        "UPDATE merged_tags SET display = $2 WHERE folded = ANY($1::text[])",
        &moved,
        into.display(),
    )
    .execute(&mut *connection)
    .await?;
    if from != into {
        sqlx::query!(
            "INSERT INTO merged_tags (folded, display) VALUES ($1, $2)
             ON CONFLICT (folded) DO UPDATE SET display = EXCLUDED.display",
            from.folded(),
            into.display(),
        )
        .execute(connection)
        .await?;
    }
    Ok(())
}

/// The **Tag** a display form stored by a merge names. Only a Tag's display form is stored, so
/// one out of shape is a row this code did not write.
fn stored_tag(display: &str) -> Result<Tag, sqlx::Error> {
    Tag::new(display).map_err(|error| sqlx::Error::Decode(Box::new(error)))
}
