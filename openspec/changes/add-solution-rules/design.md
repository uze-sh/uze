## Context

See proposal.md for why, and ADR-063 for the measurements. What main holds: the rules
engine hands over the rules of the checkout it runs in, and a plugin's rules are copied
into a project that declares it and registered in its `.agents/rules.json`.

The proof of concept is on branch `test/dots-poc`, not in main. Its engine takes the
path of a clones record, finds the dots of a checkout, and hands over the dots'
`.agents/rules/` and the folders where its plugins are installed, with nothing copied.
It was measured in the Lab on Claude Code, Codex and OpenCode:
one run per harness, the synthetic provider, a record written by hand. A worker got its
project's rules, the dots' always-on and glob rules and its plugin's glob rule, and
nothing of the dots' `AGENTS.md`, skills or agents, nor of a plugin only the person
had installed. The maestro got its own rules and the dots' plugin's. The product's
own contract in the Lab is a task here.

## Goals / Non-Goals

**Goals:** one place each rule is kept, the dots or the installed plugin; the same
rules whether or not UZE launched the harness.

**Non-Goals:** removing the copies (`retire-agents-yaml`).

## Settled decisions

### D1. The rules are read from the Store

```json
"acme": {
  "path": "/home/me/.uze/dots/acme",
  "read": "sha256:5d41…",
  "projects": { "back": "/home/me/src/back" },
  "rules": { "web@acme": "/home/me/.uze/sources/plugins/acme/web/rules" }
}
```

`rules` holds the plugins `dots.yaml` declares, this machine has installed and that
ship rules. Whatever installs, updates or removes a plugin, and whatever refreshes the
entry, writes it. So an update of the plugin is an update of its rules, there is no copy to
compare, and nothing drifts.

A linked marketplace's plugin is in the Store like any other, as the link leaves it.

*Alternatives:* copies registered in the dots, which an earlier round measured: reviewed
in the team's repository, and one more thing to keep in step with the installed plugin.
Copies in every project: the file this work removes. Machine-wide delivery of a dots'
plugins: one team's conventions would govern every project. Composing them into the launch: an agent started
by hand would get none, and a glob rule needs the moment of the touch.

*Cost:* a change to a plugin's rule is reviewed where the plugin is written, and not in
the dots.

### D2. The engine, from `test/dots-poc`, with less in it

- It looks for the repository's main clone among `projects`, or for its own directory
  as a dots' `path`, and reads that dots' `rules`. In a checkout of no dots it reads
  `personal` (D5).
- A record that puts one clone in two dots adds nothing: one clone belongs to one
  (`add-dots`, D4). `status` names both and advises no `uze add`, which would not help.
- It knows a dots from the record alone. One put in `~/.uze/dots` by hand is unknown to it
  until a `uze` command, or a launch of UZE's, runs there and records it. Looking in that
  directory would be a second answer to what this machine has, at every tool call.
- Whether a clone is a recorded one is the file system's answer (`-ef`), not a comparison of
  bytes: on macOS one path may be spelled in two cases.
- It hands over the checkout's own rules first, then the dots', then the plugins',
  each by absolute path. In the dots' own directory the first two are the same files,
  handed over once.
- It reads a glob against the checkout the agent works in, whoever wrote the rule.
- A record that is missing, does not parse or has a shape it does not know means the
  checkout's own rules alone. It never stops a tool call.

### D3. A dots' own rules are for all of it, its instructions for the maestro

Decided by the operator. A team's small convention should not need a plugin to reach its
projects. So `.agents/rules/*.md` of the dots applies to the maestro and in every project,
and what is only for the maestro goes in `AGENTS.md`, a skill or an agent there, none of which
reaches a project.

Only the files directly in that folder. The dots' `rules.json` is read for whoever works
in the dots, as any repository's, and adds nothing to the projects: a folder it registers
belongs to another tool, and the plugins are already in the record.

Every rule that applies is handed over, and none replaces another. A project that disagrees
with a team's rule says so in its own, and the agent reads both, the project's first.

*Cost:* a pull of the dots changes what every agent of its projects is told. It is the
team's repository, reviewed as one.

### D4. Antigravity asks the same engine, through two hooks of the launch

Antigravity reads a project's `.agents/rules` itself, but attaches no glob rule to anything
since 1.4.7 (google-antigravity/antigravity-cli#1349), and reads nothing a post-tool hook
answers. So the engine is asked in two steps, by hooks in the `.agents/hooks.json` of the
directory UZE already adds to a launch:

1. `PostToolUse` translates the payload, asks the engine and keeps the answer in a file;
2. `PreInvocation`, which runs before the next model call, hands it over as
   `injectSteps[].systemMessage`.

| Rule | Whose | How it arrives |
| --- | --- | --- |
| always-on, on-demand | the project's | the harness reads it, as today |
| always-on, on-demand | the dots' and its plugins' | real files in the launch's directory, written again at each launch. A symbolic link did not arrive |
| glob | all three, the project's included | the two hooks |

- The engine is asked only about the tool call, so it repeats none of the files.
- The notes of `antigravity/agent_context.rs` have a `PreInvocation` hook in the same file,
  which that module writes or removes whole. One writer composes both, and the file stays when
  there are no notes.
- What is kept is kept per conversation, and taken whole before it is printed, so two
  conversations never mix and a call never prints half of it.
- Nothing is installed for the machine and nothing is written in a repository.

*Measured* in the Lab on Linux, headless and signed in, three runs alike (`test/dots-poc`,
world `worker-engine`): at the model call right after the write, a worker got the
dots' glob rule, its plugin's and its own project's, nothing of the person's and nothing
of the maestro's. Without the two hooks it got none of the three. The always-on and on-demand
rules arrived from the files, in `systemInstruction`.

*Limits, said in `status`:* hooks run only while signed in, and a launch has its directory
only then, so signed out an agent gets its project's always-on and on-demand rules and
nothing else; and only a launch UZE makes has them, so one started by hand gets neither these
nor the dots' files.

*Measured in the product* (`conformance/contract/dots.py`, 2027-01-01, Linux, one run
each, signed in, in the terminal interface, a dots `uze dots add` brought): Claude Code 2.1.358, Codex
0.180.0, OpenCode 2.7.0 and Antigravity 1.6.7 each gave a worker its project's, its dots' and
the plugin's glob rules once, at the model call after the write, and the always-on ones in the
first request, in the next process of the same conversation too. Antigravity's launch had the
workspace's instructions and both hooks at once.

Two writes in one answer, both done before the model is called again, give it both rules in
that call, once each (`conformance/harnesses/antigravity/scenarios.py`).

*Not measured with the harness:* a compaction, which the offline Lab cannot ask Antigravity
for, and Windows.

*When the vendor fixes it,* a project's glob rule would arrive twice. The Lab contract sees
that, and the engine is then told to leave the project's own glob rules to the harness. The
dots' and the plugins' still need it.

*Alternatives:* reporting glob rules as not applied there, which was the plan until this was
measured; giving them as always-on files, which puts every rule in every request.

### D5. The person's own plugins bring rules outside a dots, and only there

Decided by the operator. The rules of the plugins the person installed with `uze add` apply
in every checkout of no dots, and never inside one, where the team's are the same for
everybody. A plugin the person installed and the dots also declares applies there as the
dots'. Running `uze add` from inside a project nobody declared does not limit the plugin
to it: it is installed for the machine, and nothing in that project would say otherwise.

Who asked is kept per installed package: `person` when `uze add` named it, and the
dots that declare it. Nothing keeps that today. The clones record gains `personal`,
with the rule folders of the person's own, in the shape a dots' `rules` has.

A package from before the record has nobody on record and is not the person's, and neither is
one that only an `agents.yaml` declared. Its rules reach that project as its copies, which go on
being written until `retire-agents-yaml`, and no other. `status` says so and names `uze add`.

There is no folder of UZE's for handwritten personal rules: each harness has its own file for
what a person always wants said.

The engine of branch `test/dots-poc` was measured with `personal` in a record written by hand,
one run each on Claude Code, Codex and OpenCode: an agent in a repository of no dots got
the personal plugin's rule and nothing of the dots, and neither a worker nor the maestro
got the personal one.

*Alternative:* outside a dots a plugin's rules reach nobody, and whoever wants them makes
a dots of one project. It asks for a shared repository to hold one person's taste.

## Decisions marked for review

- **R1. A copy the project still has wins over the Store's.** Until `retire-agents-yaml`
  a project may hold a registered copy of the same plugin's rules. It is the
  project's own file, people without UZE read it, and it is handed over once, without the
  Store's beside it. `status` names it, and deleting the copy hands over to the Store's.

## Decisions taken while implementing

- **The record keeps its version.** `rules` in a dots' entry and `personal` are
  additions to `state/clones.json` that a reader of version 1 ignores. Every change of
  the record writes both from what the Store holds, and so does whatever publishes the
  machine's packages again. A dots' `rules` follow the `dots.yaml` the record is in step
  with: while the file on disk is another, what is held stays, so one half written loses no rule.
- **Who asked is one fact on the package's own registration,** that a person did. Which
  dots declare it is read from their files, so it is not kept a second time. It arrives
  with the package's bytes and is written in the save that registers them, so an install that
  failed to reach every harness but left the package counts, and an update carries it. `uze remove` in a project leaves it; taking the package off the machine
  drops it.
- **A value the engine cannot read makes the whole record say nothing.** Reading the rest
  would hand over part of a level, and nobody could tell which.
- **The clones file is the engine's last argument,** after the optional workspace variable,
  which is an empty word where there is none. An update writes the engine and each harness's
  entry at different moments, and one harness's setup can fail: each reads the words it knows
  where they were.
- **`jq` 1.6 is the floor,** for the option that hands it the record. `doctor` asks the version,
  since an older one makes the engine say nothing.
- **Where a plugin's rules apply is one fact of the plugin,** said on a line of its own. They
  were listed among what each harness does not receive, which told a person once per harness
  to run the command they had run.
- **A path the engine refuses is never recorded.** One with a control character would make
  the whole record say nothing, so the record refuses it when it is written and when it is read.
- **The engine starts no process it did not before.** `jq` reads the record in the call
  that reads the payload, and Git is asked for the clone in the call that finds the checkout.
  A launch asks Git only on a machine that has a dots.
- **A launch asks only for a harness that takes rules with it.** The workspace passes what
  the application gathers, and neither names the harness.
- **Antigravity's answers wait in a directory per conversation,** each written aside and moved
  in, and the directory is moved away whole before it is printed. A conversation is named by
  the identifier the harness gives, and one with any other character than letters, digits,
  `-` and `_` is not served. The engine runs in the checkout the launch was for, not in what
  the payload names.
- **`uze agent rules check` lists what comes from outside the checkout** apart from the
  project's own, and a file there that is no rule does not fail the check: it is its
  author's to fix.
- **The Lab's dots is brought by `uze dots add`,** from repositories Git's own HTTP backend
  serves inside the container: UZE acquires from a remote and reads no person's Git configuration
  to do it. The record, the clone and the plugin are what that command left. The person's
  agreement to what the dots carries is the one thing the scene writes: UZE takes it from a
  person alone, and a container that can gain no privilege is never one. That it is asked is
  proved by `tests/acceptance/dots.rs`.
- **A plugin added inside a dots is the dots', not the person's.** `uze add` there
  declares it for a team, so its rules stop at that dots unless the person also adds it
  elsewhere. Adding or removing one brings the record in step at once: an agent already
  running asks at its next tool call, and no launch comes between.
- **What is left out is said where it is missing, and only there.** `status` names each plugin
  whose rules do not reach the checkout it runs in, with the command where there is one. A project
  that holds the plugin's copies misses nothing and is told nothing. `doctor` speaks for the
  machine: it names a harness nothing from outside reaches, and only once there is a rule to miss.
- **A harness that takes part of the rules with its launch is never reported as having them all
  while the launch can bring none.** `status` says "only in part" and the workspace's overview
  points there. That holds for a project's own glob rule too, which needs the same hooks.

## Open requirements

None may be reported as working before its task is done.

- **Antigravity after a compaction**, which nobody could measure offline.
- **Windows.** The engine is a POSIX script and does not run there.
- **Real models.** A rule of a dots reaching a worker was measured in the Lab, never
  with a real model, and only on Linux.

## Diagrams

`core-components.mmd` gains the record the engine reads.

## Candidate ADRs

None beyond ADR-063.

## Order

After `add-dots`, and after `project-rules` is archived, whose requirement on each harness's
route is modified here. `plugin-rules` was archived by `remove-agents-lock` 1.1, with its task
5.2 replaced by the journey here. Its promise that a project that declares nothing receives no
rule of a plugin is what D5 changes, in the `plugin-rules` delta here, which starts from the text
`remove-agents-lock` leaves and is archived after it. Two tasks
of `project-rules` are open and go elsewhere before it is archived: its journey, 6.5, to
`add-product-journeys`, and the upstream request, 8.4, to `prove-plugin-delivery`.

## Risks / Trade-offs

- [A harness reads a record half written] → it is replaced atomically, and one that does
  not parse means the checkout's own rules.
- [A plugin is removed while a session runs] → its folder is gone, the engine hands over
  what is left, and the next refresh takes the entry out.
- [Every plugin a person installed starts to bring its rules to their lone projects] → it is
  what `uze add` already promised for its other capabilities, and `status` lists them.
- [Two places to look while `agents.yaml` lives] → R1, for two deliveries.

## Migration Plan

Additive. A project in no dots sees no difference.

## Open Questions

None that block the work.
