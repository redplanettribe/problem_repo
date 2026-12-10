# The AWS side of ADR 0016: GitHub's OIDC identity provider in the dedicated AWS account and the
# two roles CI assumes there with no stored credential, to plan and apply what infra/production/
# manages for login mail. Like the Sevalla CI keys, neither role can create or destroy anything:
# that is a maintainer-local apply with their SSO admin session, as is every apply of this root.

provider "aws" {
  region = local.aws_region
  # The maintainers' other AWS accounts send other projects' mail.
  allowed_account_ids = [var.aws_account_id]
}

locals {
  # What infra/production/ names its AWS resources; change both together.
  aws_region        = "us-east-1"
  mail_domain       = "login.soluciones.redplanettribe.org"
  configuration_set = "problem-repo-login"
  sender_path       = "/problem-repo/"

  oidc_host    = trimprefix(local.oidc_issuer, "https://")
  aws_audience = "sts.amazonaws.com"

  ses_arns = [
    "arn:aws:ses:${local.aws_region}:${var.aws_account_id}:identity/${local.mail_domain}",
    "arn:aws:ses:${local.aws_region}:${var.aws_account_id}:configuration-set/${local.configuration_set}",
  ]
  sender_arn = "arn:aws:iam::${var.aws_account_id}:user${local.sender_path}*"

  # Who may assume each role, one trust statement per key. The subjects are the GCP pool's
  # (main.tf). IAM has no condition key for the token's `event_name`, so each statement pins
  # another claim that tells the trigger apart.
  tf_plan_trust = {
    # A `pull_request_target` job shares the `:pull_request` subject but runs with a fork's
    # input. Its `ref` is the base branch, never a pull request's merge ref, so it is refused.
    PullRequests = {
      "${local.oidc_host}:sub" = "${local.subject_repo}:pull_request"
      "${local.oidc_host}:ref" = "refs/pull/*/merge"
    }
    # The weekly drift check plans infra/production/ too (ADR 0008). A push and a dispatch on
    # main share the subject, so the workflow file is pinned: only scheduled.yml as it is on main.
    ScheduledOnMain = {
      "${local.oidc_host}:sub"              = "${local.subject_repo}:ref:refs/heads/main"
      "${local.oidc_host}:job_workflow_ref" = "${var.github_repository}/.github/workflows/scheduled.yml@refs/heads/main"
    }
  }
  # Only jobs in the `production` environment, which allows only main.
  tf_apply_trust = {
    Production = {
      "${local.oidc_host}:sub" = "${local.subject_repo}:environment:production"
    }
  }

  trust_policies = {
    for role, trust in { tf_plan = local.tf_plan_trust, tf_apply = local.tf_apply_trust } :
    role => jsonencode({
      Version = "2012-10-17"
      Statement = [
        for sid, claims in trust : {
          Sid       = sid
          Effect    = "Allow"
          Principal = { Federated = aws_iam_openid_connect_provider.github.arn }
          Action    = "sts:AssumeRoleWithWebIdentity"
          Condition = {
            StringEquals = { "${local.oidc_host}:aud" = local.aws_audience }
            # Every claim must match; StringLike only for the `*` in the merge ref.
            StringLike = claims
          }
        }
      ]
    })
  }

  # What a plan's refresh reads of infra/production/'s AWS resources, and nothing else in the
  # account.
  read_statements = [
    {
      Sid      = "ReadLoginMail"
      Effect   = "Allow"
      Action   = ["ses:Get*", "ses:List*"]
      Resource = local.ses_arns
    },
    {
      Sid      = "ReadSender"
      Effect   = "Allow"
      Action   = ["iam:Get*", "iam:List*"]
      Resource = local.sender_arn
    },
  ]
}

# One per account. AWS trusts GitHub's certificate through its own root store, so no thumbprint.
resource "aws_iam_openid_connect_provider" "github" {
  url            = local.oidc_issuer
  client_id_list = [local.aws_audience]
}

resource "aws_iam_role" "tf_plan" {
  name               = "tf-plan"
  description        = "Terraform plan from GitHub Actions"
  assume_role_policy = local.trust_policies.tf_plan
}

resource "aws_iam_role" "tf_apply" {
  name               = "tf-apply"
  description        = "Terraform apply from GitHub Actions"
  assume_role_policy = local.trust_policies.tf_apply
}

resource "aws_iam_role_policy" "tf_plan" {
  name = "read-login-mail"
  role = aws_iam_role.tf_plan.name

  policy = jsonencode({
    Version   = "2012-10-17"
    Statement = local.read_statements
  })
}

# Updates only, and only of the identity and the configuration set. No action here creates or
# deletes them, and none touches the sender: a change to its policy or its key could widen the
# one static credential, so it stays a maintainer-local apply.
resource "aws_iam_role_policy" "tf_apply" {
  name = "update-login-mail"
  role = aws_iam_role.tf_apply.name

  policy = jsonencode({
    Version = "2012-10-17"
    Statement = concat(local.read_statements, [
      {
        Sid      = "UpdateLoginMail"
        Effect   = "Allow"
        Action   = ["ses:Put*", "ses:Update*", "ses:Tag*"]
        Resource = local.ses_arns
      },
      # `ses:Put*` and `ses:Update*` reach the identity's sending authorization policies, which
      # could let another account send as it. Terraform manages none.
      {
        Sid      = "NoSendingAuthorization"
        Effect   = "Deny"
        Action   = ["ses:PutIdentityPolicy", "ses:UpdateEmailIdentityPolicy"]
        Resource = "*"
      },
    ])
  })
}
