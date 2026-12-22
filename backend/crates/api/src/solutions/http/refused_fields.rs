//! Why what was typed or ticked in a form of a **Solution** was refused, posting one or editing it,
//! and the way back to that form with it.

use axum::response::Response;
use domain::problems::TagCapReached;
use domain::solutions::application::SolutionFormError;

use super::outcome_codes::SolutionFieldsCode;
use super::requests::TypedSolution;
use super::typed_in_query::with_what_was_typed;
use crate::http::redirect::{OutcomeCode, bare_code, see_other, with_code, with_parameter};
use crate::problems::{TagsCode, tag_in_query, tag_wait_in_query};

/// The code of the rule or the cap that refused the fields, and what travels beside it: the first
/// **Tag** to change, or the hours until the new Tags fit.
pub struct RefusedFields {
    code: SolutionFieldsCode,
    parameter: Option<String>,
}

impl RefusedFields {
    /// Back to `form`, the address of a page, told the code as `in_set` places it in that page's
    /// set, with what was `typed`.
    pub fn sent_back<C: OutcomeCode>(
        self,
        form: &str,
        in_set: impl FnOnce(SolutionFieldsCode) -> C,
        typed: &TypedSolution,
    ) -> Response {
        let refused = with_parameter(with_code(form, in_set(self.code)), self.parameter);
        see_other(with_what_was_typed(refused, typed))
    }

    /// The code with what travels beside it, as a string, for the form that starts from a
    /// **Repository**, whose page has no set yet (spec #388).
    pub fn in_a_string(self) -> String {
        with_parameter(bare_code(self.code), self.parameter)
    }
}

impl From<&SolutionFormError> for RefusedFields {
    fn from(error: &SolutionFormError) -> Self {
        let (code, parameter) = match error {
            SolutionFormError::Text(error) => (SolutionFieldsCode::Text((*error).into()), None),
            SolutionFormError::Categories(error) => {
                (SolutionFieldsCode::Categories((*error).into()), None)
            }
            SolutionFormError::Tags(error) => {
                (SolutionFieldsCode::Tags(error.into()), tag_in_query(error))
            }
        };
        Self { code, parameter }
    }
}

impl From<TagCapReached> for RefusedFields {
    fn from(reached: TagCapReached) -> Self {
        Self {
            code: SolutionFieldsCode::Tags(TagsCode::NewTagCap),
            parameter: Some(tag_wait_in_query(reached)),
        }
    }
}
