"""Reading what a traced harness looked for (`contract/configuration.py`)."""

import os
import sys
import unittest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

from contract.configuration import (
    LOOKED_FOR_BEGIN,
    LOOKED_FOR_END,
    PROJECT,
    looked_for,
    named,
    says,
    traced,
    unaccounted,
)


def output(*lines):
    return "\n".join(["turn", LOOKED_FOR_BEGIN, *lines, LOOKED_FOR_END])


def looked_for_in(text):
    return looked_for(traced(text))


class LookedForTest(unittest.TestCase):
    def test_a_path_is_read_in_every_form_a_call_names_it(self):
        found = looked_for_in(
            output(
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
        found = looked_for_in(
            output(
                f'stat("{PROJECT}/.agents/skills", 0) = 0',
                f'stat("{PROJECT}/.agents/skills/a/SKILL.md", 0) = 0',
                f'stat("{PROJECT}/.agents", 0) = 0',
            )
        )
        self.assertEqual(found, [".agents/skills/a/SKILL.md"])

    def test_what_only_instructs_and_what_is_elsewhere_is_left_out(self):
        found = looked_for_in(
            output(
                f'openat(AT_FDCWD<{PROJECT}>, "/etc/hosts", O_RDONLY) = 3',
                f'openat(AT_FDCWD<{PROJECT}>, "../other", O_RDONLY) = 3',
                f'stat("{PROJECT}/AGENTS.md", 0) = 0',
                f'stat("{PROJECT}/.git/HEAD", 0) = 0',
                f'stat("{PROJECT}/.agents/rules", 0) = 0',
                f'stat("{PROJECT}/below/.claude/rules", 0) = 0',
                f'stat("{PROJECT}/below/.ignore", 0) = -1 ENOENT',
                f'stat("{PROJECT}/.agents/.git/HEAD", 0) = -1 ENOENT',
                'symlink("bin/codex", "/work/home/codex") = 0',
            )
        )
        self.assertEqual(found, [])

    def test_a_trace_that_does_not_end_is_none(self):
        whole = output(f'stat("{PROJECT}/.mcp.json", 0) = 0')
        self.assertEqual(traced(whole), {".mcp.json"})
        self.assertEqual(traced(whole.removesuffix(LOOKED_FOR_END)), set())


class AccountedForTest(unittest.TestCase):
    def test_every_name_is_looked_for_or_explained_and_never_both(self):
        names = [".mcp.json", ".claude", ".agents/skills"]
        seen = {".mcp.json", ".claude/settings.json", ".agents/skills-old"}
        self.assertEqual(unaccounted(names, seen, {}), [".agents/skills"])
        self.assertEqual(unaccounted(names, seen, {".agents/skills": "why"}), [])
        explained = {".agents/skills": "why", ".mcp.json": "why"}
        self.assertEqual(unaccounted(names, seen, explained), [".mcp.json"])

    def test_what_every_integration_names_is_read(self):
        self.assertEqual(
            named("claude"),
            [".mcp.json", ".claude", ".agents/agents", ".agents/skills"],
        )
        for harness in ("codex", "opencode", "antigravity"):
            self.assertIn(".agents/skills", named(harness))

    def test_a_row_says_its_path_and_who_loads_it(self):
        refusal = "  .mcp.json   Claude Code\n  .codex/a   Codex, OpenCode\n"
        self.assertTrue(says(refusal, ".mcp.json", "Claude Code"))
        self.assertFalse(says(refusal, ".mcp.json", "Codex"))
        self.assertTrue(says(refusal, ".codex/a", "OpenCode"))
        self.assertFalse(says(refusal, ".codex", "Codex"))


if __name__ == "__main__":
    unittest.main()
