# jj push: scan the commits about to be pushed for secrets, then run `jj git push`
# with the same arguments. jj never runs git hooks, so this is the estate's
# push-time check (vixygrey/hallow#232). Any failure stops the push.
set -euo pipefail

root=$(jj root)
cd "$root"

# Everything about to leave: commits reachable from local bookmarks or the
# working copy's parent that no remote has yet. This covers more than one
# --bookmark may push, so a secret anywhere in unpushed work stops the push.
mapfile -t heads < <(
  jj log --no-graph --ignore-working-copy \
    -r 'heads(::(bookmarks() | @-) ~ ::remote_bookmarks())' \
    -T 'commit_id ++ "\n"'
)

if ((${#heads[@]} == 0)); then
  echo "jj push: no unpushed commits to scan"
  exec jj git push "$@"
fi

# gitleaks over those commits, with git's own range syntax: the heads, not
# anything a remote-tracking branch already has. A repository's first push has
# no remote-tracking branches, so this scans all of its history.
echo "jj push: scanning ${#heads[@]} outgoing head(s) for secrets with gitleaks"
if ! gitleaks git --redact --no-banner --log-opts="${heads[*]} --not --remotes"; then
  echo "jj push: gitleaks stopped the push. Remove the secret from the commits above (jj split or jj squash), then push again." >&2
  exit 1
fi

if [[ -f .pre-commit-config.yaml ]]; then
  # pre-commit refuses a config that differs from git's index, which jj keeps
  # at @-, so a config changed in the working copy has to be committed first.
  if grep -qx '.pre-commit-config.yaml' < <(jj diff --name-only -r @); then
    echo "jj push: .pre-commit-config.yaml has uncommitted changes. Commit them (jj commit), then push again." >&2
    exit 1
  fi
  for head in "${heads[@]}"; do
    # The newest commit in this head's history that a remote already has.
    base=$(jj log --no-graph --ignore-working-copy --limit 1 \
      -r "heads(::${head} & ::remote_bookmarks())" -T 'commit_id')
    if [[ -n "$base" ]]; then
      echo "jj push: running pre-push hooks on ${head:0:12}"
      pre-commit run --hook-stage pre-push --from-ref "$base" --to-ref "$head"
    else
      # Nothing of this head is on a remote yet, so there is no range to give
      # the hooks: run them over every file. gitleaks already scanned all of
      # this history above, so its range-based push hook is skipped.
      echo "jj push: first push of ${head:0:12}; running pre-push hooks on every file"
      SKIP=gitleaks-push pre-commit run --hook-stage pre-push --all-files
    fi
  done
fi

exec jj git push "$@"
