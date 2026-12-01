#!/bin/bash
# Builds the refunds example of the README in a new repository at "$1" and makes the change of
# step 3 of the loop, so that `silcrow diff` there shows the review diff.tape screenshots.
set -euo pipefail
dir="$1"
mkdir -p "$dir/docs/decisions" "$dir/src"
cd "$dir"
git init -q -b main --template=
git config user.name Dev
git config user.email dev@example.com
silcrow install --write >/dev/null
cat >docs/decisions/refunds.md <<'EOF'
# Refunds

Refunds send money out of the company, so a large one needs a second pair of eyes, and the money goes back the way it came in.

**§ +second-approval A refund over 500 is paid only after a second person approves it.**

- (+) The person who requested the refund cannot be its approver.

**§ +target A refund goes back to the payment method the customer paid with.**
EOF
# A marker inside this heredoc would be text to Bash, so `$m` writes its comment.
m='// §'
cat >src/refunds.ts <<EOF
const LIMIT = 500;

export function canPay(refund: Refund): boolean {
  $m +second-approval
  if (refund.amount <= LIMIT) {
    return true;
  }
  $m +second-approval.a
  const approvers = refund.approvals.filter((who) => !samePerson(who, refund.requestedBy));
  $m end +second-approval.a
  return approvers.length >= 1;
}

function samePerson(a: string, b: string): boolean {
  return a === b;
}

export function refundTarget(order: { paidWith: string }): string {
  $m +target
  return order.paidWith;
}
EOF
silcrow fix --write >/dev/null
git add -A
git commit -q -m "Refund rules"
git checkout -q -b case
sed -i.bak 's/  return a === b;/  return a.toLowerCase() === b.toLowerCase();/' src/refunds.ts
rm src/refunds.ts.bak
silcrow accept c09206qct.a --write >/dev/null
git commit -q -am "Compare approvers without case"
