import type { ReactNode } from 'react';

// The landing page's questions, apart from its layout.

// The questions a developer asks in the first minute, answered before they
// have to open the docs. "Not an agent, no API key" is said here and nowhere
// else: repeated in every section it reads as protesting too much.
export const faq: { q: string; a: ReactNode }[] = [
  {
    q: 'Is uze another coding agent?',
    a: (
      <>
        <ul className="mb-4 flex flex-wrap gap-x-6 gap-y-2 font-mono text-[13.5px] text-ink">
          {['Not an agent', 'No model', 'No API key'].map((claim) => (
            <li key={claim} className="flex items-center gap-2">
              <span className="text-success" aria-hidden>
                ✓
              </span>
              {claim}
            </li>
          ))}
        </ul>
        <p>
          Your agents keep the logins and subscriptions they already have. uze installs plugins into
          them and runs them, and you talk to each one exactly as you do today.
        </p>
      </>
    ),
  },
  {
    q: 'Does it send my code anywhere?',
    a: 'Your code goes only where your agents already send it. uze itself fetches the marketplaces you registered, and checks GitHub for a new release. Release builds contain no telemetry.',
  },
  {
    q: 'Why not symlink one skills folder into every agent?',
    a: 'Because they do not read the same formats. Codex has no Markdown agent format, so a subagent becomes TOML there; a skill only you may run is written differently in each agent; hooks run through a different mechanism in each. uze also keeps a receipt for everything it places, which is what lets it remove a plugin cleanly later.',
  },
  {
    q: 'Why not just use Claude Code’s own plugins?',
    a: 'On Claude Code, uze delivers through Claude Code’s own plugin mechanism, so nothing is lost. What you add is the same plugin reaching Codex, OpenCode and Antigravity, and a project that records it, so every teammate gets it too.',
  },
  {
    q: 'Do I need the workspace to use the plugins?',
    a: 'No. Packages and the workspace ship in one binary, and each works without the other. Packages reach the agents you start yourself, in a terminal, an editor or CI.',
  },
  {
    q: 'What does the workspace add to tmux and git worktree?',
    a: 'Each agent gets a tab, a branch and a worktree of its own without you creating any of them. You see its diff a keystroke away, and when the work is ready one key rebases it, runs your checks, and merges it or pushes the branch. An agent can carry on in another harness without losing its place, and work nobody finished is kept and listed in Recent, across every project. Closing the terminal stops nothing.',
  },
  {
    q: 'Can a plugin run code on my machine?',
    a: 'Yes: MCP servers and hooks are commands. Before installing, uze lists every command a plugin can run and asks, and asks again when an update adds one. Plugins are fetched without your Git credentials and never run a repository’s own hooks.',
  },
  {
    q: 'Does it work on Windows?',
    a: (
      <>
        Yes, natively, on Windows 10 22H2 and 11, x64 or Arm: install with{' '}
        <code className="font-mono text-ink">irm https://uze.sh/i | iex</code>. It needs Git for
        Windows, and WSL works with the Linux command too.
      </>
    ),
  },
  {
    q: 'What does it cost?',
    a: 'Nothing. uze is open source under the Apache License 2.0, and it is in beta: commands and file formats may still change before v1.',
  },
];
