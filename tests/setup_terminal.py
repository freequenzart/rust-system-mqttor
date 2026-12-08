import os
import pathlib
import sys
import tempfile
import tomllib
import unittest

import pexpect


EXECUTABLE = str(pathlib.Path(sys.argv.pop(1)).resolve())


class SetupTerminalTest(unittest.TestCase):
    def wizard(self, path, save):
        child = pexpect.spawn(
            EXECUTABLE, ["--config", str(path), "setup"], encoding="utf-8",
            timeout=15, env={**os.environ, "LC_ALL": "C", "LANG": "C"},
        )
        captured = []

        def answer(prompt, value="", confirm=False):
            child.expect_exact(prompt)
            captured.extend([child.before, child.after])
            child.send(value if confirm else value + "\r")

        try:
            answer("Device name")
            answer("Device ID")
            answer("Interval in seconds")
            answer("MQTT broker hostname/IP")
            answer("MQTT port")
            answer("MQTT username")
            answer("Password environment variable")
            answer("MQTT password", "fake-setup-test-password")
            answer("Enable TLS?", "n", confirm=True)
            answer("MQTT topic prefix")
            answer("Enable Home Assistant discovery?", "y", confirm=True)
            answer("Edit advanced discovery and sensor settings?", "n", confirm=True)
            answer("Enable publishing?", "y", confirm=True)
            answer("Save configuration?", "y" if save else "n", confirm=True)
            child.expect(pexpect.EOF)
            captured.append(child.before)
            child.close()
            self.assertEqual(child.exitstatus, 0)
            self.assertNotIn("fake-setup-test-password", "".join(captured))
        finally:
            if child.isalive():
                child.close(force=True)

    def test_save_and_cancel_without_echoing_password(self):
        with tempfile.TemporaryDirectory() as temporary:
            path = pathlib.Path(temporary) / "config.toml"
            self.wizard(path, save=False)
            self.assertFalse(path.exists())
            self.wizard(path, save=True)
            with path.open("rb") as config:
                values = tomllib.load(config)
            self.assertTrue(values["enabled"])
            self.assertEqual(values["mqtt"]["password"], "fake-setup-test-password")
            self.assertEqual(path.stat().st_mode & 0o777, 0o600)


if __name__ == "__main__":
    unittest.main()