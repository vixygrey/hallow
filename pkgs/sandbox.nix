# `sandbox`: runs a command in bubblewrap, seeing only the project, a home kept
# for that project, and a read-only allowlist of settings and tools (the sandbox decision).
# writeShellApplication puts its tools on PATH and shellchecks it.
{
  lib,
  writeShellApplication,
  bubblewrap,
  git,
  coreutils,
  findutils,
  gnugrep,
  util-linux,
}:
writeShellApplication {
  name = "sandbox";
  runtimeInputs = [
    bubblewrap
    git
    coreutils
    findutils
    gnugrep
    util-linux # flock
  ];
  # The file starts with its own shebang, for CachyOS, where ./install places it
  # as it is; writeShellApplication writes its own.
  text = lib.removePrefix "#!/usr/bin/env bash\n" (builtins.readFile ./sandbox.sh);
}
