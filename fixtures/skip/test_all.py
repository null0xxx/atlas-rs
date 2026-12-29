import unittest
class Check(unittest.TestCase):
    @unittest.skip("not supported here")
    def test_skip(self):
        self.fail()
