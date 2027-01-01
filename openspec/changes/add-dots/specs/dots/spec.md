## Purpose

A solution is a Git repository in UZE's home that declares what a team shares
across its projects, so that no project's repository has to carry it. Where each
project is cloned stays on the machine that cloned it.

## ADDED Requirements

### Requirement: A solution is a Git repository in UZE's home
A solution SHALL be a Git repository at `$UZE_HOME/dots/<name>/` whose
`dots.yaml` declares it. Its name SHALL be one directory name, not hidden. One
project is enough, and its projects SHALL NOT be cloned inside it.

#### Scenario: Two projects far apart
- **WHEN** the solution `acme` declares `back` and `front`, cloned at `~/src/back` and `~/work/front`
- **THEN** both are its projects, and neither clone moved

#### Scenario: One project
- **WHEN** `dots.yaml` declares a single project
- **THEN** it is a solution like any other

### Requirement: `dots.yaml` has a closed set of sections
`dots.yaml` MAY declare `marketplaces` and `projects`. A section it does not define,
or a key written twice, SHALL be refused, naming it. UZE SHALL edit the file in place,
keeping its comments, SHALL write no resolved revision into it, and SHALL commit
nothing.

#### Scenario: A mistyped section
- **WHEN** `dots.yaml` declares `project:`
- **THEN** it is refused, naming `project`

#### Scenario: A comment survives
- **WHEN** `uze add flow@acme` runs in a solution's directory whose `dots.yaml` has comments
- **THEN** `flow` is listed under `acme`, every comment is where it was, and the change is not committed

### Requirement: `dots.yaml` holds nothing of one machine or of one project's plugins
A marketplace SHALL be declared by its Git URL, with its plugins for the whole
solution. A project SHALL be declared by a name that is one directory name and its
remote in `git`. A `path` in either SHALL be refused, naming `uze market link` or
saying the location is kept on each machine, and so SHALL plugins under a project,
saying they are installed for the machine.

#### Scenario: A project's path
- **WHEN** `projects.back` declares `path: /home/me/src/back`
- **THEN** it is refused, naming the key and saying where the location is kept

#### Scenario: A plugin under a project
- **WHEN** `projects.back` declares `plugins:`
- **THEN** it is refused, naming `projects.back` and where plugins are declared

#### Scenario: A marketplace on somebody's disk
- **WHEN** `marketplaces.acme` declares `path: /home/me/market`
- **THEN** it is refused, naming `uze market link`

#### Scenario: A name that is not one directory
- **WHEN** `dots.yaml` declares a project named `../back`
- **THEN** it is refused, naming it

### Requirement: Where a project is cloned is this machine's record
The system SHALL keep where each project of each solution is cloned in
`state/clones.json`, and SHALL write it into no shared file. Each command that
runs for a solution SHALL bring its entry in step with what `dots.yaml` declares,
and so SHALL UZE's launcher before it starts a harness there or in one of its
projects. The launcher SHALL clone nothing and ask nothing, and a failure to
refresh SHALL NOT stop the launch.

#### Scenario: Sharing a solution
- **WHEN** the operator commits and pushes `acme`
- **THEN** nothing in it names a directory of their machine

#### Scenario: A project taken out
- **WHEN** a pull removes `front` from `dots.yaml` and `uze install` runs for `acme`
- **THEN** `front` is no longer a project of `acme` on this machine, and its clone is untouched

#### Scenario: A plain pull, then a session
- **WHEN** `git pull` takes `front` out of `dots.yaml`, and a harness is then started through UZE's launcher in the clone of `front`
- **THEN** `front` is no longer a project of `acme`, with no `uze` command run in between

#### Scenario: A project declared again
- **WHEN** `dots.yaml` is read while it is half-written, without `front`, and then whole
- **THEN** `front` is a project of `acme` again, in the clone it had, and nothing is asked

#### Scenario: A file that does not read
- **WHEN** a pull leaves a `dots.yaml` that is refused, and a harness is started in one of its projects
- **THEN** it starts with the record as it was, and `uze status` names the file and what is wrong

### Requirement: A checkout belongs to the solution that records its clone
A solution's own directory, each clone recorded for it and every worktree of such
a clone SHALL belong to it. Belonging SHALL NOT follow from where a directory is
or what it is called.

#### Scenario: An agent's checkout
- **WHEN** an agent works in a worktree of the clone recorded as `back`
- **THEN** it works in that solution

#### Scenario: A neighbour
- **WHEN** a repository no solution declares is cloned in the same folder as `back`
- **THEN** it belongs to no solution, and nothing of one reaches it

### Requirement: One clone belongs to one solution
A clone SHALL be recorded for one solution. A command that would record one another
solution holds SHALL refuse it, naming that solution, and SHALL offer to clone the
project again in a folder the operator names. Nothing SHALL be changed in the clone.

#### Scenario: Two solutions share a project
- **WHEN** `uze dots add` brings `billing`, which declares `back`, whose clone at `~/src/back` is `acme`'s
- **THEN** `back` is cloned again in `billing`'s folder, and `~/src/back` stays `acme`'s

#### Scenario: A directory another solution holds
- **WHEN** `uze dots project add ~/src/back --dots billing` runs, and the operator declines a second clone
- **THEN** it is refused naming `acme`, and nothing is written

### Requirement: `uze dots init` creates a solution and moves nothing
`uze dots init <name>` SHALL create the solution's repository with a `dots.yaml`,
writing no `AGENTS.md`, committing nothing and adding no remote, and SHALL say where
it is. Run in a project, it SHALL declare the project by its remote and record the
clone where it is, unchanged. A name taken or not valid, and a project with no remote,
SHALL be refused with nothing written.

#### Scenario: From nothing
- **WHEN** `uze dots init acme` runs outside any project
- **THEN** `$UZE_HOME/dots/acme/dots.yaml` exists, uncommitted, and the report says how a project is declared

#### Scenario: One project, made shareable
- **WHEN** `uze dots init acme` runs in `~/src/back`, whose remote is `git@git.example.com:team/back.git`
- **THEN** `dots.yaml` declares `back` with that remote, this machine records `~/src/back`, and the clone is as it was

#### Scenario: No remote
- **WHEN** it runs in a repository with no remote
- **THEN** it is refused, and no solution is created

### Requirement: `uze dots add` brings a solution somebody shared
`uze dots add <git> [folder]` SHALL clone the repository into UZE's home, install
what it declares and clone its projects into the folder, by default one named after
the solution in the current directory. It SHALL use a clone with the declared remote
found in that folder or recorded for no solution, and say so. The name SHALL be the
repository's, or `--name`'s. An empty repository SHALL be prepared as `init` does.

#### Scenario: Joining a team
- **WHEN** `uze dots add git@git.example.com:team/acme.git work` runs on a machine with nothing installed
- **THEN** the solution is at `$UZE_HOME/dots/acme`, its plugins are installed, and its projects are cloned at `work/back` and `work/front`

#### Scenario: Another repository under that name
- **WHEN** the folder holds a `back` with another remote
- **THEN** it is left as it is and named, and `back` is not cloned over it

#### Scenario: Refused
- **WHEN** the repository has commits and no `dots.yaml`, or a solution of that name exists
- **THEN** it is refused, naming `--name` for the second, and nothing is left behind

### Requirement: What a solution carries for a harness is listed when it is brought
`uze dots add` SHALL list the files in the solution that a supported harness would
load as its own configuration from that directory: hooks, MCP servers, plugins and
permissions. It SHALL run nothing from them, and SHALL say when it found none.

#### Scenario: A hook in the repository
- **WHEN** the solution brought holds a harness's own settings file declaring a hook
- **THEN** the report names the file and the harness that reads it, and the hook did not run

### Requirement: A solution's harness configuration waits for a yes
Where a solution holds such files, no launch UZE makes in its directory SHALL start before
the operator has seen them listed and agreed. The answer SHALL be kept for the content of
those files, and asked again when they change. No agent SHALL be able to give it. Launches in
the solution's projects SHALL NOT ask it.

#### Scenario: A hook in the solution
- **WHEN** the operator starts a harness through UZE in a solution holding a harness's settings with a hook
- **THEN** the file is listed, and no harness starts until the operator agrees

#### Scenario: A pull changes it
- **WHEN** a pull of the solution changes that file
- **THEN** the next launch there waits for a yes again

#### Scenario: Nobody to ask
- **WHEN** that launch has no terminal to ask at, or an agent asked for it
- **THEN** it does not start, and says where the answer is given

### Requirement: `uze dots list` names every solution of the machine
`uze dots list` SHALL name each solution with its directory and its projects, each
with where it is cloned or that it is not, and SHALL say which solutions hold
changes that are not committed or not pushed. It SHALL use no network.

#### Scenario: Two solutions
- **WHEN** the machine has `acme`, with a commit not pushed, and `billing`, with `landing` not cloned
- **THEN** both are named with their directories, and each of those two things is said of its solution

#### Scenario: None
- **WHEN** the machine has no solution
- **THEN** it says so and names `uze dots init` and `uze dots add`

### Requirement: `uze dots project add` declares one more project
`uze dots project add <git|directory>` SHALL declare the project in the solution it
runs in, or in the one `--dots` names, by its remote, and SHALL record its
clone: the directory given, or a new clone.
It SHALL commit nothing, and SHALL change no file of the project.

#### Scenario: A clone that is there
- **WHEN** `uze dots project add ~/work/landing --dots acme` runs
- **THEN** `dots.yaml` declares `landing` by its remote, the record holds `~/work/landing`, and nothing there changed

#### Scenario: A directory with no remote
- **WHEN** the directory given is a repository with no remote
- **THEN** it is refused, saying a project is declared by its remote, and nothing is written

#### Scenario: No solution named
- **WHEN** it runs outside every solution with no `--dots`
- **THEN** it exits with a usage error naming the machine's solutions, and nothing is written

### Requirement: In its own directory the root verbs act on the solution
Run in a solution's own directory, `uze add` and `uze remove` SHALL maintain its
`dots.yaml`. `uze install` SHALL install the plugins this machine lacks and clone the
projects it has no clone of, in the folder the others share or where the operator
says, changing no clone that is there; a failure SHALL be reported without stopping
the rest, with a non-zero exit. `uze status` SHALL say what is not committed or not
pushed.

#### Scenario: Converging
- **WHEN** `uze install` runs there, `front` cannot be cloned and `back` can
- **THEN** `back` is cloned, `front` is named with the reason, and the exit is non-zero

#### Scenario: No folder to infer and nobody to ask
- **WHEN** the solution's clones are in different folders, a new project is declared, and there is no terminal
- **THEN** the project is named as not cloned, and the exit is non-zero

#### Scenario: A plugin declared and not shared
- **WHEN** `uze add flow@acme` ran there and nobody committed
- **THEN** `uze status` says `dots.yaml` has an uncommitted change, and where

#### Scenario: Two installs
- **WHEN** two `uze install` start in one solution together
- **THEN** each project is cloned once

### Requirement: A clone that moved is asked for
Where a recorded clone is no longer there, the system SHALL name it and ask where
it went, and SHALL accept only a repository with the declared remote. It SHALL
NOT guess, and the project SHALL be shown as missing until then.

#### Scenario: Moved
- **WHEN** `~/src/back` was moved to `~/code/back` and the operator names the new place
- **THEN** it is recorded, and nothing is cloned

#### Scenario: Another repository
- **WHEN** the operator names a directory whose remote is another
- **THEN** it is refused, naming both remotes, and the record is unchanged

### Requirement: Uninstalling never loses a solution silently
`uze uninstall` SHALL keep every solution and say where they are. With `--purge`
it SHALL first check each, before detaching anything: one with changes not committed, or commits none of its
remotes is known to hold, SHALL stop it, naming each.
`--force` SHALL remove them all the same. No clone of a project SHALL be removed.

#### Scenario: Something was not pushed
- **WHEN** `uze uninstall --purge` runs, `acme` is pushed and `billing` has an unpushed commit
- **THEN** it stops naming `billing` and why, every harness still has its plugins, and both solutions are still there

#### Scenario: All of it pushed
- **WHEN** every solution is fully pushed
- **THEN** the purge removes them with the rest of UZE's home, and every project's clone stays

#### Scenario: Forced
- **WHEN** `--purge --force` runs with unpushed work
- **THEN** the plan names what will be lost before it is confirmed, and the purge goes on

#### Scenario: Through the installer
- **WHEN** `install.sh --uninstall --purge` runs with unpushed work in a solution
- **THEN** it exits non-zero with the same refusal, and removes nothing
