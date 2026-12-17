# `sandbox`: runs a command in bubblewrap, seeing only the project, a home kept
# for that project, and a read-only allowlist of settings and tools (ADR-0010,
# ADR-0013).
# writeShellApplication puts its tools on PATH and shellchecks it.
{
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
  text = builtins.readFile ./sandbox.sh;
}
