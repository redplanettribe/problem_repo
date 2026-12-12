//! A handwritten in-memory fake of the port, for the use cases' unit tests.

use std::cell::{Cell, RefCell};
use std::collections::BTreeMap;

use super::ports::{ProblemRepository, ProblemState};
use crate::members::application::RepositoryError;
use crate::problems::Hiding;

/// The state of each **Problem**, by number, kept in memory. It can be told to fail.
#[derive(Default)]
pub struct InMemoryProblems {
    states: RefCell<BTreeMap<i64, ProblemState>>,
    failing: Cell<bool>,
}

impl InMemoryProblems {
    /// Keeps a **Problem** numbered `number` in `state`.
    pub fn with_problem(self, number: i64, state: ProblemState) -> Self {
        self.states.borrow_mut().insert(number, state);
        self
    }

    /// Makes every later call fail.
    pub fn fail(&self) {
        self.failing.set(true);
    }

    /// Every **Problem's** number and state, in order of number.
    pub fn states(&self) -> Vec<(i64, ProblemState)> {
        self.states
            .borrow()
            .iter()
            .map(|(number, state)| (*number, state.clone()))
            .collect()
    }

    fn check(&self) -> Result<(), RepositoryError> {
        if self.failing.get() {
            Err(RepositoryError)
        } else {
            Ok(())
        }
    }

    fn set(&self, number: i64, state: ProblemState) {
        if let Some(stored) = self.states.borrow_mut().get_mut(&number) {
            *stored = state;
        }
    }
}

impl ProblemRepository for InMemoryProblems {
    async fn state(&self, number: i64) -> Result<Option<ProblemState>, RepositoryError> {
        self.check()?;
        Ok(self.states.borrow().get(&number).cloned())
    }

    async fn hide(&self, number: i64, hiding: &Hiding) -> Result<(), RepositoryError> {
        self.check()?;
        self.set(number, ProblemState::Hidden(hiding.clone()));
        Ok(())
    }

    async fn unhide(&self, number: i64) -> Result<(), RepositoryError> {
        self.check()?;
        self.set(number, ProblemState::Shown);
        Ok(())
    }
}
