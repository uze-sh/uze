"""Reading what a traced harness looked for (`contract/configuration.py`)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from contract.configuration import LOOKED_FOR_BEGIN, LOOKED_FOR_END, PROJECT, looked_for


def traced(*lines):
    return "\n".join(["turn", LOOKED_FOR_BEGIN, *lines, LOOKED_FOR_END])


class LookedForTest(unittest.TestCase):
    def test_a_path_is_read_in_every_form_a_call_names_it(self):
        found = looked_for(
            traced(
                f'statx(AT_FDCWD<{PROJECT}>, ".mcp.json", 0) = -1 ENOENT',
                f'openat(7<{PROJECT}/.claude>, "settings.json", O_RDONLY) = 8',
                f'stat("{PROJECT}/.codex/hooks.json", 0x7ffc) = -1 ENOENT',
                'access("opencode.json", F_OK) = -1 ENOENT',
            )
        )
        self.assertEqual(
            found,
            [
                ".claude/settings.json",
                ".codex/hooks.json",
                ".mcp.json",
                "opencode.json",
            ],
        )

    def test_a_directory_is_left_out_for_what_was_asked_of_it(self):
        found = looked_for(
            traced(
                f'stat("{PROJECT}/.agents/skills", 0) = 0',
                f'stat("{PROJECT}/.agents/skills/a/SKILL.md", 0) = 0',
                f'stat("{PROJECT}/.agents", 0) = 0',
            )
        )
        self.assertEqual(found, [".agents/skills/a/SKILL.md"])

    def test_what_only_instructs_and_what_is_elsewhere_is_left_out(self):
        found = looked_for(
            traced(
                f'openat(AT_FDCWD<{PROJECT}>, "/etc/hosts", O_RDONLY) = 3',
                f'openat(AT_FDCWD<{PROJECT}>, "../other", O_RDONLY) = 3',
                f'stat("{PROJECT}/AGENTS.md", 0) = 0',
                f'stat("{PROJECT}/.git/HEAD", 0) = 0',
                f'stat("{PROJECT}/.agents/rules", 0) = 0',
                f'stat("{PROJECT}/.agents/.git/HEAD", 0) = -1 ENOENT',
                'symlink("bin/codex", "/work/home/codex") = 0',
            )
        )
        self.assertEqual(found, [])


if __name__ == "__main__":
    unittest.main()
