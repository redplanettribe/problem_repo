# An expires_at the check cannot read as a literal: it must fail, not skip it.
resource "sevalla_api_key" "ci_plan" {
  name       = "ci-plan"
  expires_at = "2099-01-01T00:00:00Z"
}

resource "sevalla_api_key" "ci_apply" {
  name       = "ci-apply"
  expires_at = local.expiry
}
