# A file with no expires_at line: the check must not pass on it.
resource "sevalla_api_key" "ci_plan" {
  name = "ci-plan"
}
