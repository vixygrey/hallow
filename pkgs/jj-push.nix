# The estate's `jj push`: scans the commits about to be pushed for secrets, then
# runs `jj git push` (#232). jj never runs git hooks, so this is the push-time
# check. writeShellApplication puts its tools on PATH and shellchecks it.
{
  writeShellApplication,
  jujutsu,
  git,
  gitleaks,
  pre-commit,
}:
writeShellApplication {
  name = "jj-push";
  runtimeInputs = [
    jujutsu
    git
    gitleaks
    pre-commit
  ];
  text = builtins.readFile ./jj-push.sh;
}
