# Regenerates docs/assets/diff.png, the review `silcrow diff` prints through delta for the
# refunds change of the README. Run from the repository root, with `silcrow` and `delta` on
# PATH: vhs docs/assets/diff.tape. HOME points at an empty folder so no delta config applies.

Output "/tmp/silcrow-diff.gif"
Require silcrow
Require delta

Set Shell bash
Set FontSize 14
Set Width 1800
Set Height 480
Set Padding 16
Set TypingSpeed 0

Hide
Type "export DELTA_PAGER=cat HOME=$(mktemp -d) PS1='$ '" Enter
Type "repo=$(mktemp -d) && bash docs/assets/diff.sh $repo && cd $repo && clear" Enter
Sleep 3s
Type "PS1=''; clear; silcrow diff; tput civis" Enter
Sleep 4s
Show
Screenshot "docs/assets/diff.png"
Sleep 1s
