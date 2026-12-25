import os

def is_wayland(env=None):
    env = env if env is not None else os.environ
    return bool(env.get('WAYLAND_DISPLAY')) or env.get('XDG_SESSION_TYPE') == 'wayland'
