use domain::images::ImageKey;
use domain::members::MemberId;
use domain::members::application::RepositoryError;
use domain::problems::application::{CountedPosts, ProblemRepository};
use domain::problems::{
    CapsInForce, Hiding, ListedRemoval, NewTagCap, PostKind, Problem, RemovalRecord, Remover,
    StoredPosts,
};
use domain::solutions::application::{
    Addressing, ExistingSolution, NamedSolution, NewAddressStatement, NewSolution,
    PostingWithNewProblem, PublicRepository, RemovedSolution, SolutionContent, SolutionEditing,
    SolutionPosting, SolutionRemoving, SolutionRepository, SolutionState, Withdrawal,
};
use domain::solutions::{AddressStatement, WhereToUse};
use sqlx::{PgConnection, PgPool};
use time::OffsetDateTime;
use uuid::Uuid;

use super::filing;
use super::queries::lock_visible_solution;
use super::storage::{failed, lock_member};
use crate::problems::{
    self, NotPostable, PgProblemRepository, claim_tags, delete_unused_tags, store_problem,
};

/// The **Solutions** in Postgres, for the writes a use case makes. A post reads `solutions`
/// directly, not through `visible_solutions!`, since a **Hidden** one still holds its
/// **Repository**, and so do an edit, whose poster is told that theirs is **Hidden**, a
/// removal, which takes a **Hidden** one too, and a hide and an unhide; a statement is
/// made and withdrawn only about one anyone can see, though a maintainer deletes any.
pub struct PgSolutionRepository<'a> {
    pool: &'a PgPool,
}

impl<'a> PgSolutionRepository<'a> {
    /// The repository over `pool`.
    #[must_use]
    pub const fn new(pool: &'a PgPool) -> Self {
        Self { pool }
    }
}

impl SolutionRepository for PgSolutionRepository<'_> {
    async fn category_slugs(&self) -> Result<Vec<String>, RepositoryError> {
        PgProblemRepository::new(self.pool).category_slugs().await
    }

    async fn with_repository(
        &self,
        repository: &PublicRepository,
        problem: Option<i64>,
    ) -> Result<Option<ExistingSolution>, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            existing(&mut connection, repository, problem).await
        };
        read.await
            .map_err(failed("look for the Solution of a Repository"))
    }

    async fn post(
        &self,
        solution: &NewSolution,
        problem: i64,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<SolutionPosting, RepositoryError> {
        let post = async {
            let mut transaction = self.pool.begin().await?;
            // The Member before the Problem, as every other write of a Member's takes them.
            if !lock_member(&mut transaction, solution.posted_by).await? {
                return Ok(SolutionPosting::NoMember);
            }
            let Some(problem_id) =
                problems::lock_visible_problem(&mut transaction, problem).await?
            else {
                return Ok(SolutionPosting::NoProblem);
            };
            // Looked for before the caps are judged, since no cap refuses what is never counted.
            // It sees what another post of this Member's stored, which the lock waited for.
            let already = existing(&mut transaction, &solution.repository, Some(problem)).await?;
            if let Some(existing) = already {
                return Ok(SolutionPosting::AlreadyASolution(existing));
            }
            // Other Members' posts are not locked out, so the site-wide caps may overshoot by a
            // few (ADR 0019).
            let counted =
                counted_posts(&mut transaction, solution.posted_by, caps.counted_after()).await?;
            let fills_site_cap = match caps.judge(counted.stored()) {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(SolutionPosting::CapReached(reached)),
            };
            let number = match insert_or_find(&mut transaction, solution, Some(problem)).await? {
                Ok(number) => number,
                Err(existing) => return Ok(SolutionPosting::AlreadyASolution(existing)),
            };
            // After the insert, so that a post waiting for another of the same Repository holds no
            // Tag; a refusal leaves the transaction uncommitted, and the Solution with it.
            let claimed = claim_tags(
                &mut transaction,
                solution.posted_by,
                solution.posted_at,
                &[],
                &solution.content.tags,
                new_tags,
            )
            .await?;
            let tag_ids = match claimed {
                Ok(tag_ids) => tag_ids,
                Err(reached) => return Ok(SolutionPosting::TagCapReached(reached)),
            };
            let categories = &solution.content.categories;
            filing::file(&mut transaction, solution.id, categories, &tag_ids).await?;
            insert_posters_statement(&mut transaction, solution, problem_id).await?;
            transaction.commit().await?;
            Ok(SolutionPosting::Posted {
                number,
                fills_site_cap,
            })
        };
        post.await.map_err(failed("post the Solution"))
    }

    async fn problem_already_posted(
        &self,
        posted_by: MemberId,
        problem: &Problem,
    ) -> Result<Option<i64>, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            already_posted(&mut connection, posted_by, problem).await
        };
        read.await
            .map_err(failed("look for a Problem already posted"))
    }

    async fn post_with_new_problem(
        &self,
        solution: &NewSolution,
        problem: &Problem,
        caps: &CapsInForce,
        new_tags: &NewTagCap,
    ) -> Result<PostingWithNewProblem, RepositoryError> {
        let post = async {
            let mut transaction = self.pool.begin().await?;
            // It serialises this with every post of theirs, of either kind: each takes this row.
            let posted_by = solution.posted_by;
            if !lock_member(&mut transaction, posted_by).await? {
                return Ok(PostingWithNewProblem::NoMember);
            }
            // The same form sent at once stored both while the lock was waited for: beside that
            // Problem, the Solution found is a repeat.
            let earlier = already_posted(&mut transaction, posted_by, problem).await?;
            let already = existing(&mut transaction, &solution.repository, earlier).await?;
            if let Some(existing) = already {
                return Ok(PostingWithNewProblem::AlreadyASolution(existing));
            }
            let counted = counted_posts(&mut transaction, posted_by, caps.counted_after()).await?;
            let fills_solution_cap = match caps.judge(counted.stored()) {
                Ok(fills_site_cap) => fills_site_cap,
                Err(reached) => return Ok(PostingWithNewProblem::SolutionCapReached(reached)),
            };
            let judged =
                problems::judge_new_problem(&mut transaction, problem, posted_by, caps).await?;
            let fills_problem_cap = match judged {
                Ok(fills_site_cap) => fills_site_cap,
                Err(NotPostable::AlreadyPosted(earlier)) => {
                    return Ok(PostingWithNewProblem::ProblemAlreadyPosted(earlier.number));
                }
                Err(NotPostable::CapReached(reached)) => {
                    return Ok(PostingWithNewProblem::ProblemCapReached(reached));
                }
            };
            let number = match insert_or_find(&mut transaction, solution, None).await? {
                Ok(number) => number,
                Err(existing) => return Ok(PostingWithNewProblem::AlreadyASolution(existing)),
            };
            // Claimed once for both posts, so that a new Tag is counted and logged once.
            let claimed = claim_tags(
                &mut transaction,
                posted_by,
                solution.posted_at,
                &[],
                &solution.content.tags,
                new_tags,
            )
            .await?;
            let tag_ids = match claimed {
                Ok(tag_ids) => tag_ids,
                Err(reached) => return Ok(PostingWithNewProblem::TagCapReached(reached)),
            };
            let categories = &solution.content.categories;
            filing::file(&mut transaction, solution.id, categories, &tag_ids).await?;
            let problem_number =
                store_problem(&mut transaction, problem, categories, &tag_ids, posted_by).await?;
            insert_posters_statement(&mut transaction, solution, problem.id()).await?;
            transaction.commit().await?;
            Ok(PostingWithNewProblem::Posted {
                solution: number,
                fills_solution_cap,
                problem: problem_number,
                fills_problem_cap,
            })
        };
        post.await
            .map_err(failed("post the Solution with a new Problem"))
    }

    async fn edit(
        &self,
        number: i64,
        edited_by: MemberId,
        content: Option<&SolutionContent>,
        edited_at: OffsetDateTime,
        new_tags: &NewTagCap,
    ) -> Result<SolutionEditing, RepositoryError> {
        let edit = async {
            let mut transaction = self.pool.begin().await?;
            // The Member before the Solution, as every other write of a Member's takes them; one
            // who just left is answered as one, and not as someone else.
            if !lock_member(&mut transaction, edited_by).await? {
                return Ok(SolutionEditing::NoMember);
            }
            // Locking the Solution makes a hide, a removal or another edit wait for this one, so
            // one is never edited once it is Hidden. Someone else's is not locked: it is
            // answered as no Solution, whoever can see it.
            let solution = sqlx::query!(
                r#"SELECT id, name, description, where_to_use, hidden_at IS NOT NULL AS "hidden!"
                   FROM solutions
                   WHERE number = $1 AND posted_by = $2
                   FOR NO KEY UPDATE"#,
                number,
                edited_by.as_uuid(),
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(solution) = solution else {
                return Ok(SolutionEditing::NoSolution);
            };
            if solution.hidden {
                return Ok(SolutionEditing::Hidden);
            }
            let Some(content) = content else {
                return Ok(SolutionEditing::Refused);
            };
            let text = &content.text;
            let same_text = text.is_stored_as(
                &solution.name,
                &solution.description,
                solution.where_to_use.as_deref(),
            );
            if same_text && filing::is_filed_as(&mut transaction, solution.id, content).await? {
                return Ok(SolutionEditing::Unchanged);
            }
            let carried = filing::tags_on(&mut transaction, solution.id).await?;
            let claimed = claim_tags(
                &mut transaction,
                edited_by,
                edited_at,
                &carried,
                &content.tags,
                new_tags,
            )
            .await?;
            let tag_ids = match claimed {
                Ok(tag_ids) => tag_ids,
                Err(reached) => return Ok(SolutionEditing::TagCapReached(reached)),
            };
            sqlx::query!(
                "UPDATE solutions
                 SET name = $2, description = $3, where_to_use = $4, edited_at = $5,
                     updated_at = $5
                 WHERE id = $1",
                solution.id,
                text.name(),
                text.description(),
                text.where_to_use().map(WhereToUse::as_str),
                edited_at,
            )
            .execute(&mut *transaction)
            .await?;
            filing::unfile(&mut transaction, solution.id).await?;
            filing::file(&mut transaction, solution.id, &content.categories, &tag_ids).await?;
            delete_unused_tags(&mut transaction, &carried).await?;
            transaction.commit().await?;
            Ok(SolutionEditing::Edited)
        };
        edit.await.map_err(failed("edit the Solution"))
    }

    async fn state(&self, number: i64) -> Result<Option<SolutionState>, RepositoryError> {
        let row = sqlx::query!(
            "SELECT hidden_at, hidden_reason, hidden_note FROM solutions WHERE number = $1",
            number,
        )
        .fetch_optional(self.pool)
        .await
        .map_err(failed("read whether the Solution is Hidden"))?;
        let Some(row) = row else {
            return Ok(None);
        };
        let hiding = problems::stored_hiding(row.hidden_at, row.hidden_reason, row.hidden_note)
            .map_err(failed("read whether the Solution is Hidden"))?;
        Ok(Some(
            hiding.map_or(SolutionState::Shown, SolutionState::Hidden),
        ))
    }

    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<bool, RepositoryError> {
        let hidden = sqlx::query!(
            "UPDATE solutions SET hidden_at = $2, hidden_reason = $3, hidden_note = $4
             WHERE number = $1 AND hidden_at IS NULL",
            number,
            hiding.hidden_at(),
            hiding.reason().name(),
            hiding.note(),
        )
        .execute(self.pool)
        .await
        .map_err(failed("hide the Solution"))?;
        Ok(hidden.rows_affected() == 1)
    }

    async fn unhide(&self, number: i64) -> Result<bool, RepositoryError> {
        let shown = sqlx::query!(
            "UPDATE solutions SET hidden_at = NULL, hidden_reason = NULL, hidden_note = NULL
             WHERE number = $1 AND hidden_at IS NOT NULL",
            number,
        )
        .execute(self.pool)
        .await
        .map_err(failed("show the Solution again"))?;
        Ok(shown.rows_affected() == 1)
    }

    async fn remove(
        &self,
        number: i64,
        remover: Remover,
        removed_at: OffsetDateTime,
    ) -> Result<SolutionRemoving, RepositoryError> {
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            let poster = remover.poster();
            if let Some(member_id) = poster {
                // Their presses run one after the other, so a second finds the record of the first.
                if !lock_member(&mut transaction, member_id).await? {
                    return Ok(SolutionRemoving::NoMember);
                }
                if problems::removed_by(&mut transaction, PostKind::Solution, number, member_id)
                    .await?
                {
                    return Ok(SolutionRemoving::AlreadyRemoved);
                }
            } else {
                lock_poster_of(&mut transaction, number).await?;
            }
            let solution = lock_to_remove(&mut transaction, number, poster).await?;
            let Some(solution) = solution else {
                return Ok(SolutionRemoving::NoSolution);
            };
            let record = RemovalRecord::new(
                PostKind::Solution,
                number,
                solution.posted_at,
                solution.posted_by,
                solution.hiding.as_ref(),
                remover,
                removed_at,
            );
            let removed = erase(&mut transaction, solution.id, &record).await?;
            transaction.commit().await?;
            Ok(SolutionRemoving::Removed(removed))
        };
        remove.await.map_err(failed("remove the Solution"))
    }

    async fn remove_again(&self, removal: &ListedRemoval) -> Result<bool, RepositoryError> {
        let remove = async {
            let mut transaction = self.pool.begin().await?;
            let number = removal.number;
            if problems::removed(&mut *transaction, PostKind::Solution, number).await? {
                return Ok(false);
            }
            lock_poster_of(&mut transaction, number).await?;
            let Some(solution) = lock_to_remove(&mut transaction, number, None).await? else {
                return Ok(false);
            };
            let record = RemovalRecord::again(
                PostKind::Solution,
                solution.posted_at,
                solution.posted_by,
                solution.hiding.as_ref(),
                removal,
            );
            erase(&mut transaction, solution.id, &record).await?;
            transaction.commit().await?;
            Ok(true)
        };
        remove.await.map_err(failed("remove the Solution again"))
    }

    async fn keep_numbers_taken_through(&self, number: i64) -> Result<(), RepositoryError> {
        let keep = async {
            let mut transaction = self.pool.begin().await?;
            // As for Problems: a post takes its number while it holds a lock this one waits for,
            // so the sequence never moves back over one.
            sqlx::query!("LOCK TABLE solutions IN SHARE MODE")
                .execute(&mut *transaction)
                .await?;
            sqlx::query!(
                "SELECT setval('solutions_number_seq', $1)
                 FROM solutions_number_seq
                 WHERE $1 > CASE WHEN is_called THEN last_value ELSE last_value - 1 END",
                number,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            transaction.commit().await
        };
        keep.await
            .map_err(failed("keep the numbers of Removed Solutions taken"))
    }

    async fn forget_posters_before(
        &self,
        posted_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        problems::forget_posters_before(self.pool, PostKind::Solution, posted_before)
            .await
            .map_err(failed("forget the posters of Removed Solutions"))
    }

    async fn counted_posts(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<CountedPosts, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            counted_posts(&mut connection, member_id, after).await
        };
        read.await
            .map_err(failed("read when the Solutions the caps count were posted"))
    }

    async fn say_it_addresses(
        &self,
        statement: &NewAddressStatement,
        caps: &CapsInForce,
    ) -> Result<Addressing, RepositoryError> {
        let say = async {
            let mut transaction = self.pool.begin().await?;
            // The Member, then the Problem, then the Solution, so that no two writes wait for
            // each other.
            if !lock_member(&mut transaction, statement.said_by).await? {
                return Ok(Addressing::NoMember);
            }
            let Some(problem_id) =
                problems::lock_visible_problem(&mut transaction, statement.problem).await?
            else {
                return Ok(Addressing::NoProblem);
            };
            let Some(solution_id) =
                lock_visible_solution(&mut transaction, statement.solution).await?
            else {
                return Ok(Addressing::NoSolution);
            };
            // Looked for before the cap is judged, since no cap refuses what is never counted.
            let said = sqlx::query!(
                "SELECT said_by, said_at FROM solution_addresses_problem
                 WHERE solution_id = $1 AND problem_id = $2",
                solution_id,
                problem_id,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            if let Some(said) = said {
                return Ok(Addressing::AlreadySaid(AddressStatement {
                    said_by: said.said_by.map(MemberId::new),
                    said_at: said.said_at,
                }));
            }
            let by_the_member =
                logged_after(&mut transaction, statement.said_by, caps.counted_after()).await?;
            // No cap on statements reads what the whole site said.
            let judged = caps.judge(StoredPosts {
                across_the_site: &[],
                by_the_member: &by_the_member,
            });
            if let Err(reached) = judged {
                return Ok(Addressing::CapReached(reached));
            }
            let new = AddressStatement {
                said_by: Some(statement.said_by),
                said_at: statement.said_at,
            };
            insert_statement(&mut transaction, solution_id, problem_id, new).await?;
            sqlx::query!(
                "INSERT INTO address_statements (member_id, said_at) VALUES ($1, $2)",
                statement.said_by.as_uuid(),
                statement.said_at,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(Addressing::Said)
        };
        say.await
            .map_err(failed("store that a Solution addresses a Problem"))
    }

    async fn counted_statements(
        &self,
        member_id: MemberId,
        after: OffsetDateTime,
    ) -> Result<Vec<OffsetDateTime>, RepositoryError> {
        let read = async {
            let mut connection = self.pool.acquire().await?;
            logged_after(&mut connection, member_id, after).await
        };
        read.await
            .map_err(failed("read when a Member's statements were made"))
    }

    async fn withdraw_statement(
        &self,
        member_id: MemberId,
        solution: i64,
        problem: i64,
    ) -> Result<Withdrawal, RepositoryError> {
        let withdraw = async {
            let mut transaction = self.pool.begin().await?;
            if !lock_member(&mut transaction, member_id).await? {
                return Ok(Withdrawal::NoMember);
            }
            // Locking the Solution serialises what is said of it, so two statements withdrawn
            // at once cannot both find the other standing.
            let Some(solution_id) = lock_visible_solution(&mut transaction, solution).await? else {
                return Ok(Withdrawal::NoSolution);
            };
            let said = sqlx::query!(
                r#"SELECT problem_id, said_by, said_at,
                       (SELECT count(*) FROM solution_addresses_problem
                        WHERE solution_id = $1) AS "standing!"
                   FROM solution_addresses_problem
                   WHERE solution_id = $1
                     AND problem_id = (SELECT id FROM problems WHERE number = $2)"#,
                solution_id,
                problem,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(said) = said else {
                return Ok(Withdrawal::Withdrawn);
            };
            let statement = AddressStatement {
                said_by: said.said_by.map(MemberId::new),
                said_at: said.said_at,
            };
            if let Err(refusal) = statement.may_be_withdrawn_by(member_id, said.standing) {
                return Ok(Withdrawal::Refused(refusal));
            }
            sqlx::query!(
                "DELETE FROM solution_addresses_problem WHERE solution_id = $1 AND problem_id = $2",
                solution_id,
                said.problem_id,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(Withdrawal::Withdrawn)
        };
        withdraw
            .await
            .map_err(failed("withdraw that a Solution addresses a Problem"))
    }

    async fn delete_statement(&self, solution: i64, problem: i64) -> Result<bool, RepositoryError> {
        let delete = async {
            let mut transaction = self.pool.begin().await?;
            // Locking the Solution, Hidden or not, makes a Member undoing another statement wait,
            // who may not take the last one and so counts those left.
            let solution_id = sqlx::query_scalar!(
                "SELECT id FROM solutions WHERE number = $1 FOR NO KEY UPDATE",
                solution,
            )
            .fetch_optional(&mut *transaction)
            .await?;
            let Some(solution_id) = solution_id else {
                return Ok(false);
            };
            let deleted = sqlx::query!(
                "DELETE FROM solution_addresses_problem
                 WHERE solution_id = $1
                   AND problem_id = (SELECT id FROM problems WHERE number = $2)",
                solution_id,
                problem,
            )
            .execute(&mut *transaction)
            .await?;
            transaction.commit().await?;
            Ok(deleted.rows_affected() == 1)
        };
        delete
            .await
            .map_err(failed("delete that a Solution addresses a Problem"))
    }

    async fn delete_logged_statements(
        &self,
        said_at_or_before: OffsetDateTime,
    ) -> Result<(), RepositoryError> {
        sqlx::query!(
            "DELETE FROM address_statements WHERE said_at <= $1",
            said_at_or_before,
        )
        .execute(self.pool)
        .await
        .map_err(failed("delete the old log of statements"))?;
        Ok(())
    }
}

/// A stored **Solution**, as the record of its removal needs it.
struct SolutionToErase {
    id: Uuid,
    posted_at: OffsetDateTime,
    posted_by: Option<MemberId>,
    hiding: Option<Hiding>,
}

/// Locks the row of the **Member** who posted the **Solution** numbered `number`, if one did, for
/// a removal that is not theirs. The record names them, so storing it needs their row, which a
/// poster who is leaving holds while they wait for the Solution: whoever removes it takes the two
/// in the same order.
async fn lock_poster_of(transaction: &mut PgConnection, number: i64) -> Result<(), sqlx::Error> {
    let poster = sqlx::query_scalar!("SELECT posted_by FROM solutions WHERE number = $1", number)
        .fetch_optional(&mut *transaction)
        .await?
        .flatten();
    if let Some(poster) = poster {
        // One who left meanwhile is no longer the poster once the Solution is read again.
        lock_member(transaction, MemberId::new(poster)).await?;
    }
    Ok(())
}

/// Locks the **Solution** numbered `number` to be removed, which makes a hide, an edit or a
/// statement wait for the removal, and answers what its record needs. With a `poster`, only
/// theirs.
async fn lock_to_remove(
    transaction: &mut PgConnection,
    number: i64,
    poster: Option<MemberId>,
) -> Result<Option<SolutionToErase>, sqlx::Error> {
    let solution = sqlx::query!(
        "SELECT id, created_at, posted_by, hidden_at, hidden_reason, hidden_note
         FROM solutions
         WHERE number = $1 AND ($2::uuid IS NULL OR posted_by = $2)
         FOR UPDATE",
        number,
        poster.map(|poster| poster.as_uuid()),
    )
    .fetch_optional(transaction)
    .await?;
    let Some(solution) = solution else {
        return Ok(None);
    };
    Ok(Some(SolutionToErase {
        id: solution.id,
        posted_at: solution.created_at,
        posted_by: solution.posted_by.map(MemberId::new),
        hiding: problems::stored_hiding(
            solution.hidden_at,
            solution.hidden_reason,
            solution.hidden_note,
        )?,
    }))
}

/// Stores `record`, then deletes the **Solution** `solution_id` with a real `DELETE`, its
/// **Votes**, every statement that it addresses a **Problem**, its **Reports**, the rows of its
/// **Images** and its links to its **Categories** and **Tags** first, with every Tag no other
/// post carries, by themselves rather than through the references, as a **Problem's** removal does.
/// Answers what went, the keys of the Images included, whose objects the caller deletes once
/// this commits.
async fn erase(
    transaction: &mut PgConnection,
    solution_id: Uuid,
    record: &RemovalRecord,
) -> Result<RemovedSolution, sqlx::Error> {
    // Before the statements: storing it waits for a poster who is removing a Problem, and who may
    // themselves be waiting for a statement deleted here.
    problems::store_removal(transaction, record).await?;
    // Before the statements, the order in which the erasure of a Member locks the two.
    let votes = sqlx::query!(
        "DELETE FROM solution_votes WHERE solution_id = $1",
        solution_id
    )
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    // In the order of their key, as the erasure of a Member locks the ones they made.
    sqlx::query!(
        "SELECT FROM solution_addresses_problem WHERE solution_id = $1
         ORDER BY solution_id, problem_id FOR UPDATE",
        solution_id
    )
    .execute(&mut *transaction)
    .await?;
    let statements = sqlx::query!(
        "DELETE FROM solution_addresses_problem WHERE solution_id = $1",
        solution_id
    )
    .execute(&mut *transaction)
    .await?
    .rows_affected();
    let reports = sqlx::query!("DELETE FROM reports WHERE solution_id = $1", solution_id)
        .execute(&mut *transaction)
        .await?
        .rows_affected();
    let images = sqlx::query_scalar!(
        "DELETE FROM problem_images WHERE solution_id = $1 RETURNING key",
        solution_id
    )
    .fetch_all(&mut *transaction)
    .await?
    .iter()
    .map(|key| {
        // The schema holds only keys of 128 bits in lowercase hex.
        ImageKey::parse(key)
            .ok_or_else(|| sqlx::Error::Decode("an Image's key is no key the site writes".into()))
    })
    .collect::<Result<Vec<_>, _>>()?;
    let carried = filing::lock_tags_on(transaction, solution_id).await?;
    filing::unfile(transaction, solution_id).await?;
    delete_unused_tags(transaction, &carried).await?;
    sqlx::query!("DELETE FROM solutions WHERE id = $1", solution_id)
        .execute(transaction)
        .await?;
    Ok(RemovedSolution {
        votes,
        statements,
        reports,
        images,
    })
}

/// The **Solution** whose **Repository** is `repository`, beside the **Problem** numbered
/// `problem`, or beside none.
async fn existing(
    connection: &mut PgConnection,
    repository: &PublicRepository,
    problem: Option<i64>,
) -> Result<Option<ExistingSolution>, sqlx::Error> {
    let row = sqlx::query!(
        r#"SELECT solutions.number, name, solutions.hidden_at IS NOT NULL AS "hidden!",
               said_by AS "said_by?", said_at AS "said_at?"
           FROM solutions
           LEFT JOIN solution_addresses_problem
               ON solution_id = solutions.id
               AND problem_id = (SELECT id FROM problems WHERE problems.number = $3)
           WHERE host = $1 AND host_repository_id = $2"#,
        repository.host.domain_name(),
        repository.host_repository_id,
        problem,
    )
    .fetch_optional(connection)
    .await?;
    Ok(row.map(|row| ExistingSolution {
        solution: NamedSolution {
            number: row.number,
            name: row.name,
        },
        hidden: row.hidden,
        statement: row.said_at.map(|said_at| AddressStatement {
            said_by: row.said_by.map(MemberId::new),
            said_at,
        }),
    }))
}

/// When each **Solution** posted after `after` was posted, across the site and by the **Member**
/// `member_id`, a **Hidden** one and the record of a **Removed** one included (ADR 0019,
/// ADR 0022).
async fn counted_posts(
    connection: &mut PgConnection,
    member_id: MemberId,
    after: OffsetDateTime,
) -> Result<CountedPosts, sqlx::Error> {
    let posts = sqlx::query!(
        r#"SELECT created_at AS "posted_at!", posted_by FROM solutions WHERE created_at > $1
           UNION ALL
           SELECT posted_at, posted_by FROM removed_posts
           WHERE kind = 'solution' AND posted_at > $1"#,
        after,
    )
    .fetch_all(connection)
    .await?;
    let member_id = member_id.as_uuid();
    Ok(CountedPosts {
        by_the_member: posts
            .iter()
            .filter(|post| post.posted_by == Some(member_id))
            .map(|post| post.posted_at)
            .collect(),
        across_the_site: posts.into_iter().map(|post| post.posted_at).collect(),
    })
}

/// The number of the **Problem** `posted_by` already posted with the text of `problem`, by the
/// check a **Problem's** own post makes.
async fn already_posted(
    connection: &mut PgConnection,
    posted_by: MemberId,
    problem: &Problem,
) -> Result<Option<i64>, sqlx::Error> {
    let (title, description) = (problem.title(), problem.description());
    let earlier = problems::earlier_post(connection, posted_by, title, description, None).await?;
    Ok(earlier.map(|earlier| earlier.number))
}

/// Stores `solution` and answers the number it took, or the **Solution** its **Repository**
/// already is, beside the **Problem** numbered `problem`.
async fn insert_or_find(
    transaction: &mut PgConnection,
    solution: &NewSolution,
    problem: Option<i64>,
) -> Result<Result<i64, ExistingSolution>, sqlx::Error> {
    loop {
        if let Some(number) = insert_solution(transaction, solution).await? {
            return Ok(Ok(number));
        }
        // Read after the insert was refused, so it sees the post that won. It is gone only if it
        // was removed in between, which frees the Repository.
        if let Some(existing) = existing(transaction, &solution.repository, problem).await? {
            return Ok(Err(existing));
        }
    }
}

/// Stores `solution` and answers the number it took, or `None` when its **Repository** is a
/// **Solution** already. Another post of it that is not stored yet is waited for.
async fn insert_solution(
    transaction: &mut PgConnection,
    solution: &NewSolution,
) -> Result<Option<i64>, sqlx::Error> {
    let NewSolution {
        repository,
        content,
        ..
    } = solution;
    let text = &content.text;
    sqlx::query_scalar!(
        "INSERT INTO solutions (id, host, host_repository_id, path, licence, name, description,
                                where_to_use, posted_by, created_at, updated_at)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $10)
         ON CONFLICT (host, host_repository_id) DO NOTHING
         RETURNING number",
        solution.id,
        repository.host.domain_name(),
        repository.host_repository_id,
        repository.path,
        repository.licence,
        text.name(),
        text.description(),
        text.where_to_use().map(WhereToUse::as_str),
        solution.posted_by.as_uuid(),
        solution.posted_at,
    )
    .fetch_optional(transaction)
    .await
}

/// Stores the statement posting `solution` makes: that it addresses the **Problem** `problem_id`,
/// said by its poster as they post it.
async fn insert_posters_statement(
    transaction: &mut PgConnection,
    solution: &NewSolution,
    problem_id: Uuid,
) -> Result<(), sqlx::Error> {
    let statement = AddressStatement {
        said_by: Some(solution.posted_by),
        said_at: solution.posted_at,
    };
    insert_statement(transaction, solution.id, problem_id, statement).await
}

/// Stores `statement`, that the **Solution** `solution_id` addresses the **Problem**
/// `problem_id`.
async fn insert_statement(
    transaction: &mut PgConnection,
    solution_id: Uuid,
    problem_id: Uuid,
    statement: AddressStatement,
) -> Result<(), sqlx::Error> {
    sqlx::query!(
        "INSERT INTO solution_addresses_problem (solution_id, problem_id, said_by, said_at)
         VALUES ($1, $2, $3, $4)",
        solution_id,
        problem_id,
        statement.said_by.map(|member| member.as_uuid()),
        statement.said_at,
    )
    .execute(transaction)
    .await?;
    Ok(())
}

/// When each statement of `member_id` logged after `after` was made: what their cap counts.
async fn logged_after(
    connection: &mut PgConnection,
    member_id: MemberId,
    after: OffsetDateTime,
) -> Result<Vec<OffsetDateTime>, sqlx::Error> {
    sqlx::query_scalar!(
        "SELECT said_at FROM address_statements WHERE member_id = $1 AND said_at > $2",
        member_id.as_uuid(),
        after,
    )
    .fetch_all(connection)
    .await
}
