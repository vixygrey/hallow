# AWS from the terminal. Credentials and profiles stay yours to set up.
{
  config,
  lib,
  pkgs,
  user,
  ...
}:
{
  options.hallow.circles.cloud.enable = lib.mkEnableOption "the cloud circle";

  config = lib.mkIf config.hallow.circles.cloud.enable {
    home-manager.users.${user} = {
      home.packages = with pkgs; [
        awscli2
        aws-cdk-cli
        ssm-session-manager-plugin
        # TUIs for S3 (stu) and ECS (e1s), using the same AWS profiles.
        stu
        e1s
      ];

      # Granted's assume must be sourced to change credentials in your shell;
      # its zsh integration defines the assume function that does that.
      programs.granted.enable = true;
    };
  };
}
