#!/bin/sh
# Starts Blood Type with its resources. Installed as `bloodtype` by scripts/install-linux.sh, which
# fills in the paths: the program itself looks for `resources` in the folder it was started from.
bin='@LIB_DIR@/bloodtype'
resources='@RESOURCES_DIR@'

# A wgpu-native that was built with the program, for systems without their own.
if [ -e '@LIB_DIR@/libwgpu_native.so' ]; then
  export LD_LIBRARY_PATH='@LIB_DIR@'"${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi

case "${1-}" in
  ''|--snap|--scene|--appearance|--theme|--look) exec "$bin" --resources "$resources" "$@" ;;
  *) exec "$bin" "$@" ;;  # a command for the running Blood Type, or its own --resources
esac
