import unittest
from src.platform import is_wayland

class PlatformTest(unittest.TestCase):
    def test_wayland(self):
        self.assertTrue(is_wayland({'WAYLAND_DISPLAY': 'wayland-0'}))
        self.assertTrue(is_wayland({'XDG_SESSION_TYPE': 'wayland'}))
        self.assertFalse(is_wayland({'XDG_SESSION_TYPE': 'x11'}))

if __name__ == '__main__':
    unittest.main()
