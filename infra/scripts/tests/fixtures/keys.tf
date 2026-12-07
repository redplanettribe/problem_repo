# Three keys as infra/access/main.tf writes them; the tests pick `now` around their dates.
resource "sevalla_api_key" "ci_plan" {
  name       = "ci-plan"
  expires_at = "2027-03-01T00:00:00Z"
}

resource "sevalla_api_key" "ci_apply" {
  name       = "ci-apply"
  expires_at = "2027-06-01T12:00:00Z"
}

resource "sevalla_api_key" "ci_deploy" {
  name       = "ci-deploy"
  expires_at = "2028-02-29T00:00:00Z"
}
