# Blood Type recipes for `just`, and for `ujust` on Universal Blue images (docs/linux.md).
#
#   just --justfile packaging/linux/ujust/bloodtype.just install-bloodtype
#
# Keep this file in its checkout: the recipes run the installer beside it.

[private]
bloodtype_installer := source_directory() / "../../../scripts/install-linux.sh"

# Install or update Blood Type in ~/.local (options as scripts/install-linux.sh)
[group('bloodtype')]
[no-cd]
[positional-arguments]
install-bloodtype *ARGS:
    @{{ quote(bloodtype_installer) }} "$@"

# Remove Blood Type; settings and data stay
[group('bloodtype')]
[no-cd]
[positional-arguments]
uninstall-bloodtype *ARGS:
    @{{ quote(bloodtype_installer) }} --uninstall "$@"

# Show the service, the launcher and which helper programs are there
[group('bloodtype')]
[no-cd]
[positional-arguments]
status-bloodtype *ARGS:
    @{{ quote(bloodtype_installer) }} --status "$@"
