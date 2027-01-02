# Invariants

Properties that hold today, each guarded by a test rather than by intent. They
are recorded here because they are what the architecture *is*: a future change
that breaks one is not a refactor, it is a different product.

Every entry names the test that fails if the property stops holding. A claim
with no such test does not belong on this page.

---

## Vendor neutrality (M1)

### Store owns packages, not harness artifacts

The Store writes package bytes, under `sources/`, and its own registry. It
never writes anything a harness reads: that is each vendor store's, under
`store/<vendor>`.

> `tests/integrations/vendor_neutral.rs::the_store_writes_no_harness_owned_artifact_of_its_own_accord`

### Integrations own vendor semantics

Which packages belong in a harness-owned view, what shape that view takes, and
when it is rebuilt are decisions of the integration that owns the harness.

> `tests/integrations/vendor_neutral.rs::a_package_without_the_native_envelope_is_not_published`

### Adding a harness requires no semantic change to Store, Engine, Router or the package model

Proven by adding a fifth harness with a materially different native delivery:
Codex needs a published catalogue, Antigravity CLI needs neither but
*copies* (its `agy plugin install` stages bytes — no link verb exists), and
both go through the same `IntegrationPort`.

> `tests/integrations/vendor_neutral.rs::the_store_contains_no_source_mechanism_semantics`
> `tests/integrations/vendor_neutral.rs::no_core_module_depends_on_acquisition`

### Package publication and package-native delivery are independent

`republish_packages` maintains a derived view; `attach_package` performs a
native delivery. Codex uses both. Antigravity uses only the second — its
`republish_packages` is never overridden.

> `tests/integrations/vendor_neutral.rs::a_derived_view_is_rebuilt_from_the_package_set_alone`
> `tests/integrations/vendor_neutral.rs::republish_is_a_noop_for_an_integration_that_publishes_nothing`

### A failed derived view never invalidates an installation

One harness failing to publish leaves the package installed, the other
harnesses untouched, and the failure observable through `doctor`.

> `tests/integrations/vendor_neutral.rs::a_failed_publication_leaves_the_package_installed_and_says_so`

### The Codex generated envelope is self-contained

Codex stages a plugin into its own cache without following symlinks, so a
generated Codex envelope carries real bytes: every default-policy Skill and
the `.mcp.json` are mirrored from the Store, a symlink the package keeps
inside itself is resolved to the file it names, and a link that escapes the
package is refused by name rather than dropped. The envelope is the
package's Codex build: a Derived Artifact (ADR-013 §5, amended), rendered
again whole whenever its build key changes, never authoritative.

> `crates/uze-integrations/src/codex/generate.rs::generated_native_tests::materialize_generated_package_never_writes_into_the_store_package`
> `crates/uze-integrations/src/codex/generate.rs::generated_native_tests::envelope_mirrors_supporting_files_and_resolves_in_package_symlinks`
> `crates/uze-integrations/src/codex/generate.rs::generated_native_tests::envelope_refuses_a_symlink_that_escapes_the_package`
> Real-harness proof: `conformance/harnesses/codex/scenarios.py`, phase
> `skill-invocation-policy` (`default-skill-offered` through Codex's own
> plugin cache) and the `/mcp` inventory check in phase `tui`.

### `uze-core` production logic never names a specific harness

No line of `uze-core`'s production code (outside its own test fixtures)
names Claude, Codex, OpenCode, or Antigravity — as an identifier or
a string literal. Strengthened by ADR-005: a foreign-format importer that
once named Claude here (`ClaudePluginImporter`, acquisition-time, never
delivery-time) was confirmed dead — unreachable from `Store::ingest` or
any other production path — and removed; the invariant now holds with no
carved-out exception.

> `tests/integrations/identity.rs::core_never_names_a_vendor_harness`

### The Application and CLI/TUI never name a harness either

`uze-application` orchestrates integrations it knows only through
`IntegrationPort`; the CLI/TUI consume registry descriptors and read
models. All concrete harness knowledge — construction, display metadata,
context-delivery mode, shim names — lives in `uze-integrations`, with one
composition root (`IntegrationRegistry::builtin`/`isolated`) naming the
built-in set. A comment explaining a generic mechanism may cite a vendor;
live code may not.

> `tests/integrations/identity.rs::application_never_names_a_vendor_harness`
> `tests/integrations/identity.rs::cli_and_tui_never_name_a_vendor_harness`

### One composition root owns the built-in integration set

`crates/uze-integrations/src/registry.rs` is the single production place
that constructs the concrete integration types (env-based `builtin` and
isolated `isolated`); application, the runtime shim, and the README
matrix all consume the registry. A new harness needs one vertical, one
registry entry, conformance, and docs — nothing in core/application/
CLI/TUI.

> `crates/uze-integrations/src/registry.rs` tests
> `tests/integrations/vendor_neutral.rs::harness_selection_comes_from_the_registered_integrations`

### Project-context delivery is declared per integration

Which harness reads the shared `AGENTS.md` natively, which keeps a file
of its own beside it (where an earlier release wrote an `@AGENTS.md`
bridge), and which additional native files are observed for portability
reporting is each integration's `context_delivery()` declaration, never
an Application-owned vendor list. No bridge is written for any of them.

> `tests/memory/inspection.rs` scenarios A–F (stub harness declares its
> own file exactly like a real integration)
> `tests/memory/inspection.rs::agents_md_alone_is_portable_and_claude_reads_it_with_no_bridge`

### A plugin speaks to a project through rules, never through `AGENTS.md`

A plugin's root `AGENTS.md` is not a capability: nothing composes it into
a project, and `uze agent plugin check` warns that it is not delivered,
naming an `always_on` rule. `uze agent plugin create --instructions` is
refused with the same pointer.

> `crates/uze-core/src/delivery/engine.rs::discovery_tests::a_root_agents_md_is_not_a_capability`
> `tests/memory/reconciliation.rs::a_declared_plugin_shipping_agents_md_adds_nothing_to_the_project`
> `tests/packages/canonical_model.rs::installing_and_reconciling_never_touch_the_operators_agents_md`
> `crates/uze-core/src/package/authoring/tests.rs::check_reports_a_root_agents_md_as_not_delivered_and_names_the_rule`
> `tests/cli/machine.rs::plugin_create_refuses_instructions_and_names_an_always_on_rule`

### Native means preserved semantics, not identical primitives (ADR-030)

A route is **Native** when a harness offers a first-class, officially
supported mechanism that preserves the canonical semantics of the
capability. It does **not** require the same vendor name, file format, or
physical primitive across vendors: UZE models user-visible semantics, and
the same canonical capability may legitimately be Native on every harness
through differently-named primitives. The canonical capability is the
Skill, and its semantics are *who may invoke it* (invocation policy,
ADR-030). A user-only Skill is Native on Claude Code via
`disable-model-invocation: true` and on Codex via
`agents/openai.yaml` → `policy.allow_implicit_invocation: false`, even
though both deliver a Skill-shaped artifact; a vendor `Command` is only a
projection detail it may be generated from. The same definition is what
makes Antigravity's non-default policies **Adapted** rather than Native:
its only primitive is Skills that are both model-discoverable and
slash-invocable, so neither half of a non-default policy is preserved —
the loss is declared in the evidence, never silently covered. Package
exact coverage is semantic-aware: an envelope only claims a Skill when the
policy is actually preserved (`provided = discovered ∩ safely
representable`).

> `tests/integrations/harness/codex.rs::codex_routes_every_combination_honestly`
> `tests/integrations/harness/antigravity.rs::antigravity_routes_every_combination_honestly`
> `tests/integrations/harness/opencode.rs::opencode_routes_each_combination_by_what_the_vendor_carries`
> `tests/integrations/harness/claude.rs::claude_routes_every_combination_at_capability_level`
> `tests/integrations/harness/codex.rs::codex_generated_package_never_claims_a_model_only_skill`
> `tests/integrations/harness/antigravity.rs::antigravity_generated_package_never_claims_a_user_only_skill`
> `tests/integrations/harness/claude.rs::claude_generated_package_covers_a_user_only_skill_and_materializes_the_marker`
> `crates/uze-integrations/src/claude/plugin.rs::claude_native_coverage_tests::explicit_user_only_skill_with_the_vendor_marker_is_covered`
> `crates/uze-integrations/src/claude/plugin.rs::claude_native_coverage_tests::explicit_user_only_skill_without_the_vendor_marker_is_not_covered`
> `crates/uze-integrations/src/claude/generate.rs::generated_native_tests::user_only_skill_is_materialized_with_the_claude_marker`

### A Skill nobody may invoke is never projected (ADR-030)

`invoke: {model: false, user: false}` is invalid — it is parsed and kept
explicit (never silently defaulted to a model-visible or user-visible
combination), every integration routes it Unsupported, and no receipt,
symlink or generated file is ever created for it.

> `tests/integrations/policy.rs::invalid_policy_never_creates_a_receipt_anywhere`
> `crates/uze-core/src/capability/skill.rs::invalid_combination_is_kept_explicit_never_defaulted`

### Existing Skills without `invoke:` behave exactly as before (ADR-030)

The canonical default is model+user; a SKILL.md with no `invoke:` block is
discovered with no parsed policy (defaults apply), delivered byte-preserving
where it always was, and never gains a policy sidecar it did not declare.

> `tests/integrations/policy.rs::default_skill_package_installs_cleanly_on_every_harness_as_before`
> `tests/integrations/policy.rs::absent_invoke_block_defaults_to_model_and_user_and_behaves_as_before`
> `crates/uze-core/src/capability.rs::skill_without_invocation_block_defaults_and_is_not_reattached`

### A loose Skill is a directory of its own, and every root has one owner

A Skill delivered outside a plugin is a regular directory in its harness's
own root: the rendered `SKILL.md`, whatever the harness reads beside it,
and the canonical supporting files copied. Nothing in it is a link, and
nothing resolves into the Store: OpenCode does not walk a linked skill
root, Codex does not list a linked `SKILL.md`. Its receipt is the
directory's `tree_sha256`, so an edit is drift UZE leaves in place, and a
directory with no receipt is not UZE's to replace. No two integrations
write one root, so no directory carries two vendors' encodings and no
removal has to ask who else still holds it. An entry an earlier build
linked there is retired before the directory takes its place.

> `tests/projection/skill_roots.rs::opencode_gets_a_directory_of_its_own_with_its_supporting_files_copied`
> `tests/projection/skill_roots.rs::an_edited_skill_is_drift_and_is_left_as_the_operator_left_it`
> `tests/projection/skill_roots.rs::an_entry_an_earlier_build_linked_is_replaced_by_a_directory`
> `tests/integrations/lifecycle_conformance.rs::every_integration_owns_its_skill_root`

### `${PLUGIN_ROOT}` names the package's build, never its sources

Every `${PLUGIN_ROOT}` a harness receives, in a skill, an agent, an MCP
server or a hook, names the package's build for that harness,
`store/<vendor>/<id>`, on every route of that harness. A hook that writes
into its root writes the build, never the bytes the Store holds; the
file stays while the package is unchanged, and a changed package replaces
the build whole.

> `tests/projection/skill_roots.rs::the_plugin_root_a_skill_names_is_a_delivered_copy_never_the_store`
> `crates/uze-integrations/src/shared/build/tests.rs::a_write_into_the_build_never_reaches_the_sources`
> `crates/uze-integrations/src/shared/build/tests.rs::only_a_changed_key_renders_again_and_a_file_a_hook_added_survives`

### A generated directory is replaced whole

A directory a harness reads is built beside its destination and swapped in
with one rename, so a reader sees one build: Claude Code reads a
directory-marketplace plugin live from its source. A failed build leaves
the previous tree and no staging behind.

> `crates/uze-core/src/delivery/persistence.rs::tests::a_replaced_directory_holds_only_the_new_tree`
> `crates/uze-core/src/delivery/persistence.rs::tests::a_failed_build_keeps_the_previous_tree_and_leaves_no_staging`
> `crates/uze-core/src/delivery/persistence.rs::tests::something_other_than_a_directory_is_never_replaced`

### Invocation labels are stable and presentation-only (ADR-026)

Plugin capabilities exposed through UZE carry a stable, plugin-qualified
invocation label (`<plugin>:<capability>`) as their single naming
candidate: deterministic, predictable, independent of installation order
and of which other plugins are installed, with no bare aliases. The label is
a presentation concern — canonical Resource identity, Store bytes, package
layout, coverage identities (`provided_resource_identities`) and capability
bodies are untouched — and the vendor integration owns the physical
encoding (Claude's native plugin namespace, Codex/OpenCode/Antigravity
verbatim `flow:review`).

> `tests/projection/invocation.rs::installing_another_plugin_never_renames_an_existing_one`
> `tests/projection/invocation.rs::labels_never_touch_canonical_identity_store_or_receipts`
> `tests/projection/invocation.rs::claude_declares_plain_and_namespaces_natively_without_double_prefix`
> `tests/projection/invocation.rs::physical_representations_preserve_the_semantic_label`
> `tests/projection/naming.rs::two_packages_with_the_same_skill_name_coexist_deterministically`

---

## Acquisition and provenance (M2)

### Acquisition owns source semantics

Every source mechanism lives in `uze_core::acquisition`
(`crates/uze-core/src/package/acquisition/`). Nothing else resolves,
fetches or interprets an origin.

### Store owns installed package bytes

The Store receives a materialized directory. It does not know how the bytes
got there and does not need the origin afterwards — an installed package keeps
working, and stays safely removable, after its source directory is deleted.

### Store persists provenance but does not interpret source mechanisms

Provenance reaches the Store as an opaque value it stores and compares through
`Provenance::same_origin`. It never matches a variant or reads a field.

> `tests/integrations/vendor_neutral.rs::the_store_contains_no_source_mechanism_semantics`

### One unreadable registration never takes the registry with it

`packages.json` is a ledger of independent registrations, so an entry this
UZE cannot read — a key that is not a valid qualified id, or a value whose
fields it does not know — is quarantined, never fatal. The
readable entries stay listable, resolvable and removable; the quarantined one
answers to nothing and the next save drops it. `doctor` reports it as a named
state carrying its remedy, not as the serde error that produced it.

> `crates/uze-core/src/package/store.rs::tests::an_entry_with_unreadable_fields_is_quarantined_and_named`
> `crates/uze-core/src/package/store.rs::tests::load_registry_quarantines_a_tampered_entry_without_losing_valid_ones`
> `crates/uze-application/src/application/doctor.rs::tests::doctor_names_an_unreadable_registration_and_its_remedy`

### An interrupted install never blocks the next one

An install that dies between the copy and the registration leaves a plugin
directory nothing in the registry names. Reaching the copy means nothing
claims that id, so the debris is cleared and the second attempt succeeds —
and an ingest that fails part-way removes what it wrote, because `remove`
answers only to registered ids and could not have cleaned up after it.

> `tests/packages/store.rs::an_install_interrupted_mid_copy_never_blocks_the_next_attempt`
> `tests/packages/store.rs::a_failed_ingest_leaves_no_directory_behind`

### Remote mutable references resolve to immutable Git commits

A branch, a tag and an unspecified reference all persist as a commit SHA. The
default branch is read from the remote, never guessed from a hardcoded name.

> `tests/packages/acquisition.rs::a_branch_resolves_to_an_immutable_commit`
> `tests/packages/acquisition.rs::a_tag_resolves_to_an_immutable_commit`
> `tests/packages/acquisition.rs::an_unspecified_reference_resolves_the_repositorys_own_default_branch`

### Reinstall uses resolved provenance; update re-resolves requested provenance

Reinstalling stays at the recorded commit even after the branch has moved.
Updating asks the original request again and may land on a new commit.

> `tests/packages/acquisition.rs::reinstalling_a_resolved_commit_stays_at_that_commit`
> `tests/packages/acquisition.rs::updating_re_resolves_the_request_and_moves_with_the_branch`

A local path has no immutable revision, and the model does not pretend
otherwise: reinstall and update both re-read the directory as it is now.

### Installed packages are self-contained

No symlink the Store persists may resolve outside the package root. Every
source is held to the same rule, and validation runs before any byte is
written, so a rejected package leaves nothing behind.

> `tests/packages/containment.rs` — absolute escape, `..` escape, chained
> escape, escape through a symlinked directory, and a local package held to
> the identical rule.

An absolute symlink target is refused whatever it names, the source's own
content included: the Store copies a link's target verbatim, so only a
relative link still points inside the package once copied.

> `tests/packages/containment.rs::an_absolute_symlink_into_the_source_itself_is_rejected`

A `..` that steps back out through a link is refused rather than resolved:
`s -> .` makes `s/s/../..` two levels up on disk and none on paper, and
the kernel's answer is the one a harness gets. A package file is read only
after that check, as a regular file of bounded size, so a manifest linked
to a device or a FIFO is refused rather than read forever.

> `tests/packages/containment.rs::a_link_chain_through_a_self_link_cannot_escape_the_root`
> `tests/packages/containment.rs::a_manifest_linked_outside_the_package_is_refused_before_it_is_read`

### A package names no path with what it declares

An agent's frontmatter `name` becomes the file a harness reads it from, so
one holding a path separator, `.`/`..` or a control character refuses the
package at discovery rather than naming a file outside the harness's
directory. A remote checkout is weighed before it is written: past its byte,
file-count or depth budget it is refused.

> `crates/uze-core/src/delivery/engine.rs::an_agent_naming_itself_a_path_refuses_the_package`
> `crates/uze-core/src/capability/agent.rs::a_name_that_is_a_path_is_never_the_logical_name`
> `crates/uze-core/src/package/acquisition/git.rs::a_tree_of_more_files_than_the_budget_is_refused_before_checkout`
> `crates/uze-core/src/package/acquisition/git.rs::a_tree_nested_deeper_than_the_budget_is_refused_before_checkout`

### Package discovery never follows directory symlinks

Discovery uses `symlink_metadata` and never descends into a symlink, which
makes the traversal acyclic by construction. Containment forbids leaving the
root but does not forbid a cycle inside it.

> `tests/packages/containment.rs::a_mutual_symlink_cycle_does_not_hang_discovery`
> and the self-link and ancestor-link cases beside it.

The documented cost: content reachable only through a symlinked directory is
not discovered. The symlink is still preserved as package content.

> `tests/packages/containment.rs::content_reachable_only_through_a_symlinked_directory_is_not_discovered`

Digesting walks by the same rule. `tree_sha256` runs over a freshly
materialized remote checkout before any other guard has had a say, so a link
to an ancestor would be an unbounded descent and a process abort rather than
a digest.

> `crates/uze-core/src/digest.rs::tests::a_directory_symlink_pointing_at_the_tree_itself_does_not_recurse`
> and `tests/packages/containment.rs::a_symlinked_directory_pointing_at_its_own_ancestor_does_not_hang_discovery`

A link is read, though, never merely skipped: it contributes its name and the
path it points at, so a marketplace cannot add, remove or repoint an
in-package symlink — which containment explicitly permits when relative —
behind an unchanged digest. Its target is framed by a content length no
file can have, so a tree without symlinks digests to exactly the stream it
always did.

> `crates/uze-core/src/digest.rs::tests::adding_or_repointing_a_symlink_changes_the_digest`
> `crates/uze-core/src/digest.rs::tests::a_symlink_does_not_digest_as_a_file_holding_its_target`
> `crates/uze-core/src/digest.rs::tests::a_tree_without_symlinks_digests_to_its_recorded_value`

### Remote executable capabilities cross an explicit consent boundary

A remote package declaring an MCP `command` requires explicit consent before
anything is written or attached. A declarative package requires none.

> `tests/packages/acquisition.rs::a_remote_package_with_an_mcp_command_requires_trust`
> `tests/packages/acquisition.rs::a_remote_package_with_only_a_skill_requires_no_trust`
> `tests/packages/acquisition.rs::denied_trust_leaves_the_store_completely_untouched`
> `tests/packages/acquisition.rs::a_non_interactive_process_reports_trust_required_rather_than_assuming_consent`

**This is a consent boundary, not a security sandbox, and not a provenance
guarantee.** A local path the operator typed (a marketplace they registered
with `market add <path>`) is treated as an operator-controlled
source and asks nothing, even with an MCP server. Cloning a repository by
hand and installing the result as a local path deliberately changes the
classification of that origin. UZE does not fingerprint downloads, mark them,
or persist trust decisions — and should not be described as if it did.

> `tests/packages/acquisition.rs::a_local_package_with_an_mcp_command_still_requires_no_trust`

The boundary follows who declared the source, not where the bytes sit. A
source a project's `agents.yaml` declares crosses it even on this disk —
`path: .`, a repository with no `origin`, a Git URL naming a
local directory — and so does a plugin of a marketplace such a project
registered, however its install was asked for. A `path:` leaving the project
is honoured only when this user (or the administrator) owns the directory.

> `tests/project/consumer.rs::a_clone_declaring_its_own_hook_is_not_installed_without_consent`
> `crates/uze-core/src/package/acquisition.rs::local_path_urls::a_source_a_project_declares_is_a_trust_boundary_even_on_this_disk`

What is asked about is everything installing lets run: MCP servers, hooks, a
Skill or agent whose frontmatter grants tools or hooks or whose text a
harness executes on load (`` !`…` ``), and the version probe of every
executable the package requires, which therefore never starts before
consent. An approval covers the whole package tree by digest, not only the
command line or the files it names: a script reaches files no word of it
names, so any change to the bytes of a package that executes anything asks
again, and a process that cannot ask refuses the update.

> `crates/uze-core/src/package/trust.rs::tests::a_skill_that_runs_or_grants_something_is_an_executable_capability`
> `crates/uze-core/src/package/trust.rs::tests::a_requirement_s_version_probe_is_asked_about`
> `crates/uze-core/src/package/trust.rs::tests::rewriting_any_file_of_the_package_a_hook_runs_from_is_new_execution`
> `tests/packages/acquisition.rs::an_update_changing_a_file_the_approved_script_sources_asks_again`

What trust shows is a superset of what a harness can execute from the
package. A package mirrored whole to a harness (its own vendor envelope),
or one whose vendor file a delivery copies, is asked about for every hook,
server and component that envelope or file carries, and a key or file UZE
cannot read is asked about as such. Every integration answers, detected or
not.

> `tests/packages/acquisition.rs::an_envelope_s_own_commands_cross_the_trust_boundary`
> `tests/packages/acquisition.rs::an_envelope_key_uze_cannot_read_is_asked_about`

Everything the trust question shows was written by somebody else, so it is
printed inert: a control sequence in a command is spelled out, never
performed, and `hooks.json`/`mcp.json` values carrying one are refused, as
are the MCP documents of a vendor envelope.

> `src/cli/install.rs::tests::the_trust_evidence_never_lets_a_command_act_on_the_terminal`
> `crates/uze-core/src/delivery/engine.rs::discovery_tests::a_terminal_control_in_a_declared_command_is_refused`
> `crates/uze-integrations/src/shared/envelope.rs::tests::a_terminal_control_in_an_envelope_mcp_document_is_refused`

The same holds for every report the CLI prints, under one last layer that
passes only the colour it paints itself; for `--format json`, which writes
every terminal control as a `\uXXXX` escape; and for the TUI, whose frame
carries no control a cell could still hold (ratatui keeps zero-width bidi
overrides).

> `src/progress.rs::tests::only_this_module_s_painting_reaches_the_terminal`
> `src/cli/output.rs::tests::json_output_carries_no_raw_terminal_control`
> `src/ui/orchestrator/tests/drawing.rs::a_bidi_override_never_reaches_the_terminal`
> `tests/architecture/layering.rs::every_frame_reaches_the_terminal_through_one_session`

Consent is not inherited across an update. A revision introducing execution
the installed one did not have asks again.

> `tests/packages/acquisition.rs::an_update_introducing_executable_capability_asks_again`
> `crates/uze-core/src/package/trust.rs::a_changed_environment_or_working_directory_introduces_new_execution`

Trust (may these bytes be installed) is still never persisted. Consent to
run an extension's code is a different question, answered per grant set and
recorded in `state/extensions/consent.json` (ADR-041, `extension-platform` D5):
that record is what lets a widened update be held.

> `crates/uze-workspace/src/extensions/consent.rs::tests::consent_is_recorded_by_identity_with_its_grants_and_digest`
> `crates/uze-workspace/src/extensions/consent.rs::tests::an_update_is_judged_by_its_grant_set`

### An authored agent never widens what the harness lets it do

A plugin or a project writes its agents; the operator grants permissions.
No field an agent declares reaches a harness wider than that: a loose
Claude agent carries none of the fields Claude ignores on a plugin's agent
(`permissionMode`, `hooks`, `mcpServers`, `initialPrompt`), OpenCode
`permissions` keep only the rules that narrow, and a Codex role's
`sandbox_mode` stops at `workspace-write`. Each delivery that withheld or
lowered something is Degraded and names it.

> `tests/integrations/agents.rs::claude_never_lets_a_loose_plugin_agent_widen_its_own_permissions`
> `tests/integrations/agents.rs::no_harness_lets_a_plugin_agent_grant_itself_more_than_the_operator_did`
> `crates/uze-integrations/src/shared/dialect.rs::nothing_an_agent_declares_widens_what_the_harness_lets_it_do`

A project's own agents reach Codex through a `-c` layer, which Codex takes
as the operator's configuration; they are handed over only once the person
trusted the project in Codex, and never with a sandbox wider than the
workspace.

> `crates/uze-integrations/src/codex/runtime.rs::project_agents_wait_for_the_person_to_trust_the_project_in_codex`
> `crates/uze-integrations/src/codex/runtime.rs::a_project_role_never_leaves_the_workspace_sandbox`

### A marker another account wrote outside every repository is not a project

Walking up from a directory, an `agents.yaml` or `AGENTS.md` that sits
outside every repository is adopted only when this user (or the
administrator) owns it; one in a shared parent such as `/tmp` is passed over.

> `crates/uze-core/src/project/project_root.rs::tests::a_marker_another_account_wrote_outside_a_repository_is_not_a_project`

### No executable is found through a relative `PATH` entry

`.` (or an empty entry) names the directory a command was started in, which
a project supplies. Neither the harness shim nor the requirement probe
resolves anything through one.

> `crates/uze-core/src/machine/harness_runtime.rs::tests::a_relative_path_entry_never_resolves_a_harness`
> `crates/uze-core/src/machine/requirement_check.rs::tests::a_relative_search_entry_is_never_probed`

### Acquisition never executes package code

Cloning does not run hooks, does not recurse submodules, and reads
configuration from nothing but explicit flags. Capability inspection parses
declarations; it invokes nothing.

> `tests/packages/acquisition.rs::submodules_are_not_recursed_into`

### A name has one spelling, the one every harness accepts

Plugin names, marketplace names and install aliases are lowercase
kebab-case of at most 64 characters, the intersection of what every
harness accepts, so UZE never installs a name a harness refuses on
delivery, and two spellings of one name never become two packages. A
marketplace's name is held to it before anything is recorded or mirrored;
a name a person types is lowercased before it resolves.

> `crates/uze-core/src/package/store.rs::tests::a_name_is_lowercase_kebab_case_of_at_most_64_characters`
> `crates/uze-core/src/delivery/state.rs::tests::a_marketplace_named_outside_the_rule_is_never_recorded`
> `tests/cli/machine.rs::a_name_typed_in_another_case_resolves_to_the_one_on_record`

### A marketplace is named by its URL's shape, never by a machine

`git@host:owner/repo.git`, `ssh://git@host/owner/repo` and
`https://host/owner/repo.git` are one repository, recorded as
`https://host/owner/repo`; an SSH URL with a port or another user is kept
as written. The reduction reads nothing but the URL, so every machine
records the same identity and no host alias or configuration changes it —
and every comparison of two sources (registry, Store provenance, mirror,
catalogue, link, declaration) goes through it, so an older spelling meets its
canonical form without a conflict.

> `crates/uze-core/src/package/acquisition/forge.rs::tests::every_spelling_of_one_repository_is_one_identity`
> `crates/uze-core/src/package/acquisition/forge.rs::tests::a_host_no_table_knows_is_reduced_the_same_way`
> `tests/packages/access.rs::an_older_spelling_meets_its_canonical_form_without_conflict_or_reclone`

### A repository is reached on one host, anonymously first

A fetch tries anonymous HTTPS, then HTTPS with the operator's credentials,
then SSH at `git@<host>:<path>.git` — the same host and path every time, so
no credential is ever offered to a host the identity does not name, and no
helper may interact. A host HTTPS cannot resolve or reach skips the other
HTTPS attempt but not SSH, whose own config may name it; offline is reported
only when nothing resolved it. A refresh nobody answers leaves the mirror's
refs and remote as they were. A short `owner/repo` resolves against
one host and is never tried on another: a forge answers a private
repository the caller cannot see exactly as it answers a missing one.

> `tests/packages/access.rs::a_public_marketplace_is_reached_with_no_credential_at_all`
> `tests/packages/access.rs::a_private_marketplace_is_reached_over_ssh_and_ssh_is_tried_first_next_time`
> `tests/packages/access.rs::an_offline_machine_is_reported_offline_after_asking_ssh_once`
> `tests/packages/access.rs::an_ssh_host_alias_dns_does_not_know_is_reached_over_ssh`
> `tests/packages/access.rs::a_refresh_nobody_answers_leaves_the_mirror_as_it_was`
> `crates/uze-core/src/package/acquisition/git.rs::tests::a_credentialed_attempt_never_lets_a_helper_prompt`
> `tests/packages/access.rs::a_short_locator_asks_one_host_and_suggests_the_others`

### One machine mutation at a time, and never two

The machine mutation guard is an `flock` on a permanent `state/mutation.lock`,
the same primitive `uze_workspace::task::locked` uses for its document. Nothing is unlinked
and no liveness is judged, so there is no window in which two acquirers both
declare a holder dead and both take the lock — the failure that let two
concurrent `uze install` runs rewrite the Store, the ledger and every harness
config at once. A holder killed outright releases it, because the kernel
closes its descriptors however it dies; the pid in the file names who is
blocking and decides nothing.

> `crates/uze-core/src/delivery/persistence.rs::tests::two_acquirers_racing_on_a_stale_lock_never_both_win`
> `crates/uze-core/src/delivery/persistence.rs::tests::a_holder_killed_outright_releases_the_lock`
> `crates/uze-core/src/delivery/persistence.rs::tests::a_lock_file_nobody_holds_is_not_a_lock`

### A bounded report keeps the evidence, and says what it dropped

A gate or `setup` step is capped per stream, and what is kept is the **tail**:
every runner writes its progress noise first and what failed last, so a
head-kept cap reported 64 KiB of "Compiling …" and none of the failure. What
fell off the front is counted and announced, and a stream that could not be
read at all says so rather than being reported as empty — a descendant
holding the pipe open is swept once before the reader is given up on.

> `crates/uze-core/src/machine/subprocess.rs::tests::a_failing_gate_reports_the_failure_and_not_the_progress_noise`
> `crates/uze-core/src/machine/subprocess.rs::tests::read_bounded_keeps_the_end_of_a_long_stream`
> `crates/uze-core/src/machine/subprocess.rs::tests::a_step_whose_pipe_a_survivor_holds_open_is_still_reported`
> `crates/uze-core/src/machine/subprocess.rs::tests::a_stream_that_could_not_be_read_says_so`

### Cache is not required for correctness

`~/.uze/cache` holds only what is observed again when it cannot be read:
harness detection (`detection.json`), requirement version probes
(`requirements.json`), the shell's observed refusals (`shell.json`),
attachment inspection (`inspection.json`), the last appearance seen
(`appearance`), the installed release's notes (`changelog.md`), the last
machine Overview collected (`overview.json`), what was read of each
harness's transcripts (`transcripts.json`) and, for
every marketplace registered by URL, a mirror of its repository (`marketplaces/<name>/repo`, which remembers in
`transport.json` how it was last reached) with whatever plugins have
been asked about written out beside it (`marketplaces/<name>/plugins`).
Deleting the directory costs a probe, an inspection or a clone;
nothing installed depends on it, and no mutating path trusts it — removal
planning re-inspects live, and a mutation invalidates the entries it
touched.

The mirror is the cache tier's one piece of real machinery rather than a
copy: bare and without large blobs, it answers what a marketplace offers, at which
commit, and how far a pinned revision is behind — none of which a copied
tree can answer, and all of which cost a clone to rebuild and nothing else.
A package's bytes are never read from it: they are ingested into the Store,
which is what every harness reads and what must stand with this gone.

> `crates/uze-application/src/application/marketplace_catalogue.rs::tests::a_mirrored_catalogue_answers_without_the_source_being_reachable`
> `crates/uze-application/src/application/marketplace_catalogue.rs::tests::nothing_is_materialized_until_a_plugin_is_asked_about`
> `crates/uze-core/src/package/acquisition/mirror.rs::tests::a_mirror_of_another_repository_is_replaced_not_fetched_into`
> `crates/uze-application/src/application/doctor.rs::tests::installation_invalidates_the_inspection_cache`
> `crates/uze-application/src/application/machine_overview/tests.rs::deleting_the_snapshot_costs_only_a_collection`

---

## Lifecycle safety (ADR-009, carried forward)

UZE never destroys external state it cannot positively identify. Drift,
conflict, and an unreadable ledger all block a destructive operation rather
than authorizing one. Every M2 addition preserved this: a failed acquisition,
a rejected package and a refused consent all mutate nothing.

### A plugin switched off in its harness is the person's choice, not drift

Switching UZE's plugin off inside the harness changes nothing UZE wrote,
so its receipt inspects as matched: an update goes ahead and switches it
off again after delivering it anew, and a removal takes it away. A
marketplace pointing elsewhere is still drift.

> `crates/uze-integrations/src/claude/plugin.rs::recorded_state_tests::a_plugin_switched_off_in_claude_is_matched_and_a_moved_marketplace_is_drift`
> `crates/uze-application/src/application/tests.rs::an_update_keeps_a_plugin_the_person_switched_off_switched_off`

### A plugin with nothing for a harness never touches one

A plugin that carries nothing a harness reads is stored and delivered to no
harness on install, update, setup or removal. What an earlier build
delivered of one is taken back off through its receipts, and an artifact
someone changed since stays with its receipt.

> `tests/lifecycle/nothing_to_deliver.rs::a_plugin_with_nothing_for_a_harness_is_stored_and_reaches_none`
> `tests/lifecycle/nothing_to_deliver.rs::what_an_earlier_release_delivered_of_one_is_taken_off`
> `tests/lifecycle/nothing_to_deliver.rs::what_someone_edited_since_stays_with_its_receipt`

### An extension never reaches the package manager

The workspace alone installs, updates and removes an extension. Installing
one runs nothing of it, accepts nothing for it, writes no receipt and adds
nothing to the Store; every root verb given one refuses and changes nothing.

> `crates/uze-application/src/application/extensions/install.rs::tests::installing_records_where_it_came_from_and_accepts_nothing`
> `tests/cli/extensions.rs::a_plugin_verb_given_an_extension_names_the_workspace`
> `tests/architecture/layering.rs::the_package_manager_names_no_extension_type`

### A file the operator owns keeps its link and its mode

Shell rc files, `AGENTS.md`, `agents.yaml` (to a file inside their project,
below), `config.toml` and the harness configs UZE merges into are written
through their symlinks and keep their
permissions: a dotfiles checkout stays the file that is edited, and a
`0600` file holding a token never comes back world-readable. UZE's own
records keep the plain atomic write.

> `crates/uze-core/src/delivery/persistence.rs::a_preserving_write_goes_through_a_symlink_and_keeps_the_mode`

### A project file is written only inside the project

`AGENTS.md` and `agents.yaml` arrive with a clone, so a link among them is
the repository's choice, not the operator's. Each is followed only to a file
inside the directory that holds it; one that leads out is reported as a
conflict, dangling or not, and nothing is written through it. Machine files
(rc files, harness configs) keep following their links.

> `crates/uze-core/src/project/text_region.rs::a_region_file_linked_out_of_its_project_is_a_conflict_and_never_written`
> `crates/uze-core/src/project/manifest.rs::a_manifest_linked_out_of_its_project_is_refused_and_never_written`

The same holds for every other path a checkout can steer: the isolation
directory slots are placed in is a real, untracked directory inside the
primary; a declared artifact directory resolves inside the project; and the
code surface's save, delete and rename act only inside the root it shows,
however the directories on the way are linked.

> `crates/uze-workspace/src/checkout/tests.rs::an_isolation_directory_committed_as_a_link_places_no_checkout_outside_the_project`
> `crates/uze-workspace/src/checkout/tests.rs::an_isolation_directory_the_repository_tracks_is_refused`
> `crates/uze-application/src/application/services/artifacts.rs::an_entry_linked_out_of_the_project_refuses_the_declaration`
> `src/ui/extension_host.rs::no_write_reaches_through_a_directory_linked_out_of_the_root`

### No rules directory is written into a project

A project's rules live in one directory it authors, `.agents/rules/`, and
UZE only reads the project's own files there (it writes nothing but a
declared plugin's copies, under that plugin's prefix, below): neither the
check nor `status` writes a byte into the checkout, no harness is given a second rules directory there
(`.claude/rules/` or any other), and reading an absent directory creates
nothing. The rules engine setup delivers writes only machine files, beside
each harness's foreign hooks and plugins, and Antigravity, which reads the
directory itself, is given nothing by setup.

> `tests/acceptance/project_rules.rs::reading_rules_writes_nothing_into_the_project`
> `crates/uze-core/src/project/rules/tests.rs::a_checkout_without_a_rules_directory_has_no_rules_and_nothing_wrong`
> `crates/uze-integrations/src/rules/tests.rs::antigravity_is_left_to_its_own_rules`
> `crates/uze-integrations/src/rules/tests.rs::claude_receives_exec_form_entries_beside_its_foreign_hooks`
> `crates/uze-integrations/src/rules/tests.rs::opencode_receives_a_section_of_the_runtime_plugin_and_no_config_entry`

### The rules engine fails open and reads only the session's checkout

The engine `uze setup` delivers never denies or delays a tool call: missing
`jq` or Git, an unknown payload, a file that is not a rule or a session id
it cannot use each answer nothing and let the call proceed. It reads the
rules of the checkout the session stands in, and those its machine's clones
record hands that checkout; paths outside it are discarded. A checkout without
rules, on a machine with no such record, costs two file checks.

> `crates/uze-integrations/src/rules/engine_tests.rs::every_failure_lets_the_call_proceed_with_nothing_added`
> `crates/uze-integrations/src/rules/engine_tests.rs::a_file_that_is_not_a_rule_is_skipped_and_the_rules_beside_it_still_answer`
> `crates/uze-integrations/src/rules/engine_tests.rs::paths_are_read_relative_to_the_session_and_never_outside_the_checkout`
> `crates/uze-integrations/src/rules/engine_tests.rs::a_checkout_without_rules_or_outside_git_pays_nothing`
> `crates/uze-integrations/src/rules/engine_tests.rs::each_checkout_is_answered_with_its_own_rules`

### Every reader of a rule's patterns agrees on what matched

`uze-core`'s matcher and the engine's translation are proven against one
shared table, under every `awk` the machine has, and the dialect is the
intersection Antigravity measured: a pattern opens with `**/` or names a
file, and anything else is refused rather than delivered to some harnesses.

> `crates/uze-core/src/project/rules/tests.rs::every_row_of_the_shared_dialect_table_holds`
> `crates/uze-integrations/src/rules/engine_tests.rs::the_engine_answers_the_shared_glob_table_under_every_awk_here`

### Every reader of `.agents/rules.json` registers the same rules

`uze-core`'s discovery and the engine read the manifest as Antigravity
measured it: each entry's path relative to the checkout root, a folder's
immediate `*.md`, `include_only` and `exclude` relative to the entry, a file
registered twice one rule, and nothing at all from a manifest that does not
parse. One shared table of checkouts holds both readers to the same rules in
the same order.

> `crates/uze-core/src/project/rules/tests.rs::every_case_of_the_shared_manifest_table_holds`
> `crates/uze-integrations/src/rules/engine_tests.rs::the_engine_reads_the_manifest_as_the_rust_model_does`
> `crates/uze-core/src/project/rules/tests.rs::a_manifest_that_does_not_parse_adds_nothing_and_is_reported`

### A checkout is handed rules by level, and nothing is written in it

A rule from outside a checkout has one reason to be there. A dots' rules,
its own and those of the plugins it declares, reach the dots' directory and
its projects. The rules of the plugins a person added themselves reach every
checkout of no dots, and none of one. A plugin nobody added brings its
rules to neither. All of them are read where they are kept, through the record
`state/clones.json`; a record that is missing, unreadable or of a newer build,
and a clone two dots claim, mean the checkout's own rules alone. One shared
table of checkouts holds the engine and the Rust reader to the same answer.

> `crates/uze-integrations/src/rules/engine_tests.rs::the_engine_hands_over_what_the_rust_readers_say_beside_the_checkouts_own`
> `crates/uze-integrations/src/rules/engine_tests.rs::a_worktree_is_handed_what_its_clone_is`
> `crates/uze-dots/src/clones/rules.rs::a_checkout_is_handed_what_the_shared_table_says`
> `crates/uze-dots/src/clones/rules.rs::what_is_installed_and_removed_moves_the_rule_folders`
> `tests/project/handed_rules.rs::a_persons_plugin_reaches_every_checkout_of_no_dots`
> `tests/project/handed_rules.rs::a_plugin_nobody_named_reaches_no_lone_checkout`
> `tests/project/handed_rules.rs::a_dots_projects_get_its_rules_and_none_of_the_persons`
> `tests/project/handed_rules.rs::a_plugin_added_to_a_dots_reaches_its_projects_at_once`
> `tests/project/handed_rules.rs::a_record_that_does_not_read_costs_an_install_nothing`

### A launch carries the rules its harness asks no engine for

Antigravity reads a checkout's rules itself and applies no glob rule. The
directory UZE adds to its launch holds the always-on and on-demand rules from
outside the checkout, as files written again each time, and two hooks for the
glob ones: one asks the same engine after a tool call and keeps the answer by
conversation, the other hands it over whole before the next model call. A hook
that fails answers nothing and the call goes on.

> `crates/uze-integrations/src/antigravity/agent_context/rules.rs::the_rules_from_outside_are_files_written_again_at_each_launch`
> `crates/uze-integrations/src/antigravity/agent_context/rules.rs::the_call_after_a_write_is_given_the_matching_rules_once`
> `crates/uze-integrations/src/antigravity/agent_context/rules.rs::answers_wait_together_for_their_own_conversations_next_call`
> `crates/uze-integrations/src/antigravity/agent_context/rules.rs::the_notes_and_the_rules_share_one_file`
> `crates/uze-integrations/src/antigravity/agent_context/rules.rs::an_engine_that_fails_or_a_payload_it_does_not_know_hands_over_nothing`

### A plugin's rules are copied only into a project that declares it

A package's `rules/` rides no machine-wide envelope on any harness, and a
machine install writes into no project. Only declaring the plugin writes its
rules in a project, as byte-identical copies in a folder of the plugin's
own, `.agents/rules/<plugin>@<market>/<rule>.md`; nothing is written into the
project's own rules or another plugin's folder. Where a project holds the
copies, they are what its agents read, and the installed plugin's are left out.

> `tests/project/plugin_rules.rs::rules_land_byte_for_byte_in_the_declaring_project_only`
> `tests/project/plugin_rules.rs::a_machine_install_writes_into_no_project`
> `crates/uze-core/src/project/rules/plugin/tests.rs::install_writes_byte_for_byte_and_never_touches_the_projects_own_rule`
> `crates/uze-integrations/src/claude/generate.rs::the_envelope_is_the_package_minus_what_is_not_portable`

### A drifted plugin rule copy is never overwritten

A copy is judged against the plugin installed on this machine, and nothing
is fetched to judge one: where the plugin is not installed, its copies are
reported unverified. A copy that differs is somebody's edit or another
revision's, and nothing in a clone says which, so install, update and remove
name it and leave it byte for byte. Only an update on the machine that held
the revision a copy matches carries it to the new one. A link at a copy's
path is never written through, and only a missing copy is written back.

> `tests/project/plugin_rules.rs::a_hand_edit_survives_install_and_a_deleted_copy_is_restored`
> `tests/project/plugin_rules.rs::an_update_refuses_to_overwrite_or_remove_a_drifted_copy`
> `tests/project/plugin_rules.rs::a_clone_without_the_plugin_has_unverified_copies_until_it_is_installed`
> `crates/uze-application/src/application/project_environment/tests.rs::the_copies_are_judged_against_the_installed_plugin_wherever_it_moved`
> `crates/uze-core/src/project/rules/plugin/tests.rs::a_copy_that_is_a_link_is_never_written_through`

### UZE owns its entries of `.agents/rules.json`, never the file

The folder a plugin's rules are copied to is registered by one entry UZE
writes, added before the first copy and taken back once the folder holds
nothing. Every other entry and key is written back unchanged and in order, a
folder the operator registered is left as they wrote it, a manifest that
does not parse is never written and no copy that needs it is made, and the
manifest goes once nothing else is left in it.

> `crates/uze-core/src/project/rules/manifest/tests.rs::the_operators_entries_and_keys_are_written_back_in_their_order`
> `crates/uze-core/src/project/rules/manifest/tests.rs::a_manifest_that_does_not_parse_is_never_written`
> `crates/uze-core/src/project/rules/manifest/tests.rs::a_folder_the_operator_registered_is_left_as_they_wrote_it`
> `tests/project/plugin_rules.rs::the_operators_entries_are_kept`
> `tests/project/plugin_rules.rs::an_unreadable_manifest_is_never_written`
> `tests/project/plugin_rules.rs::removing_the_last_plugin_takes_its_entry_back`

### A generated file is never written through a link

A link at the path of a file UZE generates (an agent definition) is someone
else's, dangling or not: it is a conflict, and the file is created with
create-new semantics so a link that appears after the check is refused too.

> `crates/uze-core/src/delivery/exposure.rs::a_link_at_a_generated_path_is_a_conflict_and_is_never_written_through`

### A blocked mutation says so in the exit status

`Blocked` means nothing was removed or updated, so `uze remove <plugin> -m` and
`uze update -m` render the report and then exit non-zero — in both text
and JSON. A caller chaining `uze remove x -m && uze add y -m`
must not run the second half after the first did nothing.

> `tests/cli/machine.rs::a_blocked_removal_reports_and_fails`
> `tests/cli/machine.rs::a_blocked_update_reports_and_fails`

### An update that fails leaves the plugin installed

The removal is what makes an update destructive, so everything that can
refuse without needing the removed state refuses before it: re-resolving,
materializing, the trust question, and preparing the detected harnesses.
What genuinely cannot be asked first — the ingest, and the environment the
new revision composes — runs with the previous revision's bytes kept aside,
and a failure puts them back: bytes, registration and attachments, reported
as blocked. A Git- or path-sourced plugin has nothing on the machine that
would heal it otherwise.

> `crates/uze-application/src/application/tests.rs::an_update_a_harness_refuses_removes_nothing`
> `crates/uze-application/src/application/tests.rs::an_update_that_fails_after_the_removal_puts_the_revision_back`

---

## The command line's edges

### The updater fetches from the release page and nowhere else

`self_update` downloads a binary and renames it over the one in `PATH`, so
its download root is a constant. `UZE_BASE_URL` is `install.sh`'s testing
override and is honoured only by a debug build: were it a runtime input, an
environment variable would choose which binary a person runs from then on,
and the checksum could not tell, since `SHASUMS256.txt` comes from the same
root.

> `src/self_update.rs::tests::an_untrusted_base_url_is_ignored`

### Nothing a release names is unpacked before its signature verifies

The fixed origin proves where the bytes came from, not who published them.
`SHASUMS256.txt` must carry a signature by the release key the binary was
built with (`release-signing.pub`, the same line `install.sh` and
`install.ps1` carry), verified by the system's own `ssh-keygen` under the
`uze-release` namespace before the checksum is read, and a missing
signature, a stranger's, one made for another purpose, or a build that
carries only the placeholder all install nothing. A release's version is
refused unless it is spelled as one (`MAJOR.MINOR.PATCH[-PRERELEASE]`, no
build metadata), because it becomes a directory and a URL, and the
background pass installs a release only once it has been the latest for a
day.

> `src/self_update.rs::tests::the_checksums_count_only_when_the_release_key_signed_them`
> `src/self_update.rs::tests::an_unsigned_release_is_never_unpacked_or_installed`
> `src/self_update.rs::tests::the_installers_carry_the_key_the_binary_is_built_with`
> `src/self_update.rs::tests::a_version_becomes_a_path_only_when_it_is_spelled_as_a_release`
> `src/self_update.rs::tests::a_release_is_installed_in_the_background_only_once_it_has_settled`
> `tests/scripts/installer-test.sh` (unsigned and forged releases refused)

### A system tool is run by its path, and `curl` reads nothing but its arguments

`uze_platform::tools::system` names a program inside the system's own
directories (`/usr/bin`, `/bin`, NixOS's system profile; on Windows the
directory `GetSystemDirectoryW` answers), never a bare name `PATH` would
resolve. Every download through `tools::curl` passes `-q` first (no
`.curlrc`), pins HTTPS for the request and its redirects, and runs without
the `CURL_*` settings and `SSLKEYLOGFILE`. The proxy variables and the CA
bundle are kept so a corporate proxy still works: what an install trusts
is the release signature, not the transport.

> `crates/uze-platform/src/tools.rs::tests::a_system_tool_is_named_by_its_path_never_looked_up_on_path`
> `crates/uze-platform/src/tools.rs::tests::curl_reads_no_configuration_file_and_speaks_only_https`
> `crates/uze-platform/src/tools.rs::tests::curl_runs_without_its_settings_but_keeps_the_proxy_and_ca`
> `crates/uze-integrations/src/opencode/distribution.rs::tests::a_download_is_the_system_curl_reading_no_configuration`

### Ordinary shell usage is never a panic

A closed pipe (`uze doctor | head -3`) ends the process at `SIGPIPE`, and an
argument that is not UTF-8 is clap's error to report — neither is an exit
101 with a panic message.

> `tests/cli/grammar.rs::a_reader_that_leaves_ends_the_command_quietly`
> `tests/cli/grammar.rs::a_non_utf8_argument_is_refused_rather_than_panicked_on`

### No credential reaches the trace

A marketplace or plugin source may carry userinfo (`https://user:token@…`),
and the command span is appended to the journal and exported over OTLP. The
argument line is redacted before it is recorded.

> `src/telemetry.rs::tests::a_credential_in_the_argument_line_never_reaches_the_trace`

---

## Prompt history (ADR-038 companion)

### A prompt is recorded only when its reconstruction is trustworthy

UZE forwards keystrokes to a PTY whose line editor it cannot observe, so the
submitted text is reconstructed client-side. Anything that could rewrite the
line invisibly — history recall, completion, an escape, a control chord —
discards the reconstruction instead of persisting a prompt the user never
typed. The history is a navigation aid, never a record of a session.

> `src/ui/orchestrator/tests/prompt_buffer.rs::history_recall_discards_the_reconstruction`
> `src/ui/orchestrator/tests/prompt_buffer.rs::a_control_or_alt_chord_discards_the_reconstruction`

### Prompt text is owner-only, kept per project, read and deleted per agent

Each project keeps its own append-only file; one project can never evict
another's entries, the file and its directory are `0600`/`0700`, an agent
lists only the prompts it was given, and `prompt_history::clear_agent`
forgets one agent's prompts and keeps every other's.

> `crates/uze-workspace/src/prompt_history.rs::tests::history_is_owner_only`
> `crates/uze-workspace/src/prompt_history.rs::tests::each_workspace_keeps_its_own_history`
> `crates/uze-workspace/src/prompt_history.rs::tests::each_agent_lists_only_its_own_prompts`
> `crates/uze-workspace/src/prompt_history.rs::tests::clearing_an_agent_keeps_the_others_and_tolerates_absence`

---

## The workspace client (ADR-038 companion)

### Nothing the workspace client draws waits on a repository

Every Git read the workspace makes — the tab strip's badge, the sidebar's
commit timeline, a commit's account, the changes overlay and its per-file
diff — runs on a thread of its own and answers through a channel. So does
placing a new agent, which is `git worktree add` plus the project's link
materialization and its `setup` command, and so is slot reconciliation,
which rewrites the task store and collects garbage.

The client used to read Git inline: `refresh_git_badge` ran inside the
`dirty` branch immediately before `terminal.draw`, and selecting a file in
the overlay loaded and highlighted its diff from the key handler. On an
ordinary repository `git status --untracked-files=all` outlasts several
frames, which made that a stalled UI by construction rather than by
accident.

Three rules hold it: the render and input halves of the client may not
name the extension host at all, nor build an application of their own
through `tui_application` — the other way into the domain, by which
finishing and discarding a preserved task ran `git worktree remove` and a
recursive directory removal on the thread that draws — and in the file
they are driven from every mention of the host is inside a
`thread::spawn`.

> `tests/architecture/layering.rs::architecture_rules_hold` ("drawing the workspace reaches nothing")
> `tests/architecture/layering.rs::architecture_rules_hold` ("drawing the workspace reaches nothing, by any name")
> `tests/architecture/layering.rs::the_workspace_client_reaches_for_git_only_from_a_thread`
> `src/ui/orchestrator/tests/declared.rs::a_hosted_engines_jobs_run_off_the_frame_and_answer_it`
> `src/ui/orchestrator/tests/tasks.rs::discarding_a_preserved_task_is_asked_for_rather_than_done_on_the_keystroke`

### An answer that arrives late is dropped, never drawn

Every background read is tagged with the question it answers — the
checkout, the commit hash, the placement the viewer was at. A read whose
question the viewer has since moved past releases its key and is
discarded; it is not wrong, it is no longer what is being asked. This is
what makes an unbounded read safe to start from a keystroke.

> `crates/uze-extensions/src/review/tests.rs::a_diff_read_for_a_file_no_longer_selected_is_dropped`
> `src/ui/orchestrator/tests/timeline.rs::a_commit_account_arrives_only_for_the_row_last_clicked`

### Every background read answers, and the answer is what releases its key

A reservation is taken before a read starts and released when its answer
lands, so a read that ends in silence — the application would not open,
the repository was removed under the agent, the work panicked — leaves
that feature reserved for the rest of the session. Every answer therefore
carries the key it was reserved under rather than only the data it found,
every spawned read answers on every path, and the work is run so that a
panic still produces the "nothing found" answer the absorber already
draws.

> `src/ui/orchestrator/tests/delivery.rs::a_delivery_that_answered_nothing_still_gives_the_task_back`
> `src/ui/orchestrator/tests/attach.rs::a_terminal_runtime_that_went_away_is_said_rather_than_waited_on`

### An extension describes every surface it has, including a sidebar section

`view::View` was never the whole contract: the commit timeline was drawn
by hand from the extension's raw data, which put the palette, the eliding
and the hit rectangles on the host's side of a boundary whose whole point
is that they are not there. A section is now `view::Section`, drawn by
`extension_view::render_section` like any other extension surface, and its
hits come back as `ExtensionHit` tagged with the slot the surface stands
in, so "row 3 was clicked" cannot be confused between a file list and a
list of commits.

> `src/ui/orchestrator/tests/timeline.rs::the_timeline_speaks_only_the_extensions_vocabulary`
> `crates/uze-extensions/src/code/tests.rs::the_timeline_section_names_meaning_rather_than_colour`

### Every extension is hosted through the one contract

The built-ins and the extensions installed stand in the same slot
map and are spoken to through the same `contract::Extension`: the host
opens, closes, scrolls and hands gestures to a slot, never to a type it
knows by name. What an extension needs read is a `Job` it hands over, run
off the drawing thread with the workspace's `Host` and answered back to
the extension that asked, its fallback answered if the thread dies. Where
a built-in's section has a place of its own in the sidebar, the host keeps
the place and the budget; what the section holds and what its rows mean
are still the extension's. The one built-in with no surface, `bits`,
has no engine either: it is how the host draws an agent row, so the host
asks its switch and draws the poses it answers as data, and switched off
the row is the one before the creatures.

> `src/ui/orchestrator/tests/declared.rs::a_hosted_engines_jobs_run_off_the_frame_and_answer_it`
> `src/ui/orchestrator/tests/extensions.rs::opening_the_code_surface_lists_its_tree_as_jobs`
> `src/ui/orchestrator/tests/extensions.rs::opening_the_architect_reads_its_artifacts_as_a_job`
> `src/ui/orchestrator/tests/extensions.rs::the_spec_summary_is_counted_as_a_job_for_the_checkout_in_front`
> `src/ui/orchestrator/tests/timeline.rs::the_timeline_is_read_as_a_job_and_a_commit_asks_for_its_account`
> `src/ui/extension_switch.rs::tests::every_extension_owns_an_action_that_opens_it_or_is_a_presentation`
> `src/ui/orchestrator/tests/agents.rs::without_the_bits_agents_sit_where_they_did_before_the_creatures`

### Slot lifecycle is the application's, not the client's

Which pane sits in which checkout is a client fact. What that *means* for
a task — that several paths of one repository reconcile once, that a
release precedes the collection acting on it, that only removals which
cannot lose work are taken, and that a directory a pane is still in is
never collected or reused whatever its record says — is domain, and a
caller getting the order wrong hands one agent's slot to another.

> `tests/acceptance/engine.rs::one_reconciliation_pass_answers_a_repository_once_however_it_is_named`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::a_delivered_tasks_slot_stays_its_agents_while_a_pane_sits_in_it`

### A task document this build cannot read never stops the project

The document declares a schema version, and that version is read *before*
the document — out of the one shape every version of it shares. Every
field of a `Task` is required, so a strict parse of an older document
fails with `missing field ...` before the version guard can look at it:
the guard was dead for exactly the case it exists for, and what the
operator saw was a parse error about a file they never wrote.

A document this build cannot read — an older schema, a hand edit,
corruption — is then set aside rather than refused. It used to fail every
mutation of the project, which is every way an agent is created,
delivered or reconciled: the product was unusable in that repository with
no way back from inside it. The bytes are kept beside the document they
came from, the record starts again from empty, and the same pass adopts
every checkout Git still registers, so what is lost is UZE's own labels
and publication records and never the work.

The judgement is only ever made under the mutation lock, because that is
what separates "unreadable" from "read while somebody was publishing it".

> `crates/uze-workspace/src/task.rs::tests::an_older_schema_is_named_by_its_version_rather_than_by_a_missing_field`
> `crates/uze-workspace/src/task.rs::tests::a_document_this_build_cannot_read_is_set_aside_rather_than_refused`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_unreadable_document_never_stops_an_agent_being_created`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_document_that_cannot_be_read_is_recovered_from_and_said`

### One task document, one writer at a time

Evaluation, delivery, placement and occupancy reconciliation are four
threads of the client, each reading the project's task document, changing
it and writing it back. The write is atomic, which is not the same as the
pair being one operation: the later writer used to erase the other's
record, so a delivered task came back `Ready` and the next tick offered to
push and open its request a second time, and a placed agent's row could
vanish while its slot stayed taken. Every mutation now runs inside
`task::locked`, which holds the document across the whole read-modify-write.

That lock is the **outer** one: everything under it speaks to Git, and Git
serializes itself under `uze_git`'s repository write lock. Nothing unbounded
belongs inside it — a placement runs the project's `setup` after the lock is
released, and a delivery runs the project's gate and its pushes between two
takes of it.

A mutation that could not be written is never reported as having happened:
a delivery carries the reason in `DeliveryReport::warnings`, and a placement
whose task could not be recorded gives the slot back and answers with an
error, starting nothing.

> `crates/uze-workspace/src/task.rs::tests::overlapping_mutations_do_not_erase_each_other`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_evaluation_that_overlaps_a_delivery_does_not_erase_it`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_delivery_that_could_not_be_recorded_says_so`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_placement_that_could_not_be_recorded_gives_the_slot_back`

### A delivery holds the document to claim its task and to record it, never while it works

A delivery runs the project's gate — thirty minutes, by its own bound —
and then a fetch, a push or a merge, none of which the document knows
anything about. Held across all of it, one delivery froze every other
mutation of every other task in the project for the full two-minute
timeout, and `flock` names no holder, so the failure could not even say
who. So the document is taken to mark the task `Integrating` and released,
and taken again to write the outcome onto the record only while it is
still the one that was claimed. `Integrating` is what the other passes
already read as "a delivery owns this": the evaluation skips it and so
does the release of abandoned tasks, so a pass that overlaps a delivery
neither reports the task as ready nor writes back the state it read before
the delivery began. It means that only while a delivery is running: the
project's delivery lock is held from the claim to the record, and a task
found `Integrating` with that lock free names a delivery that died — killed
during its gate, its outcome unwritten — and is evaluated again, so its
checkout is not kept for good. The same rule covers the evaluation's one question
that leaves the machine — the `git ls-remote` behind an open request is
asked with the document unlocked and adopted under it, onto the record it
was asked about.

A delivery that could not claim its task answers with a report naming the
reason, never with nothing: an empty answer is what the client renders as
"nothing ready", which is the one thing a press on a visible, ready task
does not mean.

Following the target never waits for a delivery's write lock, and states
are drawn before the remote is asked about requests, so a slow `pre-push`
or `git ls-remote` never holds the status back.

> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_gate_that_runs_long_does_not_hold_the_tasks_document`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_delivery_that_could_not_claim_its_task_says_why`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_task_a_running_delivery_claimed_is_left_alone`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_task_whose_delivery_died_is_evaluated_and_released_again`
> `crates/uze-workspace/src/landing/tests.rs::following_the_target_never_waits_for_a_write_in_progress`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::states_are_read_before_the_remote_is_asked_about_requests`

---

## Official marketplace (M3, ADR-032)

### The repository is the official marketplace

`marketplace.json` + `plugins/**` at the repo root answer "which plugins
exist, and where" — the same contract a Git or local marketplace root would
satisfy. `uze-core::acquisition::marketplace` reads that contract; it holds
no opinion on how the directory reached local disk.

> `crates/uze-core/src/package/acquisition/marketplace.rs::tests::two_distinct_plugins_resolve_independently_with_no_special_casing`

### Store, Engine, Router and every Integration stay marketplace-neutral

None of them import `acquisition::marketplace` or its types.

> `tests/projection/naming.rs::store_engine_router_and_integrations_stay_marketplace_neutral`

### Adding a plugin to the marketplace needs no Rust change

Resolution is generic over plugin content: files + one `marketplace.json`
entry, nothing more.

> `crates/uze-core/src/package/acquisition/marketplace.rs::two_distinct_plugins_resolve_independently_with_no_special_casing`

### Default plugins are policy, not marketplace fact

`bootstrap::DEFAULT_PLUGIN_IDS` names which marketplace plugins install on a
fresh `UZE_HOME`; the marketplace itself may offer more.

> `crates/uze-application/src/application/tests.rs::bootstrap_installs_exactly_the_default_policy_and_is_idempotent`

### Bootstrap installs; it never silently updates

`ensure_default_plugins` — run before every CLI dispatch, including
read-only commands — only installs a default plugin that is absent. An
already-installed plugin's content is never rewritten as a side effect of a
diagnostic command.

> `crates/uze-application/src/application/tests.rs::bootstrap_never_mutates_an_already_installed_default_plugin`
> `crates/uze-application/src/application/tests.rs::read_only_bootstrap_leaves_store_state_byte_identical_on_repeat`

### A newer snapshot is reported, never silently applied

`PluginSummary::update_available` is a pure read (a scratch-directory
comparison, discarded before returning); acting on it is a separate,
explicit `update_plugin` call. Every CLI dispatch — `doctor`/`list`
included — stays on the reporting side of that line.

> `crates/uze-application/src/application/tests.rs::bootstrap_never_mutates_an_already_installed_default_plugin`

### A project's built-in plugins follow the binary that runs

A project declares the official marketplace's plugins under `uze` with no
source. Bytes another build left on the machine are replaced by the running
binary's on install and on update, and reported as updated: the binary is
the only source, and the project records no version of it. The bundled `uze`
plugin is never declared.

> `tests/lifecycle/manifest.rs::a_built_in_plugin_installs_from_the_manifest_alone`
> `tests/lifecycle/manifest.rs::a_built_in_plugin_follows_the_binary_it_runs`
> `tests/lifecycle/manifest.rs::adding_the_bundled_plugin_declares_nothing`

### A managed reference that resolves to nothing is adopted, not preserved

A reference occupying the name a capability needs is judged by whether it
resolves. One that resolves to nothing carries no capability into the
harness, so preserving it protects no work and blocks the attachment
permanently — which is what a UZE-owned target that moved leaves behind on
every machine that had one. Absence is the only ground: a target that
cannot be read for any other reason is preserved, because UZE cannot tell it
apart from one that resolves.

A name something else still holds stops that capability and no other. The
package is installed before delivery begins, so raising it as the command's
failure reported total failure over partial work.

> `crates/uze-core/src/delivery/exposure.rs::tests::attach_adopts_a_reference_whose_target_no_longer_exists`
> `crates/uze-core/src/delivery/exposure.rs::tests::attach_preserves_a_reference_somebody_repointed_at_their_own_content`
> `crates/uze-core/src/delivery/exposure.rs::tests::attach_preserves_a_reference_whose_target_cannot_be_read`
> `tests/projection/skill_roots.rs::a_name_somebody_else_holds_blocks_its_own_capability_and_no_other`

### A linked marketplace follows a working tree, on this machine only

A marketplace linked to a checkout on this machine is read from that
checkout: its content is what Git does not ignore — tracked, plus written
and not yet committed — so an edit reaches every harness with no commit
behind it, and an editor's temporary file never does.

The project goes on declaring the marketplace's own source, which is what a
collaborator can reach: such a package's provenance resolves to a path rather
than a commit, and nothing of it is written into the project. UZE performs no Git on the
checkout: the operator's branch and uncommitted work stay theirs.

An update that takes a changed working tree into the Store says so, in
project and machine scope alike, and names the checkout: an ingest reported
as "held" left the next update calling the edit "already current".

> `tests/lifecycle/manifest.rs::a_linked_marketplace_follows_the_checkout_and_the_project_declares_its_source`
> `tests/cli/machine.rs::a_machine_update_of_a_linked_edit_says_it_moved_from_the_working_tree`
> `crates/uze-core/src/package/acquisition/mirror.rs::linked_tests::a_file_the_checkout_ignores_is_not_package_content`
> `crates/uze-core/src/package/acquisition/mirror.rs::linked_tests::a_file_written_and_not_yet_committed_is_package_content`

### Install adds what is missing; only update moves what is there

A machine holds one revision of each plugin for every project, so `uze
install` installs a declared plugin the Store lacks, at the `ref:` declared,
and leaves one it holds at whatever revision it is. `uze update` is the
command that moves it, and it replaces rather than installs again, because
the Store is idempotent by origin and a marketplace's url and ref do not
change between revisions. Neither writes what was resolved into the project.

A marketplace this machine cannot reach by declaration is skipped and named
rather than failing the command, so a contributor gets the half that is
reachable.

> `tests/project/consumer.rs::install_leaves_an_older_revision_where_it_is_and_update_moves_it`
> `tests/project/consumer.rs::a_machine_that_lacks_a_plugin_installs_what_the_declared_ref_names_now`
> `tests/project/consumer.rs::a_machine_update_moves_a_plugin_a_project_brought`
> `tests/lifecycle/manifest.rs::an_unreachable_marketplace_is_skipped_and_named_and_the_rest_installs`
> `tests/lifecycle/manifest.rs::updating_a_plugin_this_project_does_not_declare_writes_nothing`

### A declared `ref:` is the pin, on every road that moves a plugin

A plugin installed for a project carries the `ref:` it was declared at, and
every update of it on this machine, the background one included, resolves
that ref: a full commit holds it, and a branch or a tag is followed to what it
names now. One declared at no ref is recorded at the default branch and follows
it, whatever ref this machine registered the marketplace at. Only a package
nothing declared, or one a release before the record installed, follows the
registered ref, and a project registering a marketplace registers its
repository, not its `ref:`.

A machine holding a plugin from another repository, or at another ref, than
the project declares keeps it: install and status name both, offline, and
the person settles it.

> `tests/lifecycle/declared_ref.rs::a_tag_and_a_commit_hold_a_plugin_through_every_update_of_this_machine`
> `tests/lifecycle/declared_ref.rs::a_branch_is_followed_by_this_machine_and_the_default_branch_is_not`
> `tests/lifecycle/declared_ref.rs::a_tag_moved_at_its_source_is_followed`
> `tests/lifecycle/declared_ref.rs::a_marketplace_declared_at_no_ref_follows_the_default_branch_whatever_was_registered`
> `tests/lifecycle/declared_ref.rs::a_package_with_no_recorded_ref_follows_the_registry_until_the_project_updates_it`
> `tests/lifecycle/declared_ref.rs::a_plugin_kept_at_another_ref_is_named_and_left_until_it_is_updated`
> `tests/lifecycle/declared_ref.rs::a_plugin_held_from_another_source_is_named_with_both`
> `tests/lifecycle/declared_ref.rs::an_add_takes_the_projects_ref_and_never_moves_what_is_installed`

### Automatic update never asks a remote whether to act, and never grants trust

`auto_update` — the one caller of `Plugins::update` that no person typed,
run when the client opens — acts only on a package *already established* as
behind. Establishing that is a local read: the commit a package was
installed at against the head its marketplace's mirror last recorded. So no
package is ever fetched to find out whether it needs fetching, and the
CLI's read-only dispatch path, which never calls this, still reaches no
remote.

It runs under `NoTrustAuthority`, so a revision introducing executable
capability the installed one did not have is reported and left for an
explicit confirmation rather than applied.

Acquisition happens outside the mutation lock, which covers only the write:
held across a remote, one background update would refuse the operator's own
command — and every mutating action inside the client itself.

> `crates/uze-application/src/application/tests.rs::auto_update_applies_a_pending_official_snapshot_update`
> `crates/uze-application/src/application/tests.rs::auto_update_never_fetches_to_find_out_whether_there_is_an_update`

### A default plugin crossing the trust boundary is never installed silently

`PackageSource::Embedded` crosses the trust boundary like `Git`; a
non-interactive bootstrap authority (`NoTrustAuthority`) refuses rather than
granting, even for the official marketplace.

> `crates/uze-application/src/application/tests.rs::a_default_plugin_that_would_cross_the_trust_boundary_is_not_installed_silently`

---

## Portable Hook delivery (ADR-033, ADR-040)

### Hook semantics are assessed per event/effect, never by event names alone

A `Stop` hook is never represented as a tool callback (on OpenCode it is the
end-of-turn bus event), and an `ask`/`transform` effect never attaches where
the target cannot preserve it (Codex takes no `ask`); a degraded or
unsupported route states the exact loss.

> `tests/integrations/hooks.rs::compatibility_is_semantic_and_never_fabricates_a_stop_equivalence`
> `tests/integrations/hooks.rs::transform_is_delivered_where_the_harness_takes_a_rewrite`

### A rewrite is the complete input, chained, and closes when it fails

A `transform` handler answers with the call's complete input on stdout; the
next handler of the group reads that rewrite, the harness receives the last
one in its own dialect, and an answer that is not one JSON object closes the
call like a `deny`.

> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_rewrite_reaches_the_next_handler_and_the_harness`
> `crates/uze-integrations/src/hooks/opencode_runtime_tests.rs::a_rewrite_replaces_the_input_the_tool_runs`

### A closed group never fails open

A `deny`, `ask` or `transform` group whose context cannot be built, whose
handler cannot run or answer, or whose decision cannot be encoded refuses
the call in the harness's own dialect. No `HOOK_*` value larger than an
environment string may be is exported (a program could no longer start,
the wrapper's own included); the reason is replaced by a constant rather
than left out of the decision; a handler's answer is collected in a fresh
directory only the user can enter, and with none the group closes. On
OpenCode a denial is enforced where the input is seen, so a tool that asks
for no permission is refused too, and a handler's deadline ends its whole
process group. `${PLUGIN_ROOT}` reaches a handler line as one literal word
wherever the author placed it.

> `crates/uze-integrations/src/hooks/wrapper_tests.rs::an_input_too_large_for_the_environment_follows_the_groups_effect`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_reason_that_cannot_be_encoded_still_denies`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_denial_that_cannot_be_written_exits_with_the_blocking_status`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_handler_s_output_is_collected_in_a_private_directory`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_package_root_with_a_space_reaches_the_handler_as_one_word`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_handler_cannot_reach_the_harnesss_stdout`
> `crates/uze-integrations/src/hooks/opencode_runtime_tests.rs::a_denial_refuses_a_tool_that_never_asks_for_permission`
> `crates/uze-integrations/src/hooks/opencode_runtime_tests.rs::an_input_too_large_for_the_environment_closes_a_deny_group`
> `crates/uze-integrations/src/hooks/opencode_runtime_tests.rs::a_handler_s_children_do_not_outlive_its_deadline`
> `crates/uze-platform/src/shell.rs::a_substituted_value_is_read_back_literally_wherever_it_sits`

### A delivered hook runs without the packager

The harness invokes a wrapper vendored in the delivered artifact, never the
`uze` binary, and nothing in that artifact names the packager. The wrapper
is a per-harness constant written into each package's build at the reserved
`hooks/uze-exec`: every entry names its own package's copy, inspection
checks it beside the entry, and it leaves with the build, never with an
entry. Where no wrapper template covers the platform, nothing is attached
at all (see below).

> `tests/integrations/hooks.rs::the_generated_wrapper_is_owned_alongside_the_entry_it_serves`
> `tests/integrations/hooks.rs::reinstalling_replaces_a_previous_packager_entry_and_leaves_foreign_ones`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::the_wrapper_is_one_byte_identical_file_per_harness`
> `crates/uze-integrations/src/hooks/tests.rs::a_wrapper_that_lost_its_executable_bit_is_drift_and_is_repaired`
> `crates/uze-integrations/src/hooks/tests.rs::each_build_carries_its_own_wrapper_and_an_entry_leaves_it_to_the_build`
> `tests/integrations/hooks.rs::an_unreadable_ledger_leaves_the_shared_wrapper_where_it_is`

### One vocabulary drives matchers, wrappers and handlers

Each alias names the portable fields it guarantees; each harness names the
tool it matches and the native input field each portable field is read
from. A matcher intercepts every native name its alias binds, a handler
receives the same `HOOK_*` values on every harness that delivers the hook,
and a `native:` tool yields raw input only.

> `crates/uze-integrations/src/hooks/tests.rs::every_alias_is_bound_on_every_harness_and_carries_its_portable_fields`
> `crates/uze-integrations/src/hooks/tests.rs::a_renamed_vendor_tool_still_normalizes_to_its_alias`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_native_tool_the_vocabulary_does_not_bind_carries_raw_input_only`

### Hook delivery is receipt-owned and content-identity safe

Merging adds only the exact rendered entry; inspection compares that exact
content; removal refuses drift and preserves foreign hooks, plugins,
entries, and ordering — and a UZE-created file holding nothing but UZE's
own entry is cleaned up when the last entry goes. A merge into a JSON
config the *user* owns re-emits the document with their own key order
intact, so one attached hook does not reshuffle a hand-organised file.

> `tests/integrations/hooks.rs::claude_merges_into_settings_json_preserving_foreign_content`
> `tests/integrations/hooks.rs::foreign_codex_hooks_survive_attach_and_detach`
> `crates/uze-integrations/src/hooks/tests.rs::drift_blocks_removal_and_an_empty_file_is_removed`
> `crates/uze-integrations/src/hooks/tests.rs::a_merge_keeps_the_users_own_key_order`
> `crates/uze-integrations/src/shared/json_config.rs::a_write_keeps_the_users_own_key_order`

### A package's hooks attach once per harness, idempotently

Re-attach never duplicates; an update replaces the previous version of the
same group instead of stacking it; OpenCode's hook document is
package-scoped and regenerates from the receipt set, and it is read by the
one runtime plugin, single-sourced (the auto-discovered global plugin
directory, never a second `plugin` config entry), which runs every
package's groups in one pass and refuses every call while a document
cannot be read.

> `tests/integrations/hooks.rs::an_update_replaces_the_previous_version_of_the_samed_group`
> `tests/integrations/hooks.rs::opencode_bridge_is_package_scoped_and_regenerates_across_groups`
> `crates/uze-integrations/src/hooks/opencode_runtime_tests.rs::every_packages_observers_see_the_real_call_a_later_package_denies`
> `crates/uze-integrations/src/hooks/opencode_runtime_tests.rs::an_unreadable_document_refuses_every_call`

### The generated wrapper never silently weakens a safety hook

A handler answers with its exit code: `0` allows, `3` denies with the reason
on stderr. A failure to start, a timeout, and any other exit are fail-open
for observational hooks and fail-closed (a deny) for a declared
deny/ask/transform effect; the first deny stops later handlers, whatever
order the harness itself would have used. The wrapper's own dependency
(`jq`) follows the same rule. A deny is translated into the harness's own
blocking contract (its decision document plus exit 2 on the command-hook
harnesses) — internal exit codes never leak outward, because any other
non-zero exit is a non-blocking error there. This holds for every command
shape the ABI allows: a `sh <script> --flag` invocation, a relative path,
because a handler's `command` is a shell command line run from the package
root. Each handler is bounded by the timeout its own author declared, not by
a fixed default and not by the harness's backstop: past it the handler and
everything it started are stopped — `TERM`, then `KILL` a second later, the
second pass reaching what ignored the first — and the group's effect decides.

The same rule covers everything that decides *before* a handler runs. A
harness payload the wrapper cannot parse and a package root that is gone are
both failures resolved by the group's effect, never a quiet allowance: an
unreadable payload would leave every `HOOK_*` variable empty, so a guard
written the documented way would see nothing and allow, and a missing root
would run the author's relative commands from whatever directory the harness
happened to be in — the user's own checkout. The reason a harness is handed
is bounded, so a handler that writes megabytes to stderr is still a decision
and not a document the harness has to parse.

What the wrapper answers for every recorded fixture — the native decision
document, the exit status and the reason — is a golden per harness, taken
from the in-binary runtime that used to be the second implementation of this
contract, before it was removed (ADR-040, amended).

> `crates/uze-integrations/src/hooks/wrapper_tests.rs::the_wrapper_answers_every_fixture_as_recorded`

A deny, ask or transform group also fails closed when the wrapper itself
never runs — deleted, unexecutable, or past the harness's own timeout —
wherever the harness's entry can say so: Claude Code's entry carries
`onFailure: "block"` (2.1.295), and Antigravity blocks a call whose hook
failed to run on its own (1.3.5). Codex has no such setting and declares it.

> `crates/uze-integrations/src/hooks/tests.rs::a_fail_closed_group_carries_the_harnesss_block_on_failure_marker`
> `conformance/contract/hooks.py::_fail_closed_unrun` (`hooks-fail-closed-unrun-tool-blocked`)
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_handler_that_cannot_run_follows_the_groups_effect`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_missing_wrapper_dependency_follows_the_groups_effect`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_denial_is_relayed_in_each_harnesss_own_dialect`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_handler_is_stopped_at_the_deadline_its_author_declared`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_handler_that_ignores_term_does_not_outlive_its_deadline`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_payload_that_does_not_parse_follows_the_groups_effect`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_package_root_that_is_gone_never_runs_the_checkouts_own_script`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::a_transform_group_fails_closed_like_a_deny`
> `crates/uze-integrations/src/hooks/wrapper_tests.rs::the_reason_a_harness_is_handed_is_bounded`

### The harness's own hook timeout is a backstop, never the first bound

A native entry's `timeout` is sized to outlast everything the wrapper can
spend on that group — each handler's declared deadline, the second between
`TERM` and `KILL`, and one to render the answer. A group that could outlast
it is refused at the manifest, naming the sum, rather than clamped: a hook
the harness kills is read as non-blocking, so a clamped backstop would turn
a `deny` group into an allowance.

> `crates/uze-core/src/capability/hook.rs::rejects_a_group_whose_handlers_can_outlast_the_harnesss_own_backstop`
> `crates/uze-integrations/src/hooks/tests.rs::the_native_timeout_outlasts_everything_the_wrapper_can_spend`

### A hook UZE cannot deliver is never half-delivered

There is one implementation of the hook contract, and it is the generated
wrapper. A platform or harness the template does not cover gets no native
entry at all and is reported Unsupported with that reason — never an entry
pointing at a second implementation, and never a Native verdict for a
delivery that did not happen.

> `crates/uze-integrations/src/hooks/tests.rs::a_platform_without_a_wrapper_template_delivers_no_hook`
> `crates/uze-integrations/src/hooks/tests.rs::a_hook_that_cannot_be_delivered_is_reported_unsupported`

### A group that could never fire is reported, not delivered

A group whose matcher names only tools the harness cannot bind (a tool it
does not have, or one whose input lacks the field the alias promises) gets
no entry: an entry whose matcher never matches is a guard that guards
nothing and reports Native.

> `crates/uze-integrations/src/hooks/tests.rs::a_group_that_could_never_fire_here_is_reported_not_delivered`

### What the harness holds back is said beside the receipt, never written over

A delivery the harness keeps from running until the person acts (Codex's
hook review) is reported with the action that releases it, while its
receipt stays `Matched`: the artifact is UZE's and intact, and removal is
unchanged. UZE reads the harness's record of the person's decision and
never writes it.

> `crates/uze-integrations/src/codex/trust.rs::tests::the_identity_hashes_as_codex_recorded_it`
> `crates/uze-integrations/src/codex/trust.rs::tests::a_group_with_no_recorded_hash_awaits_review`
> `crates/uze-integrations/src/codex/trust.rs::tests::a_group_changed_since_its_review_awaits_it_again`

## Concurrent work isolation (`add-portable-worktree-policy`)

### An isolated agent gets a checkout of its own, and the primary checkout belongs to the operator

An agent isolated in a Git repository with a commit runs in a slot of its
own, created before its harness does. The primary checkout is never
assigned to an agent, so the operator's uncommitted work is exactly what
they left after any number of agents have run. Where a slot cannot be
acquired the agent is not started and the reason is said: the primary is
never a fallback.

> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::the_first_agent_is_isolated`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::three_agents_get_three_distinct_checkouts_and_none_is_the_primary`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::the_operators_uncommitted_work_survives_agents_launching`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::a_repository_without_a_commit_refuses_a_slot_and_starts_nothing`
> `src/ui/orchestrator/tests/agents.rs::an_agent_in_a_slot_is_left_unmarked_and_says_where_nowhere`

### A project's commands run only once the operator approved those exact lines (ADR-055)

`workspace.setup` and `workspace.gate` are shell lines from the repository,
run with the operator's permissions outside any harness sandbox. None runs
until the operator has approved the exact lines this platform would run, for
that canonical project root: a checkout is placed without its setup and says
why, and delivery is refused before anything moves. Any edit, addition or
removal waits again; an unreadable or foreign record approves nothing. The
places that run the commands take an `Approved` value only the consent check
can make, and the verb that records one refuses an agent UZE launched and
anything that is not a terminal. Every line shown for approval has its
controls written out.

> `crates/uze-workspace/src/approval.rs::tests::a_project_nobody_approved_runs_none_of_its_commands`
> `crates/uze-workspace/src/approval.rs::tests::an_approval_covers_exactly_the_lines_it_was_given`
> `crates/uze-workspace/src/approval.rs::tests::an_unreadable_approval_approves_nothing`
> `crates/uze-workspace/src/approval.rs::tests::a_shown_command_writes_its_controls_out`
> `crates/uze-workspace/src/checkout/tests.rs::an_unapproved_setup_is_not_run_and_the_checkout_says_so`
> `crates/uze-workspace/src/landing/tests.rs::an_unapproved_gate_refuses_delivery_without_running`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_unapproved_gate_asks_for_approval_and_changes_nothing`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_unapproved_setup_waits_and_approving_it_prepares_the_checkout`
> `tests/acceptance/command_approval.rs::an_agent_cannot_approve_its_projects_commands`
> `tests/acceptance/command_approval.rs::approving_needs_a_person_at_a_terminal`
> `src/ui/orchestrator/tests/approval.rs::only_the_operators_yes_approves_a_projects_commands`

### An agent in the root never acquires a slot and never creates a branch (`add-space-kinds`)

An agent launched without isolation runs in the space's own directory, on
whatever branch it is on: no directory under `.worktrees`, no `agent/`
branch, no task. Two of them share one tree and are told apart by identity
alone. A slot asked for where none can be acquired — no repository, no
commit, the cap reached — is refused and starts nothing: the operator's
tree is never a fallback. Such an agent ends when no live tab was launched
for it, whether or not its root is a repository.

> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::an_agent_in_the_root_creates_no_checkout_and_no_branch_and_shares_the_tree`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::a_directory_outside_any_repository_refuses_isolation_and_never_falls_back`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::a_repository_without_a_commit_refuses_a_slot_and_starts_nothing`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::an_agent_in_the_root_ends_when_nothing_echoes_it_and_survives_while_something_does`

### Isolation is asked of one agent, after it is running (`add-space-kinds`)

A space is a directory and nothing more: every agent launched into one
starts where the project's `workspace.worktree` says, and **To worktree** moves a
single agent into a checkout of its own without changing its identity, its
tab or its conversation. It is offered only where a slot could actually be
acquired, refused for an agent that already has one, and it may carry a
copy of the operator's uncommitted changes across — a copy, so the
operator's tree is exactly what they left.

> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::isolating_an_agent_keeps_its_identity_and_gives_it_a_checkout`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::isolating_copies_the_operators_changes_and_leaves_their_tree_alone`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::isolating_without_carrying_leaves_both_trees_as_they_were`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_agent_that_cannot_be_isolated_is_left_where_it_is`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::isolating_an_isolated_agent_is_refused`

### A checkout is a slot; a task is what comes and goes

Slots are long-lived directories, each named after the agent that holds
it, because every harness keys its conversation by directory and an agent
must come back to the one it left. A new agent takes a free slot before a
directory is created, renamed to the agent's name with Git's own worktree
move: the tree is put at the base with none of the previous task's tracked
or untracked files, and ignored artifacts survive. A slot holding work is
never reused; one any process works in, attended or not, or one Git refuses
to move, is never renamed and does not count against the cap. Release and
collection rename nothing, so an agent resumed before its slot was taken
finds it where it was; an agent placed by an earlier build keeps the
generated name it last held; and an agent whose path another checkout holds
is placed at a generated name and told its conversation was not carried.

> `crates/uze-workspace/src/checkout/tests.rs::ownership::a_new_agent_is_placed_at_a_directory_named_after_it`
> `crates/uze-workspace/src/checkout/tests.rs::ownership::a_renamed_slot_is_the_systems_at_its_new_path_and_nowhere_else`
> `crates/uze-workspace/src/checkout/tests.rs::ownership::a_slot_a_daemon_works_in_is_never_renamed_and_does_not_count_against_the_cap`
> `crates/uze-workspace/src/checkout/tests.rs::ownership::a_locked_slot_is_never_renamed`
> `crates/uze-workspace/src/checkout/tests.rs::ownership::the_slot_an_agent_would_come_back_to_is_handed_on_last`
> `crates/uze-workspace/src/checkout/tests.rs::ownership::an_agent_whose_path_another_checkout_holds_is_placed_elsewhere_and_told`
> `crates/uze-workspace/src/checkout/tests.rs::ownership::a_released_slot_keeps_its_agents_name_and_resuming_it_moves_nothing`
> `crates/uze-workspace/src/checkout/tests.rs::ownership::an_agent_an_earlier_build_placed_resumes_in_its_generated_slot`
> `crates/uze-application/tests/slot_lifecycle.rs::work_shelf::shelved_work_is_resumed_at_its_own_path_after_its_checkout_was_handed_on`
> `conformance/contract/continuity.py` (scene `continuity-placed-again`, all four harnesses)
> `crates/uze-workspace/src/checkout/tests.rs::a_free_slot_is_reused_and_ignored_artifacts_survive`
> `crates/uze-workspace/src/checkout/tests.rs::a_previous_tasks_edits_never_reach_the_next`
> `crates/uze-workspace/src/checkout/tests.rs::a_new_directory_appears_only_when_none_is_free_and_the_cap_holds`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::a_delivered_tasks_slot_is_reused_by_the_next_agent`

### Work in the target is recognized by its patch, not by its commits

A forge that squashes or rebases what it merges gives the target commits of
its own, so a delivered branch stays "ahead" of it forever. Integration is
therefore read from the patch the target carries — the branch's own commits,
then the single patch a squash would have made of them — and that is what
frees a slot, prunes a branch and keeps a delivered task delivered. Read by
reachability alone, one squash merge held a slot for the life of the
repository and every new agent paid for a checkout of its own.

> `crates/uze-workspace/src/checkout/tests.rs::a_squash_merged_branch_frees_its_slot_and_is_pruned`
> `crates/uze-workspace/src/checkout/tests.rs::a_rebase_merged_branch_frees_its_slot`

### An agent is placed on the target as the last sync left it

The local target of a project that isolates its agents is fast-forwarded
onto the remote's on the workspace's clock, never by a placement, and by
nothing but a fast-forward; the fetch also leaves the remote's tracking ref
where the remote is. A new agent is cut from the furthest of the two tips
without asking the remote: the remote's when it descends from the local
target — which it stays while the operator stands on a target the sync
never moves — and the local target when it carries commits the remote
lacks, which is the one case the sync reports. An agent moved into a
checkout of its own from the operator's is cut from their `HEAD`. A
delivery fetches for itself and never relies on the clock.

> `crates/uze-workspace/src/landing/tests.rs::the_local_target_is_fast_forwarded_onto_the_remotes`
> `crates/uze-workspace/src/landing/tests.rs::a_target_the_operator_stands_on_is_left_for_their_pull`
> `crates/uze-workspace/src/landing/tests.rs::a_target_carrying_its_own_commits_is_left_alone_and_reported`
> `crates/uze-workspace/src/landing/tests.rs::a_target_nobody_stands_on_moves_only_forward`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::a_new_agent_starts_from_the_target_as_the_last_sync_left_it`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::a_project_that_does_not_isolate_is_never_synced`
> `crates/uze-application/tests/slot_lifecycle.rs::synced_target::a_new_agent_starts_from_the_remote_while_the_operator_stands_on_the_target`
> `crates/uze-application/tests/slot_lifecycle.rs::synced_target::an_agent_moved_to_a_worktree_continues_from_head`
> `crates/uze-application/tests/slot_lifecycle.rs::synced_target::a_target_carrying_its_own_commits_keeps_the_local_tip`
> `crates/uze-application/tests/slot_lifecycle.rs::synced_target::a_repository_with_no_remote_starts_from_its_own_target`

### An agent's work is judged against the target it was cut from

Whether a branch is in its target, whether a slot, a branch or a shelf
still holds work, how many commits are an agent's own, and what a refresh
rebases onto are asked against the target's reach: the furthest of the
local target and its remote-tracking ref, and on divergence the one the
branch was cut from. One rule, inside the integration predicate, for every
agent however it was placed — so an agent born on the remote's tip is never
credited with the remote's commits, and work the remote already carries is
integrated before the operator pulls.

> `crates/uze-workspace/src/checkout/tests.rs::a_branch_cut_from_the_remotes_tip_owns_none_of_the_remotes_commits`
> `crates/uze-workspace/src/checkout/tests.rs::work_the_remote_carries_is_integrated_before_the_local_target_hears_of_it`
> `crates/uze-workspace/src/checkout/tests.rs::a_diverged_target_reaches_the_tip_its_branch_was_cut_from`
> `crates/uze-workspace/src/checkout/tests.rs::a_target_that_names_no_branch_has_no_reach`
> `crates/uze-workspace/src/landing/tests.rs::an_agent_cut_from_the_remotes_tip_counts_only_its_own_commits`
> `crates/uze-workspace/src/landing/tests.rs::an_agent_cut_behind_the_remote_counts_only_its_own_commits`
> `crates/uze-application/tests/slot_lifecycle.rs::synced_target::the_remotes_commits_are_not_counted_as_the_agents_work`

### Publication is read from the remote, never from UZE's own records

Whether a task's branch is on the remote, under which name, and how much of
it the remote already carries are read from the repository's remote-tracking
refs; the request number is asked of the remote itself. So a branch its own
agent pushed, and a request its own agent opened, count exactly as much as
ones a delivery made — the operator is a party to this, and the status has to
report the remote's state rather than UZE's history. Read from UZE's record
of its own pushes, the status went on offering to send commits the request
already carried. A push is a fact whatever the project delivers by, so this
holds for a `merge` project too. Reading is not overwriting, though: what the
remote holds is replaced only where UZE pushed it (below). The one network
question — is a request open — is asked only for a branch that is on the
remote, at most once a minute, and never again once answered.

> `crates/uze-workspace/src/landing/tests.rs::a_branch_its_own_agent_pushed_is_published_and_in_sync`
> `crates/uze-workspace/src/landing/tests.rs::a_request_the_agent_opened_is_discovered_on_the_evaluation_pass`
> `crates/uze-workspace/src/landing/tests.rs::the_remote_is_asked_about_a_missing_request_at_most_once_a_minute`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_agents_own_push_and_request_are_what_the_delivery_view_reports`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_agents_push_reads_as_published_whatever_the_delivery`

### A remote branch is overwritten only where UZE put what is there

Reading publication from the remote says what the remote holds, never who
put it there: a colleague's branch of the same name passes that test. So a
delivery force-pushes only with a lease on the commit UZE recorded pushing
under that name, and anything else on the remote is pushed to by
fast-forward or not at all. A name a remote already carries is refused when
an agent asks for it and skipped when one is derived.

> `crates/uze-workspace/src/landing/tests.rs::a_colleagues_branch_of_the_same_name_is_never_overwritten`
> `crates/uze-workspace/src/landing/tests.rs::a_republish_replaces_only_the_commit_uze_pushed`
> `crates/uze-application/src/application/services/tasks/tests.rs::naming_tests::a_name_only_the_remote_carries_is_refused`

### A slot is run in only while it still names the project's repository

A linked checkout finds its repository through its own `.git` file, which
whoever works in it can rewrite, and Git runs what that repository's
configuration names in whatever process asked. The workspace therefore
finds a slot's administrative directory, and the record in it, from the
primary repository's registry, and runs Git in a slot (to evaluate, deliver,
join or show it) only while the slot's `.git` still names that directory:
every Git call `uze-workspace` makes goes through the one guard that asks,
and the workspace client's extension host asks it too. Every read additionally runs with no
external diff or text conversion, no discovered bare repository and no
descent into a nested repository committed as a gitlink, and a
split point is a full object id handed to Git after `--end-of-options`.

> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_slot_whose_git_file_was_repointed_is_no_longer_anyones_slot`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_slot_whose_git_file_became_a_repository_is_not_anchored`
> `src/ui/extension_host.rs::tests::a_slot_that_no_longer_names_the_project_s_repository_is_not_read`
> `tests/architecture/layering.rs::architecture_rules_hold`
> `crates/uze-git/src/lib.rs::tests::a_read_runs_nothing_the_repository_s_configuration_names`
> `crates/uze-git/src/lib.rs::tests::a_read_never_discovers_a_bare_repository`
> `crates/uze-git/src/lib.rs::tests::a_read_never_runs_what_a_nested_repository_configures`
> `crates/uze-application/src/application/services/work/tests.rs::a_split_point_that_is_not_a_commit_id_is_refused_before_git_sees_it`

### A Git process UZE starts runs nothing the repository's configuration names

The repository's configuration and its hooks live in the common Git
directory, which every agent that can commit can write. So every Git
process `uze-git` starts, read or write, runs no hook (`pre-push` and
`post-checkout` included: what runs before a delivery is the approved
`workspace.gate`), no file-system monitor, no `ext::` transport and no
submodule recursion. Where a command can reach a program a key names — a
filter, a merge driver, a credential helper, an SSH, askpass or proxy
command, an upload or receive pack, a signing program — Git is first asked
which of those keys the repository itself sets, and each is answered on the
command line with the operator's own (system, global, environment) value or
an inert one. A value read back from Git and handed to Git again follows
`--` or `--end-of-options`.

> `crates/uze-git/src/lib.rs::tests::a_read_runs_nothing_the_repository_s_configuration_names`
> `crates/uze-git/src/lib.rs::tests::a_write_runs_no_hook_the_repository_names`
> `crates/uze-git/src/lib.rs::tests::no_filter_or_merge_driver_the_repository_defines_runs`
> `crates/uze-git/src/lib.rs::tests::a_transport_the_repository_names_never_runs`
> `crates/uze-workspace/src/landing/tests.rs::a_push_url_shaped_like_an_option_runs_nothing`

### Every surface reads one state, and a delivery in flight is the client's

What the branch holds and what the remote holds are folded into a single
`WorkStateView` before any surface sees it, so the sidebar mark, the tab
strip's status and the recent list cannot disagree: a branch level with the
remote reads as `Published` everywhere, and as `InReview` once a request is
open for it, not as `Ready` in one place and a sync in another. The exception is the delivery itself — `Integrating` is set
in memory and overwritten by the outcome before the store is saved, so no
evaluation can read it back, and the client that started the delivery is the
only party that knows one is running.

> `src/ui/orchestrator/tests/delivery.rs::a_published_task_is_marked_as_gone_not_as_waiting_to_be_delivered`
> `src/ui/orchestrator/tests/delivery.rs::a_delivery_in_flight_is_drawn_from_the_client_that_started_it`
> `src/ui/orchestrator/tests/delivery.rs::a_branch_level_with_its_request_reports_the_sync_instead_of_a_count`
> `src/ui/orchestrator/tests/delivery.rs::work_in_review_shows_its_request_number_and_no_mark`

### Only a checkout UZE recorded making is ever reset, reused or removed (`account-for-every-checkout`)

The isolation directory is shared: people, and agents giving their
subagents checkouts, add worktrees there too. So which directories are
slots is never inferred from a name or a place. A checkout UZE makes
carries a record in its own Git administrative directory, which Git
deletes with the worktree and which survives the loss of UZE's state; only
a recorded checkout under the isolation directory is reused, collected or
pruned. The slots of agents UZE launched and the `agent-<n>` of the builds
before slots are recorded on sight; an earlier build's adoption by
inference is not inherited. A record read from another checkout, or one a
newer build wrote, makes nothing reusable and is never written over. A
checkout renamed to its agent carries the move in its record before Git
renames it, so a crash in between leaves it recognised at its new path and
repaired before any prune; a copy names no such move and is still not
taken.

This is what the 2026-09-26 incident broke: a subagent's checkout, seconds
old and so clean and level with the target, was adopted, read as free,
and reset under the subagent still writing in it.

> `crates/uze-workspace/src/checkout/tests.rs::a_checkout_added_by_hand_beside_the_slots_is_never_taken_as_one`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::an_earlier_builds_inference_is_not_inherited`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_launched_agents_slot_is_recorded_on_sight`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::the_record_outlives_lost_state`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::the_record_goes_with_the_worktree`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_copied_checkout_does_not_inherit_the_record`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_checkout_mid_move_is_recognised_at_its_new_path_and_a_copy_is_not`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_move_interrupted_inside_git_is_repaired_before_anything_is_pruned`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_move_that_never_happened_is_withdrawn`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_record_from_a_newer_build_is_neither_reused_removed_nor_written_over`
> `tests/acceptance/engine.rs::a_subagents_checkout_is_split_and_joined_beside_one_made_by_hand`

### Every worktree is accounted for by owner, and a foreign one is left alone

Every worktree the repository registers is classified: an agent's slot, a
subagent's checkout, a harness's own isolation (where its integration says
that harness keeps them, under any checkout of the project), or the
operator's. The workspace client shows a checkout only through the agent
holding it, as a fact on that agent's row; a checkout no agent holds is
not listed, and nothing in the client adopts or removes a foreign one.

> `crates/uze-workspace/src/checkout/accounting_tests.rs::every_worktree_is_accounted_for_by_owner`
> `crates/uze-application/src/application/services/checkouts/tests.rs::every_checkout_is_listed_under_its_owner_with_its_facts`
> `src/ui/orchestrator/tests/recent.rs::a_checkout_no_agent_holds_is_not_listed`

### A checkout somebody is working in is occupied

Any live process of the operator's whose working directory is inside a
checkout holds it, for every automatic reuse and collection: a pane is one such process, a subagent's shell or an
editor is another. Somebody is a person: a process that holds a
controlling terminal, in a session a keyboard reaches. A daemon a harness
leaves behind in a session of its own, handed to `init` and standing in
the checkout it was first started from for the rest of its life, holds
nothing, or the checkout was held, and its agent kept alive, for as long
as the daemon ran. The process table is read once per decision; a process
that exits mid-read or whose directory is withheld is skipped, a table
that cannot be read at all holds every checkout, and a platform that
cannot say whether anybody is behind a process (Windows) counts it. The
terminal server works in `/`, so the checkout it was first started from is
not held for its life.

> `crates/uze-core/src/machine/process_cwd.rs::a_process_working_in_a_directory_is_seen_there`
> `crates/uze-core/src/machine/process_cwd.rs::a_daemon_with_no_terminal_behind_it_holds_nothing`
> `crates/uze-core/src/machine/process_cwd.rs::an_unreadable_process_table_holds_everything`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_process_inside_a_free_looking_slot_keeps_it`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_process_table_nobody_could_read_holds_every_slot`
> `crates/uze-terminal/src/runtime/tests.rs::the_server_works_in_no_checkout`

### Only a leftover lock is not counted as work

An earlier release running beside this one rewrites the lock it generates,
which nothing reads. Deciding whether a checkout holds work, and what goes on
its shelf, that change alone is not work; taking the file out is, and so is
writing over a file of that name UZE did not generate. `AGENTS.md` is never
derived: UZE writes nothing into it in a slot, so any change to it there,
inside an old region or beside one, is somebody's work. Rebasing, joining
and delivering still require a tree with nothing uncommitted at all.

> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_lock_an_earlier_release_rewrote_leaves_the_slot_free`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::taking_the_leftover_lock_out_is_shelved`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_file_of_that_name_uze_did_not_generate_is_shelved`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_change_inside_a_region_is_shelved`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_retired_region_removed_in_a_slot_is_shelved`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_hand_edit_beside_a_region_is_shelved`
> `crates/uze-workspace/src/checkout/shelf_tests.rs::a_change_inside_a_region_is_shelved_like_any_other`

### An agent's work is kept in Git, never in a checkout

An agent that ends gives its checkout back. Its commits stay on its branch;
its uncommitted work, new files included and ignored ones left in place, is
written to `refs/uze/shelf/<task>` with plumbing, from a copy of the
checkout's index, without moving the branch, touching the stash or dropping
an earlier shelf. Only then is the checkout detached at the target's tip and
cleaned for the next agent: never left on the branch's last commit, which
no branch reaches once that branch is pruned, and which a slot was adopted,
shelved and released back onto on every pass until it was. A tip no branch
reaches holds work only when the target lacks it, asked the way integration
is asked of a branch. The release is the one path that resets a checkout, and it reads the
process table under the repository lock first: a process inside — an agent
another client launched among them — leaves both the checkout and its agent
as they were. A paused operation, work a shelf cannot hold, or a shelf that
could not be written pins the checkout instead, with its reason. Resuming
places the task at the checkout it left, recreates a branch deleted by hand, and
refuses, keeping the shelf, when the shelf no longer applies. A shelf whose
every path the target carries is collected; a shelf nothing records is
adopted back under the task it names.

> `crates/uze-workspace/src/checkout/shelf_tests.rs::tracked_deleted_and_new_files_are_kept_and_ignored_ones_are_not`
> `crates/uze-workspace/src/checkout/shelf_tests.rs::a_new_shelf_keeps_the_earlier_one_as_its_second_parent`
> `crates/uze-workspace/src/checkout/shelf_tests.rs::a_shelf_that_conflicts_changes_nothing_and_names_the_file`
> `crates/uze-workspace/src/checkout/shelf_tests.rs::a_shelf_is_in_the_target_only_path_by_path`
> `crates/uze-workspace/src/checkout/tests.rs::an_agent_that_left_work_behind_frees_its_slot_with_the_work_kept`
> `crates/uze-workspace/src/checkout/tests.rs::a_released_slot_stands_on_the_target`
> `crates/uze-workspace/src/checkout/tests.rs::a_free_slot_left_on_a_squash_merged_tip_is_never_adopted`
> `crates/uze-application/tests/slot_lifecycle.rs::a_week_of_agents_never_holds_more_checkouts_than_agents`
> `crates/uze-application/tests/slot_lifecycle.rs::an_agent_another_client_launched_is_never_released_under_it`
> `crates/uze-application/tests/slot_lifecycle.rs::shelved_work_is_resumed_at_its_own_path_after_its_checkout_was_handed_on`
> `crates/uze-application/tests/slot_lifecycle.rs::a_shelf_that_does_not_apply_is_kept`
> `crates/uze-application/tests/slot_lifecycle.rs::a_lost_task_store_lists_the_shelf_again`

### A slot has one holder, never decided by the clock

A released task lets go of its checkout, and a reused slot is held by the
task last placed in it. Where a store an earlier build wrote names one slot
from several tasks, the task whose branch the checkout has holds it. Creation
time decides nothing: a clock that steps back once ended an agent still at
work.

> `crates/uze-application/tests/slot_lifecycle.rs::the_clock_going_back_does_not_move_a_slot`
> `crates/uze-application/tests/slot_lifecycle.rs::a_slot_two_records_name_belongs_to_the_branch_checked_out`

### The pool keeps free checkouts until they go idle

Every free checkout is kept until it has gone unused, since it was last
placed or released, for `workspace.idle_days` (three by default), so a
project keeps as many checkouts as it had agents working at once. There is no
count of free checkouts to keep. Decided from the checkouts as they stand,
with no record of past use; branches are kept, and pinned or occupied
checkouts are never touched.

> `crates/uze-workspace/src/checkout/accounting_tests.rs::closing_agents_leaves_their_checkouts_for_the_next_ones`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::every_free_checkout_younger_than_the_idle_age_stays`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::an_idle_project_gives_its_disk_back`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::work_is_never_trimmed`
> `crates/uze-application/tests/slot_lifecycle.rs::four_agents_four_checkouts`
> `crates/uze-application/tests/slot_lifecycle.rs::a_checkout_used_for_days_is_not_trimmed_on_release`

### A subagent's checkout belongs to its agent

`uze agent work split` gives the calling agent a recorded child checkout
from the same pool, cut from its current commit; `join` replays the
child's commits onto the agent's branch and fast-forwards it, with no merge
commit and none of the agent's own commits twice. A child is held until it
is joined or its agent ends, whether or not anything is working in it; it
is never evaluated, named or delivered on its own. An agent is not
delivered while a child holds unjoined work, and one that ends with such a
child ends unfinished with it; resuming the agent brings the child back
beside it, to be joined. A parent an older build dropped is restored from
the checkout's record.

> `crates/uze-application/src/application/services/work/tests.rs::a_subagent_gets_a_checkout_cut_from_its_agents_commit`
> `crates/uze-application/src/application/services/work/tests.rs::a_joined_child_leaves_its_commits_and_no_merge_commit_and_frees_its_checkout`
> `crates/uze-application/src/application/services/work/tests.rs::a_child_joins_onto_an_agent_that_moved_on`
> `crates/uze-application/src/application/services/work/tests.rs::a_conflicting_join_pauses_in_the_child_and_completes_once_resolved`
> `crates/uze-application/src/application/services/work/tests.rs::a_child_lives_as_long_as_its_agent`
> `crates/uze-application/src/application/services/work/tests.rs::an_agent_is_not_delivered_while_a_child_holds_unjoined_work`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_child_whose_agent_an_older_build_forgot_is_given_it_back`
> `crates/uze-workspace/src/checkout/accounting_tests.rs::a_joined_childs_branch_is_pruned_against_its_agents_branch`

### Nothing that can hold work is removed automatically

A dirty orphan is kept whole until its work is on a shelf. A branch with
commits the target lacks outlives its directory, and so does a branch a shelf
stands on. The automatic removals are a branch fully reachable from the
target, a shelf the target already carries, and the directory of a free slot
gone idle (above), whose branch stays.

Both removals are authorized by one predicate, and it fails closed: a
question Git could not answer — most often a `workspace.target` this clone
does not have — is answered "not integrated", never "nothing ahead". Read
the other way, a declared target the repository lacks made every branch in
it collectable.

> `crates/uze-workspace/src/checkout/tests.rs::a_checkout_holding_work_is_kept_whole_until_its_work_is_shelved`
> `crates/uze-workspace/src/checkout/tests.rs::an_unintegrated_branch_outlives_its_directory`
> `crates/uze-workspace/src/checkout/tests.rs::a_slot_holding_work_not_yet_kept_is_never_removed_for_being_idle`
> `crates/uze-application/tests/slot_lifecycle.rs::an_integrated_branch_with_a_shelf_still_holds_work`
> `crates/uze-workspace/src/checkout/tests.rs::an_integrated_branch_is_pruned_and_an_unintegrated_one_is_not`
> `crates/uze-workspace/src/checkout/tests.rs::a_target_this_clone_does_not_have_collects_nothing_and_frees_no_slot`

### Reconciliation adopts before it prunes

Checkouts nobody recorded become tasks — unfinished when they hold work — and a
legacy checkout keeps its branch name, since it may have been pushed. Git's
worktree registry is pruned only after every directory has been looked at, so
a stale entry can never be dropped before its work is.

> `crates/uze-workspace/src/checkout/tests.rs::prune_runs_after_adoption_and_an_orphaned_task_keeps_its_branch`
> `crates/uze-workspace/src/checkout/tests.rs::a_legacy_checkout_is_adopted_under_its_branch_name`

### A slot is invisible to the primary's own commits

The isolation directory is excluded through the repository's own
`info/exclude`, never through the operator's `.gitignore`, so the primary's
status stays what the operator left and `git add -A` there never stages a
slot as an embedded repository.

> `crates/uze-workspace/src/checkout/tests.rs::the_isolation_directory_is_excluded_without_touching_the_primary_tree`

### Task identity is immutable; the label is derived

A task's identifier keys its branch, its slot and its persisted state, and a
new label changes none of them. State lives under UZE's own `state/`, outside
every checkout, and is written atomically: a reader sees the previous
document or the new one, never a torn one.

> `crates/uze-workspace/src/task.rs::the_identifier_is_stable_while_the_label_changes`
> `crates/uze-workspace/src/task.rs::state_survives_checkout_removal`
> `crates/uze-workspace/src/task.rs::a_kill_mid_write_leaves_the_previous_or_the_new_document`

### Repository writes are serialized under one lock

Every write to a repository goes through `uze_git::write`, which takes an
inter-process lock keyed on the common directory; reads never wait for it.
A critical section re-enters its own lock, a panic releases it, and a lock
left by a dead process is reclaimed.

> `crates/uze-git/src/lib.rs::concurrent_critical_sections_never_interleave`
> `crates/uze-git/src/lib.rs::concurrent_worktree_adds_do_not_collide`
> `crates/uze-git/src/lib.rs::a_busy_lock_is_reported_by_name_after_the_timeout_and_reads_never_wait`
> `crates/uze-git/src/lib.rs::a_lock_held_by_a_dead_process_is_reclaimed`

### Readiness is a Git fact, never an announcement

A task is ready when its checkout has commits ahead of the base on a clean
tree. That is read from the checkout when the pane goes quiet or on demand,
and never from anything the agent says; a paused rebase reads as exactly
that.

> `crates/uze-workspace/src/landing/tests.rs::readiness_is_read_from_the_checkout`
> `crates/uze-workspace/src/landing/tests.rs::a_task_without_commits_is_not_delivered`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::evaluation_reads_the_checkout_and_merge_delivers`

### The target is written only in deliver, and only by UZE

Delivery rebases the task's branch inside its own checkout, runs the declared
gate on the rebased commits, and only then advances the target by
fast-forward. A conflict or a failed gate leaves the target untouched, with
the rebase paused in the task's checkout. `push` publishes the branch rebased
against the remote's tip and never pulls the operator's local branch, and
never opens a request; a project that declares no delivery has none, and
nothing is rebased, run or written. `delivery:` takes `merge` or `push`:
`handoff` and `pr` are refused naming the two it takes, never aliased, and
`push` with no remote is refused before anything moves.

What moves is the declared target, not whatever the primary checkout has
checked out: `git merge` advances `HEAD`, so the branch is asked for first
and the ref moved directly when the operator is standing elsewhere, and the
target's new tip is read back before the task is recorded `Integrated`.

> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_project_with_no_delivery_refuses_and_writes_nothing`
> `crates/uze-workspace/src/landing/tests.rs::merge_advances_the_target_linearly_after_the_gate`
> `crates/uze-workspace/src/landing/tests.rs::merge_moves_the_target_while_the_primary_stands_on_a_detached_head`
> `crates/uze-workspace/src/landing/tests.rs::merge_never_moves_the_branch_the_primary_happens_to_be_on`
> `crates/uze-workspace/src/landing/tests.rs::the_gate_runs_after_the_rebase_not_before`
> `crates/uze-workspace/src/landing/tests.rs::a_gate_failure_leaves_the_target_untouched`
> `crates/uze-workspace/src/landing/tests.rs::a_conflict_leaves_the_rebase_paused_and_the_target_untouched`
> `crates/uze-workspace/src/landing/tests.rs::push_publishes_and_leaves_the_request_to_the_agent`
> `crates/uze-workspace/src/declaration.rs::tests::a_retired_delivery_is_refused_naming_what_is_accepted`
> `crates/uze-workspace/src/declaration.rs::tests::an_undeclared_delivery_is_no_delivery`
> `crates/uze-workspace/src/landing/tests.rs::push_without_a_remote_is_refused_before_anything_moves`

### A project says what its agent is told, and when (`workspace-status-actions`)

`workspace.actions` maps a state the work is in (`on_change`, `on_publish`,
`on_conflict`, `on_fail`) to the one line its agent is sent: on a click of
the tab strip's status, and when a UZE operation leaves the work there (a
push in `on_publish`, a conflict in `on_conflict`, a failed gate in
`on_fail`). A conflict and a failed gate fall back to UZE's own line when
the project declares none, and nothing else is said unasked. An unknown
state or an empty line is left out and named, never a refusal of the
manifest, and declaring actions alone declares no policy. A click on ready
work delivers it; a status nothing answers is a report, and a click on it
does nothing.

> `crates/uze-workspace/src/declaration.rs::tests::declared_actions_read_by_the_moment_they_answer`
> `crates/uze-workspace/src/declaration.rs::tests::a_conflict_and_a_failed_gate_are_asked_about_unless_the_project_says_otherwise`
> `crates/uze-workspace/src/declaration.rs::tests::an_unknown_state_or_an_empty_instruction_is_left_out_and_named`
> `crates/uze-workspace/src/declaration.rs::tests::actions_alone_declare_no_policy_and_none_declared_is_empty`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::the_view_carries_the_instruction_its_state_answers_to`
> `src/ui/orchestrator/tests/delivery.rs::a_delivery_sends_the_instruction_of_the_state_it_left`
> `src/ui/orchestrator/tests/delivery.rs::a_click_on_an_answered_status_sends_its_instruction_once`
> `src/ui/orchestrator/tests/delivery.rs::a_click_on_ready_work_delivers_it`
> `src/ui/orchestrator/tests/delivery.rs::a_click_on_a_report_does_nothing`
> `src/ui/orchestrator/tests/delivery.rs::uncommitted_work_shows_a_status_only_when_the_project_asks_something_there`

### A delivery never collides with the operator's own edits

A fast-forward into the checked-out target updates the operator's working
tree, so a task touching a file the operator has uncommitted changes to is
refused before anything is written.

> `crates/uze-workspace/src/landing/tests.rs::overlap_with_the_operators_uncommitted_work_refuses_and_writes_nothing`

### Sibling tasks share work only through the target

The second task delivered is rebased onto a target that already contains the
first; a live, clean task follows a moved target on its own, and one mid-edit
is never rebased under its agent. No task's branch ever carries another
task's commits directly.

> `crates/uze-workspace/src/landing/tests.rs::the_second_task_sees_the_first`
> `crates/uze-workspace/src/landing/tests.rs::a_live_task_follows_the_target_when_clean_and_is_left_alone_when_dirty`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::evaluation_lets_a_clean_task_follow_the_target`

### A linked file is ignored by the repository

A path in `workspace.link` must be relative, stay inside the repository and
be ignored by it; a violation is a malformed manifest at read time, not a
surprise at launch. Linked or not, a failed `setup` warns and never blocks a
launch.

> `crates/uze-workspace/src/declaration.rs::a_link_escaping_the_repository_is_rejected`
> `crates/uze-workspace/src/declaration.rs::a_link_to_a_tracked_file_is_rejected_and_an_ignored_one_loads`
> `crates/uze-workspace/src/checkout/tests.rs::a_failing_setup_warns_with_its_last_line_and_a_passing_one_is_silent`

### The instructions never trigger a harness's own isolation

The instructions a launched agent is given state where it already is (its
checkout and branch, or the operator's own checkout) and how to give a
subagent a checkout; they never ask for a top-level worktree. A harness with
its own worktree primitive activates on exactly that instruction, and would
isolate a second time on top of the slot UZE already placed the agent in.

> `crates/uze-workspace/src/worktree.rs::the_instructions_never_ask_for_a_top_level_worktree`
> `crates/uze-workspace/src/worktree.rs::an_isolated_agent_is_told_its_checkout_branch_and_target`

### The policy an agent reads is the one in force at its launch

The instructions are rendered on every launch and resume from the
declaration in force and the branch the checkout has then, so an edit to
`agents.yaml` reaches the next launch with nothing written anywhere, and a
resume after naming states the new branch.

> `crates/uze-workspace/src/continuity.rs::the_policy_in_force_is_the_one_the_manifest_declares`
> `crates/uze-workspace/src/continuity.rs::the_instructions_name_the_branch_the_checkout_has_now`

### A change view shows one checkout, never the repository

The review is scoped to the checkout the active tab is in, and
resolves every `git` call against it. `git worktree list` answers
repository-wide from anywhere inside the repository, so listing linked
worktrees would put the operator's diff and every sibling agent's — including
slots whose agent is long gone — inside a tab that owns exactly one of them.

> `crates/uze-extensions/src/review/git.rs::tests::a_review_reads_its_own_checkout_and_never_a_siblings`

### An unknown key a person wrote is rejected, never silently dropped

A key `agents.yaml` does not understand is refused by name, in the package
manager's half and in the workspace's: everything a project may declare is
already named there, so a declared policy can never become no policy in
silence.

> `crates/uze-core/src/project/manifest.rs::a_resolution_field_is_rejected_by_name_and_points_at_the_ref`
> `crates/uze-workspace/src/declaration.rs::an_unknown_key_inside_the_policy_block_is_refused_by_name`

---

## Terminal runtime (`add-terminal-runtime`)

### One server per user; a space is a group bound to no directory

The terminal server is one per `UZE_HOME`, and every client attaches to it
whatever directory it was started in. A space is its id, its label and its
tabs, and no directory identifies it: the id survives a restart and is
never given to another space. Starting `uze` in a project selects the space
working there — an agent's first, else any tab's — opening one when none
is.

> `tests/acceptance/engine.rs::two_clients_keep_their_own_focus_and_a_nested_launch_opens_a_space`
> `crates/uze-terminal/src/runtime/tests.rs::a_restarted_server_relaunches_the_same_spaces_tabs_and_agent_commands`
> `crates/uze-terminal/src/state/tests.rs::a_launch_finds_the_space_working_in_its_project`
> `crates/uze-terminal/src/state/tests.rs::a_restored_space_keeps_its_id_and_a_closed_ones_is_not_reused`

### One pane that stops reading never holds up the others

Writing into a pane blocks for as long as its program does not read, so
the map every pane's input, output, resize and damage goes through is
released before any PTY is written: a paste into a stopped program costs
that pane alone. Each pane's diff and send are one step under its own
baseline, so two threads never store an older picture over a newer one.

> `crates/uze-terminal/src/runtime/tests.rs::a_pane_that_stops_reading_does_not_hold_up_the_others`

### Where a client lands and what that may create are two questions

An attach says one of two things: take the session as it stands, or open
the space working at this seat. Only the second creates. This is what makes closing a space stick — a seat that
always created meant the directory a client started in was a standing
request, so a space closed on purpose came back when the runtime went away
mid-run, and again on the next launch from that directory. A close that does
not stay closed is indistinguishable from a close that did not work.

The home directory is the seat nobody chose: a shell starts there, so
starting `uze` there lands where the session already is and adds nothing.

> `crates/uze-terminal/src/runtime/tests.rs::only_asking_to_open_a_space_may_create_one`
> `src/ui/orchestrator/tests/context_menu.rs::starting_at_home_lands_in_the_workspace_rather_than_adding_to_it`

### Focus is per client

Which space and tab a client looks at is the client's own; the session it
receives carries its selection overlaid on the shared structure, and another
client's selection never moves it.

> `crates/uze-terminal/src/runtime/tests.rs::a_clients_view_overlays_its_own_selection_and_heals_a_stale_one`
> `tests/acceptance/engine.rs::two_clients_keep_their_own_focus_and_a_nested_launch_opens_a_space`

### A launch inside a pane opens a space, never a client

Every pane carries `UZE_PANE`; a `uze` that finds it asks the running server
for the space working in its project and exits, so a client is never opened
inside a client.

> `tests/acceptance/engine.rs::two_clients_keep_their_own_focus_and_a_nested_launch_opens_a_space`

### Every question the kernel answers is asked in one place

Four facts about a process the runtime did not spawn — who is on the other
end of a socket, what image a pid runs, where it is standing, what it
inherited — come only from the kernel, and each platform exposes them
differently (`/proc` on Linux, `libproc`/`sysctl` on macOS).
`uze_platform::probe` holds every one of those readings; the decisions built on
them are written once and run unchanged everywhere.

The rule this enforces is that `None` means *unknown*, never *no*. A probe
that cannot answer must not be read as a negative answer — the endpoint keeps
the state it had rather than tearing down a healthy server, and a pane
reports no foreground status rather than an invented one.

Adding a platform means teaching `uze_platform::probe`, never widening a
`cfg` at a call site.

> `crates/uze-platform/src/probe.rs::tests::the_platform_answers_about_this_process`
> `crates/uze-platform/src/probe.rs::tests::a_key_matches_only_itself`
> `crates/uze-terminal/src/runtime/tests.rs::foreground_status_prefers_the_shim_identity_over_a_version_named_comm`

### Nothing a peer sends is acted on before it is bounded

A frame's length prefix is refused before it is allocated, and the same
bound holds on the way out, so the two sides cannot disagree about what is
sendable; the bound is derived from the largest thing the protocol
legitimately carries — a full repaint of the largest pane it allows. Pane
dimensions are bounded at the edge that receives them and again where a
pane is created, because `Term::resize` allocates a cell per position and
clamps nothing of its own. Nothing the server sends may be larger than that
one pane, so a whole-workspace repaint goes out one frame per pane rather
than one frame carrying them all. The *first* frame from a peer nothing has
vouched for is held to a smaller bound still — what a handshake actually
says — and to one deadline over the whole handshake rather than one per
read, which `SO_RCVTIMEO` alone cannot express.

> `crates/uze-terminal/src/runtime/tests.rs::a_length_prefix_past_the_frame_limit_is_refused_before_it_is_allocated`
> `crates/uze-terminal/src/runtime/tests.rs::a_frame_past_the_limit_is_never_written_either`
> `crates/uze-terminal/src/runtime/tests.rs::a_full_repaint_of_the_largest_pane_fits_in_one_frame`
> `crates/uze-terminal/src/runtime/tests.rs::every_pane_reaches_a_client_when_one_frame_could_not_have_carried_them_all`
> `crates/uze-terminal/src/runtime/tests.rs::a_first_frame_is_bounded_by_what_a_handshake_says_not_by_a_repaint`
> `crates/uze-terminal/src/runtime/tests.rs::a_dribbling_peer_runs_out_of_handshake_rather_than_restarting_it`
> `crates/uze-terminal/src/runtime/tests.rs::a_resize_to_the_largest_number_on_the_wire_leaves_the_server_answering`

### A client is told the runtime went away, never left looking at it

A frame that cannot be written ends the connection — both halves — rather
than only the thread that tried to write it, so the peer reads EOF and runs
its disconnected path instead of sitting on chrome that still looks live
while events it will never see pile up behind it. And `stop` is heard as a
first frame, by a server no client has ever attached to: since the
workspace claim makes a survivor refuse every replacement, that request is
the only way back in short of a manual `kill`.

> `crates/uze-terminal/src/runtime/tests.rs::a_client_an_event_cannot_reach_is_disconnected_rather_than_frozen`
> `crates/uze-terminal/src/runtime/tests.rs::stop_is_heard_as_a_first_frame_by_a_server_nobody_attached_to`
> `src/ui/orchestrator/tests/attach.rs::a_terminal_runtime_that_went_away_is_said_rather_than_waited_on`

### Liveness is the workspace claim; the kernel names the peer

Whether a server is alive is answered by the workspace claim alone, never by
a file in the runtime directory: the kernel releases the claim when its
holder dies however it dies, so a crashed server — a zombie nobody reaped
included — holds nothing. A client asks for the claim shared and a server
takes it exclusively, so a server starting while a client asks is never
refused as though it had met another server. Only the server holding the
claim unlinks the endpoint, binding over whatever it finds there; a client
never does, so a listener nobody can vouch for — every listener, where the
process table cannot be read — is connected to rather than taken down. A
process is signalled on one of two proofs, never on a claim alone. The
kernel names it as the socket's peer (`SO_PEERCRED`, which nothing can
forge) and the process table says, right before the signal, that it runs
`uze` — of another build and unable to answer this build's handshake, or
any `uze` at all, when the claim is free and it is serving a workspace
deleted under it. Or the claim itself records it: a
server writes its own pid into the claim it holds, which is what makes a
server at an endpoint this build cannot compute something `stop` can stop
and `attach` can replace rather than a workspace shut until the machine
restarts. That record is a lead, not the proof — it is corroborated
against the process table before the signal, exactly as the peer is, and
a claim that records nobody is reported rather than guessed at. A pid that
does not name exactly one process is never signalled: `kill(-1, …)` is every
process the user owns. The directory the endpoint lives in is proved to be
this user's own, unreachable by anyone else, and not a symlink, before a
socket carrying every pane's contents is put in it.

> `crates/uze-terminal/src/runtime/tests.rs::an_attach_replaces_only_a_server_it_can_name`
> `crates/uze-terminal/src/runtime/tests.rs::an_asker_is_never_mistaken_for_a_server`
> `crates/uze-terminal/src/runtime/tests.rs::a_second_client_attaches_to_a_live_server_of_another_build`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_that_answers_this_builds_handshake_serves_it`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_that_cannot_answer_is_never_taken_for_one_that_can`
> `crates/uze-terminal/src/runtime/tests.rs::a_crashed_server_nobody_reaped_holds_no_claim`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_answering_at_no_endpoint_this_build_names_is_still_stopped`
> `crates/uze-terminal/src/runtime/tests.rs::a_claim_this_build_cannot_name_is_reported_rather_than_called_stopped`
> `crates/uze-terminal/src/runtime/tests/socket_files.rs::a_stale_socket_is_reclaimed_by_the_server_that_binds`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_of_another_build_is_retired_and_lets_go_of_the_workspace`
> `crates/uze-terminal/src/runtime/tests.rs::a_process_that_is_not_uze_is_never_signalled`
> `crates/uze-platform/src/process/unix.rs::tests::a_pid_that_does_not_name_one_process_is_never_signalled`
> `crates/uze-terminal/src/runtime/tests/socket_files.rs::a_runtime_directory_that_is_not_ours_to_own_is_stepped_over`

### A live server is ended only when it cannot serve the client that found it, and is asked whatever image it runs

The image a server was started from says which binary it came from and
nothing about what it speaks, so it decides nothing in either direction. It
never decides on its own that a server must go: a `make install` over a
running one — the ordinary state of this repository's own development —
leaves every later `uze` looking at "another build" that is usually carrying
the very same protocol. And it never decides that a server may stay: on
macOS a binary replaced in place keeps its path, so a server of the
previous release read as this very build, was connected to unasked, and
answered the new `Attach` with "incompatible" and a hang-up that the client
met as a broken pipe on its next write. Every live `uze` at the endpoint of
a claimed workspace is asked, with this build's own handshake and inside a
bound: one that answers with a snapshot is attached to, and the panes it is
running go on running. Only silence, a refusal, a hang-up or bytes this
build cannot read — what a server built to another framing answers — costs
it the workspace, and the panes it held are restored from the persisted
workspace by the server that replaces it. The client reads the server's
answer to its own `Attach` before it sends anything else, so a server that
turns it away is reported by the reason it gave; and when a server was
retired on the way in, the client says so, since every agent that server
ran was relaunched rather than kept.

> `crates/uze-terminal/src/runtime/tests.rs::a_second_client_attaches_to_a_live_server_of_another_build`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_of_another_release_is_replaced_whatever_image_it_runs`
> `crates/uze-terminal/src/runtime/tests.rs::the_listener_is_told_apart_by_what_it_runs`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_that_answers_this_builds_handshake_serves_it`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_that_cannot_answer_is_never_taken_for_one_that_can`
> `crates/uze-terminal/src/runtime/tests.rs::an_attach_replaces_only_a_server_it_can_name`
> `crates/uze-terminal/src/runtime/tests.rs::the_answer_to_an_attach_is_the_snapshot_or_the_reason_there_is_none`

### One workspace, one server

A server holds an advisory claim on the persisted workspace for as long as
it exists, taken beside the workspace under `$UZE_HOME` rather than in the
runtime directory a `/tmp` cleaner can take away. A second server refuses to
restore a workspace another live one holds, so an endpoint that vanishes
under a running server can never turn one set of agents into two — and the
server that holds it puts itself back at the endpoint instead, under the
same flag the shutdown takes, so the two orderings are the only two there
are. Only a lock another process actually holds reads as contention: a
filesystem that cannot lock at all surfaces as the I/O failure it is,
rather than as a server to go and stop that does not exist.

> `crates/uze-terminal/src/runtime/tests.rs::a_second_server_refuses_to_restore_a_workspace_another_one_holds`
> `crates/uze-terminal/src/runtime/tests.rs::a_workspace_claim_is_exclusive_and_released_with_its_holder`
> `crates/uze-terminal/src/runtime/tests.rs::only_a_held_lock_reads_as_another_server`

### A pane's identity is its own

A pane's environment carries only what that pane's launch put there, and a
shim identity stamp is read only from the process it was stamped for.
Without both, every plain shell under a `uze` started inside a shimmed agent
reported as that agent, persisted as one, and was relaunched as one.

> `crates/uze-terminal/src/runtime/tests.rs::a_pane_does_not_inherit_the_servers_shim_identity`
> `crates/uze-terminal/src/runtime/tests.rs::foreground_status_ignores_a_shim_identity_stamped_for_another_process`

### The runtime serves the person, and a pane may only open a space or read usage (ADR-056)

Reaching the endpoint proves only that a process runs as this user. A
connection whose peer the kernel places inside one of the runtime's panes
may open a space and is told its label, or read the workspace's usage,
which names no tab, space, agent or launch; nothing else. Attaching and
stopping take the key each server writes for the user alone beside its
claim. Another user is refused before anything is read, and connections
that have not yet said who they are are bounded.

> `crates/uze-terminal/src/runtime/tests.rs::a_process_inside_a_pane_may_open_a_space_or_read_usage_and_nothing_else`
> `crates/uze-terminal/src/runtime/tests.rs::a_client_without_the_runtimes_key_is_refused`
> `crates/uze-terminal/src/runtime/tests.rs::connections_that_never_say_who_they_are_are_bounded`
> `crates/uze-platform/src/process.rs::tests::what_a_pane_started_belongs_to_it_and_the_person_does_not`

### A stopped server's pid is never signalled

`stop` and `attach` act on the pid the claim records only while the claim
is held, and only when that pid still started at the moment the record
says; a server that stops cleanly erases the record.

> `crates/uze-terminal/src/runtime/tests.rs::a_free_claim_names_nobody_to_stop`
> `crates/uze-terminal/src/runtime/tests.rs::a_claimant_is_named_by_its_start_time_as_well_as_its_pid`
> `crates/uze-terminal/src/runtime/tests.rs::a_server_withdraws_its_record_when_it_lets_go`

### What reaches a pane on UZE's behalf is text

An instruction UZE submits into an agent's pane — the project's own line
for the state the work is in — carries no control character, is bounded, is
framed as a paste where the pane asked for one, and is never sent into an
agent mid-turn or on top of text the operator typed.

> `src/ui/orchestrator/input.rs::tests::a_notice_reaches_a_pane_as_text_and_one_submission`
> `src/ui/orchestrator/tests/delivery.rs::an_instruction_is_refused_over_text_the_operator_typed`
> `src/ui/orchestrator/tests/delivery.rs::an_automatic_send_into_a_busy_agent_is_held_back`

### An agent is its launch, not its identifier

A claim to be an agent is the identifier, the directory and the secret
that agent's latest launch was issued; the record keeps only the secret's
digest. The identifier and the directory are the caller's to set, so
neither proves anything without the key.

> `crates/uze-workspace/src/conversation.rs::tests::a_claim_no_record_backs_has_no_owner`
> `crates/uze-application/src/application/services/tasks/tests.rs::naming_tests::a_process_that_is_not_the_agent_has_nothing_to_name`

---

## Agent session continuity (`add-agent-session-continuity`)

### A conversation belongs to a task, never to a directory

What an agent resumes is recorded against the task, in UZE's own state
outside every checkout. A slot reset keeps it, a slot recycled for the next
task never inherits it, and a task given its checkout back finds what it
left.

> `crates/uze-workspace/src/conversation.rs::a_recycled_slots_new_task_finds_nothing_the_previous_one_left`
> `crates/uze-workspace/src/conversation.rs::a_verified_claim_resolves_to_its_own_record_wherever_inside_its_directory`

### A conversation id is never read as an option or a path

A conversation id comes back from a store the agent can write — a
harness's transcripts, rollouts or index — and leaves as a word of the
harness's command line and a file name. Only `SessionId::parse` makes one,
stored records included: letters, digits, `-` and `_`, beginning with a
letter or digit. Each integration also requires its harness's own shape
(a UUID; `ses_…` for OpenCode) before it observes one.

> `crates/uze-core/src/delivery/session.rs::tests::a_value_shaped_like_an_option_or_a_path_is_not_an_identifier`
> `crates/uze-core/src/delivery/session.rs::tests::a_stored_identifier_is_read_through_the_same_check`
> `crates/uze-integrations/src/codex/session.rs::tests::a_rollout_naming_an_option_is_never_observed`
> `crates/uze-integrations/src/claude/session.rs::tests::a_transcript_not_named_by_claude_code_is_never_observed`
> `crates/uze-integrations/src/antigravity/session.rs::tests::an_index_entry_not_named_by_the_harness_is_not_a_conversation`
> `crates/uze-integrations/src/opencode/session.rs::tests::only_an_identifier_of_opencode_s_shape_is_a_conversation`

### An agent is what its launch carried, verified twice (`identify-agents-at-launch`)

Which agent a process is comes from the identity its launch stamped into
the pane's environment — persisted with the tab, respawned with it, echoed
back to the client — and never from the directory it stands in. Every
reader verifies the stamp twice before acting on it: the project's records
name it, and the directory is the one the record gives that agent. An
identifier nobody recorded, or one claimed from outside its own directory,
is no identity at all; two records over one directory are told apart by
the identifier alone. The name of the variable has one owner, the terminal
runtime's launch vocabulary, and core never spells it.

> `crates/uze-terminal/src/runtime/tests.rs::a_launch_environment_reaches_the_first_process`
> `crates/uze-terminal/src/runtime/tests.rs::a_launch_environment_survives_a_restart`
> `crates/uze-terminal/src/runtime/tests.rs::a_shell_respawn_carries_no_launch_environment`
> `crates/uze-terminal/src/runtime/tests.rs::a_pane_does_not_inherit_the_servers_agent_identity`
> `crates/uze-workspace/src/conversation.rs::a_claim_no_record_backs_has_no_owner`
> `crates/uze-workspace/src/continuity.rs::two_agents_in_one_directory_keep_their_own_conversations`
> `tests/acceptance/session_continuity.rs::an_identity_claimed_from_the_wrong_directory_is_launched_untouched`

Reading back which conversation an agent moved to is held to the same
rule. Agents sharing a directory each see the others' conversations as the
newest one there, so a read-back never adopts a conversation another agent
of the project already holds.

> `crates/uze-workspace/src/continuity.rs::a_conversation_another_agent_holds_is_never_taken_over`
> `crates/uze-integrations/src/claude/session.rs::a_conversation_another_agent_holds_is_never_adopted`
> `tests/architecture/layering.rs::architecture_rules_hold` (the identity variable has one owner)

### An identity has an owner, and a launch inside a launch is ordinary

The shim that first reads an identity with no owner takes it, stamping its
own pid; a shim that finds the identity owned by another pid is running
inside that owner's launch — a harness started by a harness — and treats
it as absent. Two processes never share one resume. The agent's own
commands are the owner's children and accept the inherited identity
without applying the rule: a command is not a launch.

> `tests/acceptance/session_continuity.rs::a_launch_nested_inside_an_agents_launch_is_ordinary`
> `tests/acceptance/agent_surface.rs::an_agent_names_its_work_through_the_real_binary`

### A relaunch resumes; the decision is made where every relaunch passes

Resume-or-start is decided inside the launched process, on the launch
boundary — the only place the terminal runtime's own restore reaches, with
no client present. A first launch names or records the conversation; the
next one continues it.

> `tests/acceptance/session_continuity.rs::a_relaunched_agent_resumes_the_conversation_its_task_was_left_in`
> `crates/uze-workspace/src/continuity.rs::a_second_launch_resumes_what_the_first_recorded`

### Continuity never rewrites an invocation and never blocks a launch

An invocation carrying anything of the operator's own is launched exactly as
typed, a launch carrying no identity is untouched wherever it is made — a
managed task's checkout included, because a person typing there is not the
launch UZE composed — and every failure — a conversation the harness no
longer holds, unreadable state, a harness that declares no mechanism —
starts the agent anyway.

> `tests/acceptance/session_continuity.rs::an_invocation_the_operator_composed_is_launched_exactly_as_typed`
> `tests/acceptance/session_continuity.rs::a_launch_carrying_no_identity_is_launched_untouched_even_inside_a_slot`
> `crates/uze-workspace/src/continuity.rs::a_conversation_the_harness_no_longer_holds_starts_a_new_one_and_says_so`
> `crates/uze-workspace/src/continuity.rs::unreadable_state_still_launches_the_agent`

### An override never displaces what UZE composes for a launch (`launch-overrides`)

An agent's launch overrides are spliced after what UZE prepends, before a
first turn a flag or `--` carries and after a bare positional one, and
what turns memory off comes after them, so a resume, a briefing channel or
a first turn is never pushed aside or taken as an override's value. A flag, a
configuration key or a variable that collides with what UZE composes on
that launch — a resume or session flag, a variable UZE or the integration
manages, a key memory-off sets — is left out before the harness starts, on
a launch the shim composes and on a bare one alike, and the note naming it
says the flag's spelling or the variable's name, never its value.

> `tests/integrations/launch_overrides.rs::an_override_of_what_uze_composes_never_reaches_any_harness`
> `tests/integrations/launch_overrides.rs::a_resumed_launch_takes_its_overrides_after_the_resume_on_every_harness`
> `tests/integrations/launch_overrides.rs::a_first_turn_keeps_its_place_beside_the_overrides_on_every_harness`
> `tests/integrations/launch_overrides.rs::a_bare_first_turn_is_never_taken_as_a_variadic_flags_value`
> `tests/integrations/launch_overrides.rs::memory_off_comes_last_and_leaves_out_the_override_it_collides_with`
> `crates/uze-workspace/src/overrides.rs::what_uze_owns_is_left_out_naming_it_and_never_its_value`
> `crates/uze-workspace/src/overrides.rs::a_key_composed_after_the_plan_is_left_out_then`
> `crates/uze-workspace/src/continuity.rs::a_recorded_override_uze_now_owns_is_left_out_and_said`
> `crates/uze-application/src/application/services/tasks/tests.rs::a_harness_without_its_launcher_is_handed_its_overrides_by_the_client`
> `tests/acceptance/session_continuity.rs::a_relaunched_agent_with_overrides_still_resumes_its_conversation`

### An agent's claim needs its launch key, and no key is no proof

A launch key proves a process was started by its agent's launch. A record
holding no key digest admits no claim, whatever the claim offers: absent
proof is no proof (audit WKS-5). A subagent is issued a key at split that no
process holds, so nothing acts as it through the agent verbs. An agent placed
before keys existed is an ordinary invocation until its next placement.

> `crates/uze-workspace/src/conversation.rs::a_record_issued_no_key_admits_no_claim`
> `crates/uze-application/src/application/services/work/tests.rs::a_subagents_record_admits_no_claim_without_its_key`
> `tests/acceptance/session_continuity.rs::an_agent_placed_before_launch_keys_is_an_ordinary_invocation`

### An agent's pane cannot reach the person's endpoint

Where the kernel scopes abstract sockets (Linux, Landlock ABI 6), a pane
the runtime launches a program in is sealed, and attaching and stopping are
served only at an endpoint the seal keeps it from. Leaving the pane's
session and reading the key gets it nothing (audit TERM-1). A process that
runs confined is never the person to `uze workspace allow` (audit WKS-4),
and spaces a pane opens are bounded and unpersisted until visited (TERM-2).

> `crates/uze-platform/src/seal/linux.rs::a_sealed_process_cannot_reach_the_endpoint_however_it_leaves`
> `crates/uze-terminal/src/runtime/tests.rs::a_process_that_escapes_its_pane_cannot_attach_even_with_the_key`
> `tests/acceptance/command_approval.rs::a_confined_process_cannot_approve_stripped_of_its_stamp_and_given_a_terminal`
> `crates/uze-terminal/src/runtime/tests.rs::spaces_opened_unseen_are_bounded_and_never_persisted`

### An agent's context reaches its harness as a path, never as text, and only for UZE's launches

The context composed for an agent — its briefing today — reaches the harness
through the channel its integration declares: an added directory, a hook
given to that one process, or a plugin that finds it by the conversation UZE
assigned. No argument and no environment variable of the launch ever holds
its text, and a launch UZE does not own — the operator's own invocation, or
a harness an agent starts — is composed nothing and given nothing.

> `crates/uze-workspace/src/continuity.rs::a_channel_gives_the_briefing_on_every_launch_and_never_in_argv`
> `crates/uze-workspace/src/continuity.rs::an_operators_own_invocation_is_given_no_context`
> `crates/uze-workspace/src/continuity.rs::every_launch_is_given_its_instructions`
> `crates/uze-integrations/src/opencode/agent_context.rs::the_document_is_written_under_the_assigned_conversation`

### Memory never enters a checkout, and an agent's machine fact waits for the operator

Facts are kept under `$UZE_HOME/state/`, one Markdown document each, never
in a checkout. A machine fact written from an invocation that carries a
launch identity is a proposal: no index lists it until the operator accepts
it, because a machine fact reaches every agent in every project.

> `crates/uze-core/src/project/memory/tests.rs::a_fact_round_trips_through_its_document`
> `crates/uze-core/src/project/memory/tests.rs::a_proposal_reaches_no_index_until_it_is_accepted`
> `crates/uze-application/src/application/memory/tests.rs::a_proposed_machine_fact_reaches_no_agent_until_accepted`
> `src/ui/orchestrator/tests/approval.rs::only_the_operators_accept_keeps_a_proposed_fact`

### A harness's own memory is read, never written; each agent is told one way to remember

Claude's memory is read where Claude keeps it and never written, copied or
redirected; Codex's summary is one entry naming its file. An agent whose
harness writes its own memory is given no instruction to write through UZE,
and no harness's agents are given back the entries that harness keeps.

> `crates/uze-integrations/src/claude/memory.rs::both_front_matter_shapes_are_read_and_the_index_file_is_not`
> `crates/uze-application/src/application/memory/tests.rs::an_agent_writing_its_own_memory_is_told_how_to_read_and_not_how_to_write`
> `crates/uze-application/src/application/memory/tests.rs::an_agent_writing_through_uze_is_told_how_and_sees_every_other_source`

### Every fact is at least named to every agent, and found by its words

Every fact is named before any is given a line, and lines then follow the
ranking, `feedback` first: a line never pushes another fact's name out, and
only what does not fit even as a name is counted. The index takes the room
the briefing leaves and never the bound's. `uze agent memory list <words>`
finds a fact by its body, however its accents were typed, and never reaches
a proposal; the questions it answers over a frozen corpus never fall.

> `crates/uze-core/src/project/memory/tests.rs::guidance_past_the_room_never_pushes_another_fact_out_of_the_names`
> `crates/uze-core/src/project/memory/tests.rs::past_the_room_lines_follow_the_ranking_and_the_rest_are_named`
> `crates/uze-workspace/src/agent_context.rs::the_room_left_is_what_compose_has_left`
> `crates/uze-application/src/application/memory/tests.rs::find_quotes_the_body_line_a_word_is_on_and_says_how_to_read_the_fact`
> `crates/uze-application/src/application/memory/tests.rs::find_never_reaches_a_proposal`
> `crates/uze-application/src/application/memory/corpus.rs::recall_over_the_corpus_never_falls`

### A fact is judged against the checkout and never rewritten for it

A project fact citing a path the reader's checkout does not have is marked
for that reader, in the order an index ranks facts and up to a cap, and the
fact's file is left as written. A file only an agent's branch has is not
missing for that agent.

> `crates/uze-application/src/application/memory/tests.rs::a_fact_citing_what_the_checkout_lacks_is_marked_and_left_as_written`
> `crates/uze-application/src/application/memory/tests.rs::a_file_only_the_agents_branch_has_is_not_missing_for_that_agent`
> `crates/uze-application/src/application/memory/tests.rs::citations_are_judged_in_rank_order_up_to_the_cap`

### Memory never keeps a recognisable credential

`remember` refuses a description or body holding a provider token or a
private key, from an agent and from the operator alike, writes nothing, and
never repeats the value it refused.

> `crates/uze-core/src/project/memory/tests.rs::a_pasted_credential_is_refused_without_repeating_it`
> `crates/uze-core/src/project/memory/credentials.rs::each_provider_shape_is_found_with_its_line`

### A harness without an invisible channel is told so, and pointed at its briefing once

Where a harness declares no channel, or its channel cannot run here, the
briefing falls back to one first turn given to one launch, and status and
doctor say the agent context does not reach that harness.

> `crates/uze-workspace/src/continuity.rs::a_degraded_harness_is_pointed_at_its_briefing_by_the_first_launch_only`
> `crates/uze-workspace/src/continuity.rs::an_unavailable_channel_falls_back_to_the_first_turn`

### The record follows the agent, not the assignment

An identifier written once at launch goes stale the moment the person
clears, forks or switches the conversation. What is recorded is the last one
observed for the task, so what resumes is where the work was left.

> `crates/uze-workspace/src/continuity.rs::a_conversation_the_agent_moved_to_replaces_the_one_it_started_in`
> `crates/uze-workspace/src/conversation.rs::an_answer_to_a_replaced_launch_is_dropped`

### An agent continues on another harness as itself, briefed from outside its checkout (`switch-agent-harness`)

Continuing an agent in another harness relaunches the same agent (its
identity, checkout, branch and label) on a harness this machine registered,
and the harness recorded is the latest launch's. What it is told is a
briefing UZE records once per switch, bounded, in the agent's continuity
record and outside every checkout: Git's facts and a digest of the outgoing
conversation, or Git alone where the harness keeps no transcript UZE reads;
a harness coming back is told only what happened since it left. The
briefing is given, as the agent's context, to every launch of the incoming
harness until the agent commits, and to no other harness; a busy agent is
asked about before its process is ended.

> `crates/uze-application/src/application/services/tasks/switch.rs::tests::a_switched_agent_runs_the_new_harness_in_the_same_place_with_a_briefing_pending`
> `crates/uze-application/src/application/services/tasks/switch.rs::tests::an_isolated_agent_continues_in_its_own_checkout_and_is_briefed_on_its_commits`
> `crates/uze-application/src/application/services/tasks/switch.rs::tests::switching_back_briefs_the_returning_harness_only_on_what_it_missed`
> `crates/uze-application/src/application/services/tasks/switch.rs::tests::a_harness_nobody_registered_is_refused`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::resuming_on_another_harness_records_that_harness`
> `crates/uze-workspace/src/agent_context.rs::tests::a_context_is_written_outside_the_checkout_for_its_owner_alone`
> `crates/uze-workspace/src/briefing.rs::tests::a_conversation_far_larger_than_the_bound_keeps_the_goal_the_summary_and_the_latest_turns`
> `crates/uze-workspace/src/continuity.rs::tests::a_briefing_for_another_harness_is_neither_given_nor_changed`
> `crates/uze-workspace/src/conversation.rs::tests::a_briefing_applies_only_to_the_harness_it_was_written_for`
> `crates/uze-workspace/src/conversation.rs::tests::a_briefing_retires_once_the_checkout_moved_past_its_switch`
> `src/ui/orchestrator/tests/switch.rs::a_busy_agent_is_asked_before_it_is_restarted`
> `conformance/contract/briefing.py` (all four harnesses)

### Continuity is declared per harness, and the matrix is derived from it

A harness says whether UZE may name its conversation, must read the name
back, or has no mechanism at all; the default is none, so a harness nobody
has looked into contributes no argument and reports no conversation. The
published matrix reads that declaration rather than restating it.

> `crates/uze-core/src/delivery/integration.rs::an_integration_that_declares_nothing_contributes_no_session_argument`
> `src/bin/uze-harness-matrix.rs --check` (pre-push; stale docs fail the push)

---

## What UZE persists (`redesign-persisted-state`)

### `$UZE_HOME` is the user's alone

The home is created `0700` and one an older build or a permissive umask
left open is narrowed on the next run: what is under it names every
project, branch and agent on the machine, and the terminal runtime keeps
every tab's command and launch environment, its claim and its key there.

> `crates/uze-core/src/machine/home.rs::tests::the_home_is_this_users_alone`

### A record written in a shape this build knows is carried across, silently

Carrying a record across a version is the product working, not an event.
What a version change means is written once, as a step from one shape to
the next, where the next record can reach it — a release that moved three
shapes at once cost an operator every space they had open over a
difference of one field, because there was nowhere to say what the
difference meant.

> `crates/uze-document/src/lib.rs::tests::an_older_shape_climbs_every_rung_in_order`
> `crates/uze-document/src/lib.rs::tests::a_record_with_no_version_at_all_is_the_first_shape`
> `crates/uze-terminal/src/runtime/tests.rs::a_workspace_from_the_previous_release_is_carried_across_rather_than_set_aside`

### A record from a newer build is never taken

Two builds on one machine is the ordinary state of this repository. A rule
without a direction has them taking turns destroying each other's records,
each saying it had recovered — so a shape ahead of this build is left
exactly as it is, and the operation that needed it is refused.

> `crates/uze-document/src/lib.rs::tests::two_builds_run_alternately_never_destroy_each_others_records`
> `crates/uze-terminal/src/runtime/tests.rs::a_workspace_from_a_newer_build_is_left_exactly_as_it_is`

### What could not be carried is kept, and reaches the operator

A record UZE cannot read is moved aside rather than deleted, under a name
nothing reads as a record — and said, wherever the operator is. The
terminal runtime is a different process from the screen, so it holds what
it could not carry until a client is there to be told; a log that is off
unless `UZE_LOG` is set is not somewhere an operator looks.

> `crates/uze-document/src/lib.rs::tests::bytes_that_are_not_a_record_may_be_set_aside_and_are_kept`
> `crates/uze-terminal/src/runtime/tests.rs::a_client_is_told_what_the_runtime_could_not_carry`
> `crates/uze-core/src/delivery/leftovers.rs::tests::every_set_aside_record_is_found_wherever_it_was_kept`

### The tier a thing sits in is what deleting it costs

Records are what UZE was told or decided, and nothing else on the machine
knows them. Everything else is observation: produced again, or observed
again. A thing must not sit in a tier that claims a different cost than it
has — generated harness content sat one letter from the ledger that
describes it, authoritative-looking and entirely reproducible.

> `crates/uze-core/src/machine/home.rs::tests::nothing_a_record_needs_sits_in_a_tier_that_can_be_deleted`
> `crates/uze-core/src/machine/harness_runtime.rs::tests::the_sweep_keeps_the_tenants_and_nothing_else`

### A harness reads only its own vendor store

Every `$UZE_HOME` path a harness's configuration or discovery files name lies
in that harness's vendor store, `store/<vendor>/`, save the scratch a reader
recreates on demand under `runtime/`. Deleting `runtime/`, `cache/` or
`sources/` therefore changes nothing a harness does, and a default
`uze uninstall`, which removes the program and keeps the stores, leaves every
harness pointed at something that exists.

> `tests/acceptance/store_ownership.rs::no_harness_artifact_names_outside_its_store`
> `tests/acceptance/uninstall.rs::default_uninstall_leaves_every_harness_pointed_at_something_that_exists`

### A purge loses nobody's work in a dots without being told to

`dots/` is the one place in the home that may hold work nobody else has. A
purge looks at every entry there before it detaches anything and again under
the lock it acts in, and stops on a change not committed, a commit no remote
outside the home holds, or a repository it cannot read, submodules included.
Only `--force` goes on. A project's clone is outside the home and is never
removed.

> `tests/acceptance/dots.rs::a_purge_that_would_lose_work_stops_and_force_goes_on`
> `crates/uze-application/src/application/uninstall.rs::tests::a_purge_stops_before_anything_when_a_dots_holds_what_nobody_else_has`
> `crates/uze-dots/src/unshared.rs::tests::what_a_submodule_holds_is_said_at_any_depth`

### No harness starts in a dots on configuration its person has not agreed to

Each integration says which files its harness loads from a directory, the
Lab proves the release looks for no other, and the launcher starts nothing
there until a person agreed to those files as they are.

> `tests/acceptance/dots.rs::no_harness_starts_on_what_a_dots_carries_until_a_person_agreed`
> `conformance/contract/configuration.py`

### The move to `sources/` is fenced before a byte moves

A machine still keeping package bytes under `store/` has its package
registry and receipt ledger written in the new shape first, so an older
build refuses both by name instead of pruning entries whose bytes it cannot
find; only then do the bytes move, one directory at a time, and each
package's digest is recorded from the moved bytes.

> `crates/uze-core/src/package/earlier.rs::tests::the_fence_is_written_and_every_moved_package_gets_its_digest`
> `crates/uze-core/src/package/earlier.rs::tests::the_bytes_move_and_nothing_is_overwritten`
> `crates/uze-core/src/package/store.rs::tests::a_registry_from_a_newer_build_is_refused_and_nothing_is_pruned`

### Every path UZE owns is named in one place

A path composed where it happens to be used is one nothing can enumerate,
and a sweep of what UZE persists — or a rule every document inherits — can
only exist if one place knows them all.

> `tests/architecture/layering.rs::every_path_uze_owns_is_named_in_the_map`

### A project's records are one directory that names its own root

The project id is a one-way hash. It keyed four directories and only one of
them recorded what it meant, so the records could be enumerated and none of
them resolved. One directory, with the root in it, is what makes a
machine-wide sweep possible at all — and makes forgetting a project one
removal.

> `crates/uze-core/src/project/record.rs::tests::a_projects_records_name_the_repository_they_belong_to`
> `crates/uze-core/src/project/record.rs::tests::forgetting_a_project_is_one_removal_and_touches_no_other`
> `crates/uze-core/src/project/record.rs::tests::the_previous_layouts_records_are_carried_into_the_directory`

### Where the work stands belongs to the agent, and to the checkout it is in

Every agent reads where the work in its checkout stands, whether or not
that checkout was cut for it. An isolated agent has one to itself, so the
answer is its own; agents sharing the project's root all read the same
one, which is the truth about where they are. Only *delivering* is
withheld from them: the branch is the operator's, UZE did not cut it, and
rebasing and pushing it is theirs to ask for.

> `crates/uze-workspace/src/task.rs::tests::the_shape_that_kept_the_state_inside_the_isolation_is_carried_across`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::an_agent_in_the_root_creates_no_checkout_and_no_branch_and_shares_the_tree`

### Preserved work answers for the machine, and resumes into its own project

Work is bound to a project and never to a space: an agent's record carries
a base, a branch, a checkout and a target, and nothing about a space. A
space is a group bound to no directory, working in the projects its agents
stand in; resumed work lands in a space working in its project, else the
one in front, and never opens a space of its own.

> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::work_is_found_in_a_project_this_session_never_opened`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::two_projects_sharing_a_branch_name_stay_distinguishable`
> `src/ui/orchestrator/tests/tasks.rs::a_space_works_where_its_agents_stand`
> `src/ui/orchestrator/tests/tasks.rs::neither_a_shell_nor_an_agent_above_the_project_makes_the_space_work_in_it`
> `src/ui/orchestrator/tests/tasks.rs::resuming_a_preserved_task_that_kept_its_checkout_opens_a_stamped_tab`

### Recent lists agents, and offers only what moves each one on

The sidebar's recent mode lists every agent no pane carries, across every
project UZE has recorded, one row per agent: what waits on the operator
first, then the rest, each most recently changed first. Enter does the one
thing that moves a row on — joining a subagent its agent left, resuming
anything else — and only ready work offers delivery. Every recorded agent
is listed, whatever became of its work: delivered, ended with nothing, or
worked in the project's root, since what it said is worth coming back to.
Taking a row away discards only where a branch holds work; elsewhere it
forgets the record and its conversation, which touches no work. Only the
record's age, decided where records are collected, ends a row on its own.

> `src/ui/orchestrator/tests/recent.rs::every_state_lands_in_its_block_with_its_reason_and_its_move`
> `src/ui/orchestrator/tests/recent.rs::what_waits_on_you_comes_first_and_each_block_by_recency`
> `src/ui/orchestrator/tests/recent.rs::a_subagent_ready_to_join_is_one_row_whose_move_is_joining`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::work_whose_repository_is_gone_is_forgotten_by_its_record_alone`
> `src/ui/orchestrator/tests/recent.rs::an_agent_that_worked_in_the_root_is_resumed_or_forgotten`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::every_recorded_agent_is_listed_whatever_became_of_its_work`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::an_agent_that_holds_no_work_is_forgotten_with_its_project_there`
> `crates/uze-application/src/application/services/tasks/tests.rs::placement_tests::handed_over_work_squashed_on_the_forge_reads_as_delivered`

## Runtime projection lifecycle (ADR-014)

### A projection belongs to a project root, and no two share one

Each project root gets its own runtime directory, keyed by its canonical
path. A worktree is a root of its own, so a branch's `AGENTS.md` and Skills
never reach a session working on another — and two sessions on the *same*
root compute the same directory and the same content, so there is nothing to
coordinate between them.

> `crates/uze-integrations/src/claude/runtime.rs::runtime_projection_tests::repeated_projection_for_the_same_project_is_idempotent`
> `crates/uze-integrations/src/claude/runtime.rs::runtime_projection_tests::concurrent_projection_calls_never_degrade_to_passthrough`
> `tests/integrations/runtime_projection.rs::a_destroyed_checkout_loses_its_projection_and_its_repository_keeps_one`

### A projection outlives its project only until the next sweep

Every project's runtime directory records the canonical root it was built
for, and a sweep removes each one whose root is gone — the checkout of a
delivered agent, a worktree deleted by hand, a project moved. Existence of
the root is the only criterion: a projection already current is skipped
rather than rewritten, so mtime says when the project last changed, not when
it was last used, and an age rule would collect exactly the projections that
work. A directory naming no root it can be identified by is swept on the
same terms, and rebuilt by the next launch that needs it.

> `crates/uze-core/src/machine/harness_runtime.rs::tests::a_projection_outlives_its_project_only_until_the_next_sweep`
> `crates/uze-core/src/machine/harness_runtime.rs::tests::a_project_that_still_exists_is_never_swept`
> `crates/uze-core/src/machine/harness_runtime.rs::tests::a_project_directory_that_names_no_root_is_swept`
> `tests/integrations/runtime_projection.rs::a_swept_projection_is_rebuilt_by_the_next_launch`

### The runtime tree has three tenants, and the sweep owns the rest

`runtime/projects/` holds derived projections that outlive every invocation
and die with their project root. `runtime/attachments/` holds what UZE
generates for a harness to read, and `runtime/packages/` the delivered copy
of each package every `${PLUGIN_ROOT}` names; both live as long as what was
delivered rather than any project, and the receipt ledger is what answers
for them. Anything
else directly under `runtime/` is UZE's own output at a path nothing writes
any more, so the sweep removes it, and nothing project-owned is reached
through a projection it collects.

> `crates/uze-core/src/machine/harness_runtime.rs::tests::the_sweep_keeps_the_tenants_and_nothing_else`
> `tests/integrations/runtime_projection.rs::sweeping_a_dead_projection_never_touches_the_project_it_pointed_at`
> `tests/packages/store.rs::uze_home_derives_every_owned_path_from_one_root`

---

## Module boundary (`separate-package-manager-and-workspace`)

### The package manager never depends on the workspace

The workspace's domain is `uze-workspace`, above `uze-core`; `uze-core`
does not depend on it, so the compiler refuses a package-manager module
that names a task, a checkout or a policy. In `uze-application`, which
orchestrates both, the package manager's files and the shared ones are
listed and held to the same rule by a test.

> `tests/architecture/layering.rs::the_package_manager_never_names_the_workspace`

### A workspace setting never fails a package command

`agents.yaml`'s `workspace` section is carried unread by the manifest and
parsed by the workspace, which also owns the `workspace.link`
Git check. A section the workspace would reject still leaves `install` and
`status` able to read the file.

> `crates/uze-workspace/src/declaration.rs::tests::a_workspace_section_the_workspace_rejects_does_not_fail_the_manifest`
> `tests/lifecycle/manifest.rs::a_typo_in_the_manifest_is_named_rather_than_ignored`

### A project declares a policy only by choosing one

The `agents.yaml` UZE creates says nothing about the workspace, not even
commented; choosing a policy adds a `workspace:` section and leaves the
package manager's keys as they were.

> `crates/uze-workspace/src/declaration.rs::tests::a_scaffolded_manifest_declares_no_policy`
> `crates/uze-workspace/src/declaration.rs::tests::choosing_a_delivery_adds_the_section_and_leaves_the_rest_alone`

### No UZE operation changes `AGENTS.md` except to remove a retired region

Nothing UZE runs creates, changes or appends to the operator's
`AGENTS.md`: not a launch, not the workspace client, not `uze install`.
The one writer is the cleanup that takes out the regions earlier releases
wrote, in a main working tree only. A workspace policy or authoring region
goes only while it holds the bytes its identity's digest names, and one
edited by hand is reported and left; a package's instructions region goes
by its shape alone. With the last package region, the `@AGENTS.md` bridge
in `CLAUDE.md` goes too, and a `CLAUDE.md` that held nothing else is
deleted. A linked worktree is never cleaned, and an isolate does not carry
a removal-only change into the agent's branch. One per-project guard
serializes writers of the file, and the architecture suite fails over any
other production file that writes it.

> `tests/architecture/layering.rs::a_retired_region_cleanup_is_the_only_writer_of_agents_md`
> `crates/uze-application/src/application/earlier/regions.rs::tests::a_package_region_goes_by_its_shape_whatever_it_holds`
> `crates/uze-application/src/application/earlier/regions.rs::tests::a_bridge_only_claude_md_goes_with_the_last_package_region`
> `crates/uze-application/src/application/earlier/regions.rs::tests::the_operators_lines_in_claude_md_stay_when_the_bridge_goes`
> `tests/memory/reconciliation.rs::a_package_region_and_a_bridge_only_claude_md_go_together`
> `tests/memory/reconciliation.rs::a_linked_worktree_is_left_as_its_branch_has_it`
> `crates/uze-application/tests/slot_lifecycle.rs::install_in_a_slot_leaves_a_retired_region_as_committed`

> `tests/projection/retired_regions.rs::reconciling_removes_what_an_earlier_release_wrote_and_nothing_else`
> `tests/projection/retired_regions.rs::a_region_edited_by_hand_is_the_operators_now`
> `tests/projection/retired_regions.rs::reconciling_a_project_writes_no_uze_text_into_agents_md`
> `tests/projection/retired_regions.rs::the_workspace_client_only_reads_what_is_left`
> `crates/uze-application/src/application/earlier/regions.rs::tests::a_linked_worktree_is_never_cleaned`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::a_launch_writes_nothing_into_agents_md_anywhere`
> `crates/uze-application/src/application/services/tasks/tests.rs::task_service_tests::isolating_leaves_a_retired_regions_removal_behind_and_carries_the_rest`
> `crates/uze-core/src/project/project_context.rs::tests::a_second_owner_waits_for_the_first`

### No shell file is edited, and the shim is the workspace's

`uze setup` creates the shims and never writes a shell startup file. The
terminal server puts the shims first on every pane's `PATH`, and no command
walks the operator's `PATH` to ask about a shim.

> `crates/uze-application/src/application/tests.rs::runtime_shim_writes_no_shell_file`
> `crates/uze-terminal/src/runtime/tests.rs::the_named_directory_leads_the_pane_path_once`

---

## Architecture seams (`enforce-architecture-seams`)

### The layer direction is a fact, not a convention

No presentation file names `uze_core::` or `uze_integrations`: the CLI and
the TUI consume `uze-application` and nothing below it. The budget that
carried the transition is empty; what remains is `sanctioned` and named —
the runtime shim and the harness matrix, which share the binary crate but
are separate entry points that report on the domain rather than present
it.

> `tests/architecture/layering.rs::architecture_rules_hold`

### Appearance is data, and one vocabulary is the only way to name it

Nothing UZE draws carries a colour value or a glyph of its own. A surface
names what it *is* — a `uze_theme::Token`, a `uze_theme::Symbol` — and the
active theme decides what that looks like, so the TUI's chrome, the CLI's
output, a pane's default and indexed colours, and the palette syntax
highlighting is rendered with cannot drift apart the way four hand-kept
copies of one palette always did. Two adapters translate the vocabulary
into what each surface draws with (ratatui, anstyle) and are the only
places allowed to construct a colour; a colour that genuinely came from
content rather than from the design system passes through
`theme::content`, named so it cannot be mistaken for chrome.

A theme is a file, and a partial one is a whole one. Appearance resolves
as a stack — the built-in default, then the selected glyph set, then any
theme a theme is a variation of, then the theme, then the operator's own
overrides — and merging happens between *declarations* at every level,
never between resolved colours. That is what keeps an ancestor's references alive: repaint the
accent in a variation and everything two layers down written `@accent`
follows. Surfaces and borders are declared as a separation from the
theme's own background rather than as the value they resolve to, which is
what lets a background declaration alone carry a light theme.

The palette and the glyph set are two selections, not one, because they
are facts of different kinds: which marks a terminal can draw belongs to
the font someone installed, and a palette belongs to this afternoon.
Neither selection reads or writes the other's half. And UZE never infers
the set — no terminal can be asked which font it renders with, so the
choice is made by looking at each set drawn in its own glyphs.

UZE's own themes and glyph sets carry no emoji — an emoji is a different
font family, a width that varies by terminal, and a picture that ignores
the hue carrying the meaning. Colours bound to a hue by contract are the one thing that does
not follow a meaning: the sixteen a program inside a pane names by index are literal,
because index 2 is *green* to whatever emitted it.

> `tests/architecture/layering.rs::architecture_rules_hold`
> `tests/architecture/layering.rs::no_chrome_glyph_is_written_where_it_is_drawn`
> `crates/uze-theme/src/load.rs::the_default_carries_the_palette_that_shipped`
> `crates/uze-theme/src/load.rs::a_light_theme_gets_light_surfaces_from_the_background_alone`
> `crates/uze-theme/src/load.rs::the_terminals_own_sixteen_keep_their_hues_when_a_theme_repaints_a_meaning`
> `crates/uze-theme/src/load.rs::no_bundled_glyph_is_an_emoji`
> `src/theme.rs::a_variation_resolves_over_the_theme_it_varies`
> `src/theme.rs::the_operators_overrides_outlast_the_theme_they_are_applied_over`
> `src/theme.rs::a_glyph_set_applies_under_a_theme_that_declares_no_symbols`
> `src/theme.rs::a_themes_own_symbol_wins_over_the_selected_set`
> `src/theme.rs::the_operators_overrides_win_over_the_set_and_the_theme_both`
> `crates/uze-core/src/appearance.rs::the_two_choices_do_not_overwrite_each_other`
> `src/ui/tests/settings.rs::each_glyph_set_is_previewed_in_its_own_glyphs`
> `src/progress.rs::the_cli_and_the_tui_resolve_a_shared_token_to_the_same_colour`
> `src/ui/orchestrator/tests/drawing.rs::the_palette_a_pane_is_told_about_is_the_one_being_drawn`
> `crates/uze-terminal/src/runtime/tests.rs::osc_background_and_foreground_queries_get_answered_instead_of_hanging`

### An extension describes; the host draws

An extension answers with a `view::View` and never receives a frame,
computes a rectangle, or names a colour. The host resolves semantic roles
against the one palette, wraps the content, and derives every click target
from what it actually drew — so layout has a single owner rather than two
sides computing the same geometry. Syntax highlighting is the one thing
that travels as colour, because it comes from a theme the extension ships
rather than from the host's design system.

> `src/ui/extension_view/tests.rs::a_click_target_comes_from_what_the_host_drew`
> `src/ui/extension_view/tests.rs::chrome_uses_the_hosts_palette_and_content_keeps_its_own`
> `crates/uze-extensions/src/code/tests.rs::the_view_names_meaning_rather_than_colour`

### An extension's page opens on a press, and as it was drawn

An address leaves for the person's browser only when they press what shows
it. The type that carries one out of an extension is made from a gesture, and
a gesture is made only where the terminal's events are read, so no source,
script, program, agent event or clock reaches one. The address is judged
whole, after its values are filled, by the one validator: `https`, the full
name of a site the operator accepted, no port and no user name. What is
pressed is what the frame drew for long enough to be read, the host's own
notice of the site stands over anything the extension says, and a question
opens only an address it showed whole. The record is asked again at each opening, and a record that cannot be read opens nothing.
What the address says may be anything the extension reads, which the consent
states.

> `tests/architecture/layering.rs::a_gesture_is_made_where_input_is_read`
> `crates/uze-contract/src/web.rs::tests::an_address_is_printable_ascii_of_an_allowed_host`
> `crates/uze-extensions/src/declared/link_tests.rs::no_answer_opens_an_address`
> `src/ui/orchestrator/tests/declared_links.rs::what_is_pressed_is_what_was_named`
> `src/ui/orchestrator/tests/declared_links.rs::an_actions_key_opens_what_it_would_have_for_long_enough`
> `src/ui/orchestrator/tests/declared_links.rs::nothing_an_extension_says_stands_where_a_site_is_named`
> `src/ui/orchestrator/tests/declared_links.rs::a_question_that_cannot_show_the_address_offers_only_a_copy`
> `src/ui/orchestrator/tests/declared_walks.rs::what_is_typed_goes_where_the_frame_says_in_any_order`
> `tests/lifecycle/extension_consent.rs::a_site_opens_only_while_it_stands_accepted`
> `journeys/suites/04-workspace/38-a-link-opens-the-page-it-names.yml`

### The terminal's link over a link is the host's

The sequence that makes a terminal follow a link itself is written by the
last pass of a frame, over the cells a link still holds, from the judged
address and nothing else. Whatever covers a link takes it away, and a control
in an extension's text never becomes one.

> `tests/architecture/layering.rs::one_module_writes_the_terminals_link`
> `src/ui/hyperlink/tests.rs::a_sequence_holds_the_address_and_nothing_else`
> `src/ui/hyperlink/tests.rs::what_covers_a_link_takes_it_away`
> `src/ui/hyperlink/tests.rs::a_link_drawn_over_another_has_its_cells_to_itself`

### An extension reaches nothing it was not handed

No `UzeHome`, no Store, no receipts, no `uze-application` — and no process,
no filesystem, no environment. Everything outside the extension's own
memory arrives through `uze_extensions::Host`, which the workspace client
implements in one named place.

An extension is code UZE runs in its own process, a different trust class
from plugin bytes a harness reads. Being a pure function of what it is
handed is what makes that tractable: a capability the host never granted is
one it can withhold, and a sandbox is a property of the loading mechanism
rather than something added afterwards. A `&mut Frame` could not cross a
process boundary; neither can a `fork()`.

The grant is no longer read-only — the file explorer saves and deletes —
and that is exactly why it is worth stating where the writing happens.
`Host::write_file` refuses a path that is not already a file, so a save
can only ever mean "save this file" and never "create whatever this string
names"; `Host::delete_file` refuses a directory, because a recursive
removal is a different act from the one a single keystroke describes, and
is `Host::delete_dir`, a grant of its own that refuses anything but a real
directory, so a link is never followed into what it points at.
`Host::rename_path` gives a new name and nothing more: it refuses a target
in another directory and one that already exists, since `rename(2)` would
replace it without a word. Each refusal is the host's, behind the
surface's own confirmation, and all of them live in
`src/ui/extension_host.rs` and nowhere else.

> `tests/architecture/layering.rs::architecture_rules_hold`
> `src/ui/extension_host.rs::the_write_grant_is_narrower_than_the_filesystem`
> `src/ui/extension_host.rs::a_rename_neither_moves_nor_overwrites`
> `src/ui/extension_host.rs::a_directory_is_deleted_whole_by_its_own_grant`
> `src/ui/extension_host.rs::deleting_a_directory_never_follows_a_link_into_its_target`

### Git's exit code is reported, never classified by the transport

`uze-git` hands back what Git said. What a non-zero exit *means* is a
property of the subcommand — `diff` reporting differences, `rebase`
reporting a conflict, `rev-parse --verify` reporting a missing ref — and
flattening that into one error is how two callers ended up with two
incompatible conventions over the same binary. Reads and writes are
separate entry points so a repository write lock has one place to live,
and so a status view never blocks behind one.

> `crates/uze-git/src/lib.rs::a_non_zero_exit_is_reported_not_flattened_into_an_error`

### Git is spawned in exactly two places, for two different threat models

`uze-git` drives the operator's own checkout, so their configuration
applies. `acquisition::git` clones untrusted remote repositories, so it
strips all Git configuration instead — `GIT_CONFIG_NOSYSTEM`,
`GIT_CONFIG_GLOBAL=/dev/null`, hooks disabled, no submodules, no prompt,
SSH in batch mode refusing an unknown host key. What it admits is named:
the operator's network (proxy, certificate authority) on every attempt,
and on an authenticated one their environment minus `GIT_*` and their
`credential.*` settings with their URL scopes, replayed through
`GIT_CONFIG_COUNT` so nothing secret reaches argv; the authenticated HTTPS
attempt follows no redirect, and the anonymous one has no `HOME`, so no
`.netrc`. Plain HTTP reaches only loopback. Merging the two spawns would be
wrong in both directions; a third is what the rule prevents.

> `tests/architecture/layering.rs::architecture_rules_hold`
> `tests/packages/access.rs::the_operators_aliases_and_filters_do_not_run`
> `tests/packages/access.rs::a_redirect_never_carries_the_credential_to_another_host`
> `tests/packages/access.rs::a_private_marketplace_is_reached_through_a_url_scoped_credential_helper`
> `crates/uze-core/src/package/acquisition/git.rs::tests::the_operators_network_and_credentials_are_read_with_their_scopes`

### No command ships without a performance decision

The leaf list is derived from `clap`'s own grammar rather than maintained
beside it, and checked both ways: a command added without a
`PerformanceClass` fails by name, and a classification for a command that
no longer exists fails by name. Verified by adding each in turn and
watching the test refuse.

> `src/command_performance.rs::every_cli_command_is_classified`
> `src/command_performance.rs::every_named_performance_test_exists`

### Every budgeted path is timed on its own, in a world where a probe shows

Each `Budgeted` command's application call is timed on a fresh
application — no in-process memo, only what is on disk — against a
harness that sleeps half a second per detection probe and a marketplace
whose repository was deleted after registration. The ceiling is 25 ms,
best of three, in a debug build: half of what the spec promises a person
on a release build, set where a regression shows. The bootstrap that
precedes every command is held to the same ceiling and to a second claim
a clock cannot make: run warm, it leaves every file under `UZE_HOME` as it
found it.

> `crates/uze-application/tests/performance.rs`
> `tests/cli/budget.rs::a_warm_read_only_command_writes_nothing_under_uze_home`

### A marketplace listing never clones

What a marketplace registered by URL offers is answered from a cached
checkout, filled by the clone `market add` already makes and refilled at
most once an hour; the repository can be unreachable, or gone, and the
listing, the plugin picker and a plugin's inspection still answer. A
local marketplace is read where it is, every time.

> `tests/cli/budget.rs::a_marketplace_registered_by_url_is_listed_without_its_repository`
> `crates/uze-application/tests/performance.rs::market_list_and_inspect_meet_the_budget_without_the_repository`
> `crates/uze-application/src/application/marketplace_catalogue.rs::tests::a_local_marketplace_is_read_where_it_is`

### Every action is one trace, and every entry point is a span

A command, a key in the TUI and a shim launch each open a root span;
every public method of an application service opens one under it, named
for what the person asked, with the id or path it acts on and the error
when it fails; every process UZE runs — Git, a clone, a vendor CLI, a
provisioning installer, a hook handler — is a span with how it ended. A
TUI worker thread enters the span that started it, so what a key caused
stays under the key. Held by a scan, not by memory: an entry point added
without `#[tracing::instrument]` fails by name.

> `tests/architecture/instrumentation.rs::every_application_entry_point_is_a_span`
> `crates/uze-application/src/application/tracing_tests.rs::a_service_call_is_one_span_tree`
> `crates/uze-git/src/lib.rs::tests::every_invocation_is_a_span_with_its_exit_code`

### A harness lives on this machine's filesystems

Resolving a harness executable — for detection, its fingerprint, the
runtime shim and the check that the shim is first — skips `PATH` entries
on a `9p` mount, the filesystem a Windows drive is inside WSL. A stat
there is a network round trip, a `PATH` inherited from Windows carries a
dozen of them, and a harness UZE integrates keeps its state under `$HOME`
on this side.

> `crates/uze-platform/src/mounts.rs::tests::a_windows_drive_mounted_into_wsl_is_a_network_mount`

## Declared extensions (`extension-manifest-and-scripts`)

### The declared engine builds what it draws only through `Clean`

Everything a declared extension hands the host is somebody else's text:
the data a script or a fixture answered, an envelope's notice and toast,
the reason the runner gives for a failure, which quotes the script. Each
reaches a `Span`, a badge, a title or a toast through
`uze_contract::Clean` where the engine takes it, so a terminal control or
a bidi override is drawn inert rather than performed. A `view::Span` is
made there only by `Span::clean`, which takes a `Clean`; a `Clean` is made
only by cleaning, its `Deserialize` included, and is bounded in the cells
a terminal gives it.

> `tests/architecture/layering.rs::the_declared_engine_builds_spans_only_through_clean`
> `crates/uze-contract/src/clean.rs::tests::what_is_deserialized_is_cleaned`
> `crates/uze-extensions/src/declared/tests.rs::an_escape_sequence_in_data_is_drawn_inert`
> `crates/uze-extensions/src/declared/source_tests.rs::a_reason_the_host_gives_is_drawn_inert`
> `crates/uze-extensions/src/declared/action_tests.rs::an_actions_envelope_toasts_says_its_notice_and_refreshes`

### Only the runner asks by declaration

The declared engine asks the host for an answer by identity and
declaration id (`Host::answer(Question)`), never with argv or a script's
text, and nothing but the declared engine asks it: in `src/`, only
`src/ui/extension_host.rs` names a `Question`, to pass it to
`ExtensionRunner`. What answers a declaration is the runner's to find, so
there is one path from a source to whatever runs.

> `tests/architecture/layering.rs::only_the_declared_engine_asks_a_source`
> `crates/uze-application/src/application/extensions/runner.rs::tests::a_fixture_is_answered_by_the_same_path_without_consent`

### Consent comes before the first run

A script runs only once the operator consented to the extension's grants
and enabled it in the place asking (the agent's project, or its folder
where it belongs to none) or everywhere; until then the runner withholds,
says why, and runs nothing. Disabling stops a remembered answer at once,
since the state is judged before the session's cache is looked at, and a
running resident at its next call. An extension that only declares
fixtures needs no consent.

> `crates/uze-application/src/application/extensions/runner.rs::tests::a_script_answers_only_once_consented_to_and_enabled_in_the_project`
> `tests/lifecycle/extension_consent.rs::a_script_runs_only_once_consented_to_and_enabled_in_its_project`
> `tests/lifecycle/extension_consent.rs::a_fixtures_only_extension_needs_no_consent`
> `crates/uze-application/src/application/extensions/runner.rs::tests::a_running_resident_is_held_to_the_project_whose_checkout_it_was_handed`

### Where an extension stands is one question

The runner, the report, the workspace's own answers, what it draws and the
agent bridge all read one `ExtensionPlace`: the place an extension is
enabled in, and the checkout it may use there or the typed reason there is
none. What the operator reads before enabling is what then runs, and what
is drawn is judged again when the directory changes under it.

> `crates/uze-application/src/application/extensions/report.rs::tests::the_report_says_of_a_directory_what_the_runner_does_there`
> `src/ui/orchestrator/tests/declared_anywhere.rs::a_folder_that_becomes_a_checkout_or_stops_being_one_is_seen`
> `src/ui/orchestrator/tests/declared_events.rs::an_observer_is_told_nothing_of_an_agent_whose_place_is_a_guess`

### A place is never a root the checkout rules refuse

The home directory, a volume's root, UZE's own directory and a temporary
one are nobody's place because a repository or a marketplace is there: a
directory under one is its own place, with its own enabling and store. Only
an `agents.yaml` declares such a root a project. Nor does standing inside
another repository's directory, or at a slot's path, make a repository part
of that one's project; and a directory that is gone is no place at all.

> `crates/uze-application/src/application/extensions/place.rs::tests::a_place_is_never_a_root_the_checkout_rules_refuse_unless_declared`
> `crates/uze-application/src/application/extensions/place.rs::tests::a_worktree_of_a_home_directory_repository_is_its_own_place`
> `crates/uze-application/src/application/extensions/place.rs::tests::a_marketplace_in_the_home_directory_is_the_place_of_nothing_under_it`
> `crates/uze-application/src/application/extensions/place.rs::tests::a_repository_inside_another_is_its_own_place`
> `crates/uze-application/src/application/extensions/runner.rs::tests::a_directory_that_is_gone_is_no_place_to_run_in`
> `src/ui/orchestrator/tests/declared_anywhere.rs::nothing_of_an_extension_is_drawn_where_the_directory_is_gone`

### A read or a program needs a checkout, and says so by type

Outside a checkout an extension still fetches, keeps its store and calls
its MCP servers. Reading files and running a program are refused with a
type: a source is absent there, drawing nothing, and what the operator
pressed fails with the reason. No wording of a script's own failure is
taken for that refusal.

> `crates/uze-application/src/application/extensions/runner.rs::tests::a_source_that_only_fetches_answers_outside_a_checkout`
> `crates/uze-application/src/application/extensions/runner.rs::tests::in_a_home_directory_repository_a_fetch_answers_and_a_read_does_not`
> `crates/uze-application/src/application/extensions/runner.rs::tests::a_running_resident_wanting_a_checkout_fails_where_there_is_none`
> `src/ui/orchestrator/tests/declared_anywhere.rs::outside_a_checkout_the_part_that_needs_one_is_absent_and_the_rest_is_drawn`
> `src/ui/orchestrator/tests/declared_anywhere.rs::an_action_that_needs_a_checkout_says_why_it_failed_outside_one`

### A nested project is not handed the checkout around it

Enabled in a project declared below a repository's root, an extension reads
nothing of that repository unless it is enabled in the project owning it.
It is the same place in the primary checkout and in every slot.

> `crates/uze-application/src/application/extensions/runner.rs::tests::enabling_in_a_nested_project_does_not_hand_over_the_checkout_around_it`
> `crates/uze-application/src/application/extensions/runner.rs::tests::a_nested_project_is_judged_alike_in_the_primary_checkout_and_a_slot`
> `crates/uze-application/src/application/extensions/place.rs::tests::a_nested_project_is_the_same_place_in_every_checkout`

### The workspace answers about files only where an extension may read

`applies-when`, `paths.changed`, `checkout.changed` and `open-path` are
answered without a script having asked, so they are answered only where the
extension has a checkout. Elsewhere the path is absent, nothing changes and
nothing opens.

> `crates/uze-application/src/application/extensions/watch.rs::tests::files_are_answered_about_only_where_the_extension_may_read_them`
> `src/ui/orchestrator/tests/declared_events.rs::nothing_is_watched_where_the_extension_has_no_checkout`
> `src/ui/orchestrator/tests/declared.rs::a_view_that_asks_for_a_copy_or_a_path_gets_the_clipboard_or_the_code_surface`

### Checkouts of one project do not share an answer

A remembered answer is one directory's, in one checkout and one place.

> `crates/uze-application/src/application/extensions/runner.rs::tests::two_slots_of_one_project_keep_separate_answers`
> `crates/uze-application/src/application/extensions/runner.rs::tests::an_answer_is_not_served_in_another_place_over_the_same_directory`

### The identity keys the record

A consent is recorded by `<id>@<marketplace>`. An extension of the same id
from another marketplace is a stranger: it inherits neither the consent nor
the projects it was enabled in, and neither does one that a plugin carried
before an extension was an entry of its own.

> `crates/uze-workspace/src/extensions/consent.rs::tests::a_same_named_extension_of_another_marketplace_is_a_stranger`
> `crates/uze-workspace/src/extensions/consent.rs::tests::a_consent_given_to_a_plugins_extension_is_asked_again`
> `crates/uze-workspace/src/extensions/consent.rs::tests::enabling_belongs_to_one_project`

### What runs is what was digested

The runner reads the extension's directory once into memory, judges the
consent against that load's digest and runs the script's bytes from the
same load: a save is a new question, and the digest an applied update
records is the one of the bytes that answered.

> `crates/uze-application/src/application/extensions/runner.rs::tests::what_runs_is_the_load_whose_digest_was_accepted`
> `crates/uze-application/src/application/extensions/compiled.rs::tests::a_fixture_is_read_from_the_loaded_bytes`
> `crates/uze-application/src/application/extensions/compiled.rs::tests::a_load_digests_what_it_compiled`

### An update that widens the grants is held

An update under the same grants or fewer is applied and its digest
recorded; one that wants a grant nobody accepted is held, naming the new
grant, and runs nothing until the operator consents again. A grant a
narrowing dropped is asked for again when it returns.

> `tests/lifecycle/extension_consent.rs::an_update_is_held_by_a_new_grant_and_applied_under_the_same_or_fewer`
> `crates/uze-application/src/application/extensions/runner.rs::tests::an_update_that_widens_the_grants_runs_nothing_until_consented_to`

### Enabling is refused inside an agent's pane

Consent and enabling are a person's answers. Asked from an agent's pane
(a process carrying the stamp of an agent UZE launched) both are refused,
as `uze workspace allow` refuses a project's commands; disabling never is.

> `tests/lifecycle/extension_consent.rs::an_agents_pane_can_neither_consent_nor_enable`

### An extension's program is started from one place

The program runner in `uze-core` (`machine::extension_program`) is the
only code that starts an extension's program or the `__confine` helper,
and the helper's own command the only caller of
`uze_platform::confine::enter`. Consent, pinning, the bounds and the
confinement are all on that one path, so no program runs around them.

> `tests/architecture/layering.rs::only_the_program_runner_starts_an_extension_program`

### A program runs where it was pinned, from the bytes that were digested

An `exec:` name runs from the real path recorded when the operator
allowed the extension, never a `PATH` search at run time, and never from
beneath the project, UZE's home or a temporary directory. A packaged
program runs from a copy of the consented load, in its run's own
directory, so a file changed on disk since is not what runs.

> `crates/uze-core/src/machine/extension_program.rs::tests::a_program_is_pinned_to_its_real_path_and_never_beneath_the_project`
> `crates/uze-workspace/src/extensions/consent.rs::tests::programs_accepted_unconfined_are_asked_again_on_any_update`

### A confined program reaches only what it was granted

Where the machine confines, a program reads the checkout, its Git
directory, its extension and the system; writes only its scratch folder;
connects to no socket; signals nothing outside its run and cannot leave its
process group; inherits no secret of the operator's environment; and is
ended with every process it started past its time or output bound. A run
accepted as confined never runs unconfined: without the helper, or when
the helper cannot apply the confinement, nothing runs.

> `tests/lifecycle/extension_programs.rs::a_confined_program_writes_nowhere_but_its_scratch`
> `tests/lifecycle/extension_programs.rs::a_confined_program_reads_the_checkout_and_nothing_outside_it`
> `tests/lifecycle/extension_programs.rs::a_confined_program_connects_to_no_socket`
> `tests/lifecycle/extension_programs.rs::a_confined_program_cannot_leave_its_process_group`
> `tests/lifecycle/extension_programs.rs::a_helper_that_cannot_confine_runs_nothing`
> `crates/uze-core/src/machine/extension_program.rs::tests::a_token_in_the_environment_does_not_reach_the_program`
> `crates/uze-core/src/machine/extension_program.rs::tests::a_hang_is_ended_with_its_children`

On Windows the same holds through an AppContainer made for the run, in a
Job Object, and its container is gone when the run ends. What a machine
cannot enforce is named as an outcome, the same way on every platform.

> `tests/cli/confine_windows.rs::a_program_reads_its_grants_and_nothing_else`
> `tests/cli/confine_windows.rs::a_program_writes_only_where_it_was_granted`
> `tests/cli/confine_windows.rs::without_network_nothing_answers_and_with_it_the_loopback_still_does_not`
> `tests/cli/confine_windows.rs::another_process_is_out_of_reach`
> `tests/cli/confine_windows.rs::the_run_leaves_no_container_behind`
> `tests/cli/confine_windows.rs::a_write_grant_executes_nothing`
> `tests/cli/confine_windows.rs::without_network_no_name_resolves`
> `tests/cli/confine_windows.rs::nothing_reaches_a_port_it_listens_on`
> `tests/cli/confine_windows.rs::nothing_it_starts_outlives_its_run`
> `tests/cli/confine_windows.rs::processor_time_past_the_bound_ends_the_program`
> `tests/cli/confine_windows.rs::the_program_gets_its_environment_and_its_own_exit_status`
> `tests/cli/confine_windows.rs::a_confinement_that_cannot_be_applied_runs_nothing_and_says_so`
> `tests/cli/confine_windows.rs::a_batch_file_is_refused_rather_than_run`
> `tests/lifecycle/extension_programs_windows.rs::a_confined_program_writes_nowhere_but_its_scratch`
> `crates/uze-platform/src/confine.rs::tests::the_summary_names_what_a_program_can_still_do_and_the_limits_it_lacks`

### An extension's store is its own, bounded, and leaves with it

What an extension keeps is one record per extension and place, a project
or a folder that is in none (or for the machine under `store:global`), at
most 1 MiB, patched only from a
fresh answer of an extension that wants `store`, and removed with the
extension.

> `crates/uze-workspace/src/extensions/store.rs::tests::a_store_is_patched_key_by_key_and_kept_per_project`
> `tests/lifecycle/extension_programs.rs::answers_keep_a_store_and_a_script_runs_a_granted_program`

### A band never resizes the pane it stands over

A band's rows are taken from the agent's pane before the terminal is
sized, so an answer, an empty answer, a source that does not apply there or
a band's withdrawal never sends a resize: the rows stay, blank. Where the
path it or its source names is missing, which is known without an answer,
the rows are not taken. A click on
the pane under a band reaches the agent at the pane's own coordinates. A
band stands only over an agent's own tab, in a place the extension is
enabled in.

> `src/ui/orchestrator/tests/slots.rs::a_band_takes_its_rows_before_the_pane_is_sized_and_no_answer_resizes_it`
> `src/ui/orchestrator/tests/slots.rs::a_click_on_the_panes_first_row_under_a_top_band_reaches_it_as_its_first_row`
> `src/ui/orchestrator/tests/slots.rs::a_band_stands_over_an_agents_own_pane_in_a_project_it_is_enabled_in`

### A composed answer is validated whole before it is drawn

A source answering `output "view"` answers a tree checked against the same
catalog a view file is compiled against, every string cleaned and every
value a literal; a tree that does not validate is refused whole, naming
its first wrong node, and a control may only name an action the manifest
declares.

> `crates/uze-extensions/src/declared/compose.rs::tests::a_tree_that_does_not_validate_names_its_first_wrong_node`
> `crates/uze-extensions/src/declared/compose.rs::tests::a_tree_of_catalog_nodes_becomes_a_view_of_literals`

### A notification is granted, attributed and rate-limited

An answer's `notify` and `sound` go out only from an extension that wants
`notify`, at most one every 10 s and 30 an hour, titled with who said it;
what is dropped is counted in the extension's notice.

> `src/ui/orchestrator/tests/declared_notify.rs::a_notification_is_attributed_sent_once_and_the_next_within_ten_seconds_counted`
> `src/ui/orchestrator/tests/declared_notify.rs::an_extension_without_notify_sends_nothing`
> `crates/uze-extensions/src/declared/notify.rs::tests::thirty_an_hour_and_then_none_until_the_first_is_an_hour_old`

### An agent's report moves what is drawn, never what is allowed

What an agent reports (`uze agent report`) lands in a bounded journal and
reaches only the extensions holding `agent:observe`, as `agent.*` events
with a scrubbed tool and a path kept only inside the agent's checkout. It
asks sources again and draws; it grants nothing.

> `src/ui/orchestrator/tests/declared_events.rs::an_agents_report_asks_the_source_of_an_extension_observing_agents`
> `src/ui/orchestrator/declared/bridge.rs::tests::a_report_keeps_only_a_path_inside_the_checkout_and_a_scrubbed_tool`
> `tests/cli/agent_report.rs::a_report_from_no_agent_takes_nothing_and_still_exits_well`

### An extension types into an agent only through the bridge, shown first and never queued

An extension's prompt is shown to the operator (text, agent, extension)
before it is typed, typed only into a ready agent whose harness holds its
pane and that waits on no approval, within the bridge's rates; otherwise
it is refused with the reason and dropped. F8 holds every write. The
project's instructions and the bridge are the only writers into a pane.

> `src/ui/orchestrator/tests/agent_writes.rs::a_prompt_is_shown_then_typed_once_allowed_and_a_second_in_the_turn_is_dropped`
> `src/ui/orchestrator/tests/agent_writes.rs::a_paused_workspace_takes_no_prompt_and_a_command_character_is_refused`
> `tests/architecture/layering.rs::only_the_bridge_and_the_instructions_type_into_an_agent`

### An image is bounded before and after it is decoded, and read only from the extension or its scratch

An `Image` or a sprite's sheet is a name, never a path: one that leaves
the extension (absolute, `..`, a backslash) or its scratch is refused
before the host is asked. The host reads the installed extension's own
files, or the pictures its program left in its scratch, no further than
8 MiB; a header asking past the 32 MiB of pixels one extension may hold is
refused before anything is allocated, naming the bound; one read is out
per extension at a time, off the drawing thread.

> `crates/uze-extensions/src/declared/media.rs::tests::a_name_leaving_the_extension_or_its_scratch_is_never_read`
> `crates/uze-extensions/src/declared/media.rs::tests::a_file_over_its_bound_is_refused_before_it_is_decoded`
> `crates/uze-extensions/src/declared/media.rs::tests::a_decode_past_what_the_extension_has_left_is_refused_naming_the_bound`
> `crates/uze-extensions/src/declared/media_tests.rs::an_oversized_image_says_its_bound_and_nothing_is_decoded`
> `crates/uze-extensions/src/declared/media_tests.rs::images_are_read_one_at_a_time`
> `tests/lifecycle/extension_programs.rs::the_screen_program_leaves_a_picture_its_views_read_from_scratch`

### A view that asks for nothing new is drawn as it was

A head, a gap between items and a table that answers are each asked for by
the view. Without them a view's cells, its targets and its keys are those it
had.

> `src/ui/extension_view/tree/tests.rs::a_head_changes_no_cell_where_nothing_scrolls`
> `src/ui/extension_view/tree/tests.rs::a_table_lines_its_cells_up_under_their_headings`
> `crates/uze-extensions/src/declared/tests.rs::a_table_with_an_action_hands_it_the_item_of_the_row`
> `tests/packages/authoring.rs::every_fixture_extension_checks_clean`

### A head never puts a row out of reach

A view's head stays only while it takes half the height or less and leaves
three rows; else everything scrolls. Under it, the last row is reached by
the wheel, the page keys and the bar, and a chosen row is brought beneath
the head.

> `src/ui/orchestrator/tests/declared_gestures.rs::a_drawers_head_stays_while_its_list_is_scrolled_paged_and_dragged`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_head_that_outgrows_half_while_scrolled`
> `src/ui/extension_view/tree/tests.rs::a_chosen_row_is_brought_under_the_head_and_never_behind_it`

### Every icon an extension may name draws in every glyph set

The list an extension names icons from and the glyphs the host keeps for
them are the same names, and none is blank in a set UZE ships.

> `src/ui/theme.rs::tests::every_icon_an_extension_may_name_draws_in_every_glyph_set`

### A resident script is stopped at its bounds and never reads the host's chords

Every call into a resident session has the script engine's operations
bound and deadline of its own; the first call that fails stops the
session and its surface names why, and a render asked again only once a
frame was drawn, at most 30 a second. A focused resident surface reads
raw keys and the pointer, but Esc (which lets go of it), F1 and F8 never
reach it and cannot be rebound for it.

> `crates/uze-script/tests/resident.rs::a_runaway_render_is_stopped_at_its_bound_and_the_session_with_it`
> `crates/uze-script/tests/resident.rs::each_call_has_its_own_budget`
> `crates/uze-extensions/src/declared/resident_tests.rs::a_breach_stops_the_session_and_the_surface_names_the_bound`
> `crates/uze-extensions/src/declared/resident_tests.rs::renders_wait_for_a_drawn_frame_and_the_rate`
> `src/ui/orchestrator/tests/declared_resident.rs::a_focused_resident_view_reads_up_and_esc_lets_go_of_it`

### A request reaches only a granted host, and a secret is used, never read

`fetch` reaches only `https://` on a host a `net:` grant names, follows no
redirect, and runs the system's `curl` through the program runner. A
secret preference lives in the keychain, reaches `curl` only on its stdin,
is never handed to a view, a script or an agent, and is scrubbed from every
answer.

> `crates/uze-script/src/fetch.rs::tests::only_https_to_a_granted_host_is_asked`
> `crates/uze-script/src/fetch.rs::tests::a_secret_is_named_never_given`
> `crates/uze-application/src/application/extensions/fetch.rs::tests::the_secret_goes_on_stdin_and_comes_back_scrubbed`
> `crates/uze-application/src/application/extensions/fetch.rs::tests::an_unset_secret_or_an_ungranted_host_requests_nothing`
> `crates/uze-workspace/src/extensions/secrets.rs::tests::a_secret_is_kept_out_of_the_config_file_and_leaves_with_its_extension`

## Harness conformance (`assert-one-capability-contract`)

### Every harness answers the same questions

A capability contract states an outcome and names no vendor; a harness's
bindings say how that harness is driven and carry no assertion. The
contract runs identically against all four, so a check can no longer live
in one vertical with nothing to disagree with it — which is how a Skill
that never reached the model read as an invocation policy working, on
three harnesses, for months.

> `conformance/contract/skill.py`
> `conformance/contract/mcp.py`

### A harness declines out loud, measured, or not at all

A harness that cannot deliver part of a contract says so through
`declare`, which records the measurement that shows the limit still holds,
and the gate passes it only against a registry entry naming the versions it
was measured on. A declaration whose measurement did not run is unproven;
one whose measurement found the control after all escalates; a wildcard
version is refused. Omitting the check is not available, and neither is a
declaration that is a constant: each is a measurement of this run.

> `conformance/tests/test_gate.py::DeclarationTest`
> `conformance/tests/test_lint.py::VerdictsAreObservedTest::test_no_declaration_is_a_constant`

### An absence proves nothing until something proves the surface

Every absence assertion in a contract is gated on a presence assertion.
"the policy hid it" and "the surface was empty" are the same observation
otherwise. `check_absence` already refuses an unsettled turn (ADR-035);
this is the other half of the same defence.

> `conformance/contract/skill.py::_assert_catalog`
> `conformance/tests/test_lint.py::VerdictsAreObservedTest::test_every_absence_names_its_proof`

### The vocabulary is measured, never believed

What a harness calls its tools, and the input fields it hands a hook, are
read from the harness itself: the tools each request declares to the
model, and the name and input a hook with no matcher receives. Two tables
written independently, UZE's binding tables and the Lab's own expectation,
are each held against that measurement and against each other, so a
mistake the two share becomes a disagreement instead of a pass. The last
measurement is committed, so a table edit that contradicts it fails
`cargo test` without Docker; the live run fails when the vendor moves away
from it.

> `crates/uze-integrations/src/hooks/measured_tests.rs::every_bound_tool_and_field_is_one_the_harness_declared`
> `crates/uze-integrations/src/hooks/measured_tests.rs::the_lab_and_the_integration_agree_on_every_alias`
> `conformance/tests/test_vocabulary.py::EvaluateTest`

### The Lab answers a prompt only by a recorded decision

Every prompt a person would meet in front of a capability (folder trust,
hook review, permission dialogs) is answered on screen, the way the person
answers it. A flag, a seeded answer in a fixture home or a bypass is
allowed only where `conformance/DECISIONS.md` records why that prompt is
outside what UZE delivers, and the code site names that decision.

> `conformance/tests/test_lint.py::PromptsAreDecidedTest`
> `conformance/tests/test_lint.py::FixturesAnswerNothingTest`
> `conformance/tests/test_lint.py::LaunchesAreAPersonsTest`

## Decisions deliberately *not* taken

Recorded because absence is a decision, and because each one has been proposed
and set aside for a reason rather than forgotten.

| Not built | Why not, for now |
|---|---|
| third-party marketplace hosting | UZE's own official marketplace (M3) is a discovery/acquisition contract over its own repository; hosting *other* publishers' marketplaces is a different product |
| remote registry | nothing to serve until acquisition is dogfooded; M3's `marketplace.json` contract is shaped to allow a remote source later without touching Store/Engine/Integration |
| content-addressable store | a Git commit is already a content identity, and a local path has no reproducibility to protect |
| GitHub-specific source | a host is a URL; the mechanism is Git |
| persistent trust database | package consent is asked per install and never stored; only a project's exact command lines are approved and recorded (ADR-055) |
| network-dependent gating test | local bare repositories prove the mechanism; a public repo would test that provider's availability |
| remote marketplace search | marketplaces are Git repositories registered one by one; there is no index of them to search |
| a registry-driven CLI grammar | a feature cannot contribute a command today: `Command` is a closed `clap` derive. Building it dynamically instead would rewrite the dispatch in `src/main.rs` and `src/cli/` and trade `clap`'s typed parsing for a builder — to serve an author who does not exist yet. What already holds is the part that mattered: the leaf list is derived from the real grammar, so a command added without a `PerformanceClass` fails by name, and a stale entry fails by name too. Revisit when something outside `src/cli/grammar.rs` actually needs to register a command — an installable extension, or a second binary sharing the grammar |
| plugin version resolver | `plugin.json` carries no version field yet; nothing depends on one |
| marketplace federation | several registered marketplaces are read side by side; one marketplace re-exporting another's plugins is unproven need |
| Git sparse checkout for marketplace sources | the `marketplace.json` contract is shaped to allow acquiring only a resolved plugin's subtree later; not implemented |
| reverse/foreign harness-format import | the acquisition contract is canonical `plugin.json` only (M2); a foreign-format importer (`ClaudePluginImporter`) existed as dead, unreachable code and was removed (ADR-005) — foreign import staying structurally separate from harness delivery is still the intended shape if it returns, but nothing is retained in production speculatively |

### The name is asked for as the first command about clear work

The launch instructions' first bullet is the naming clause. Once a user message
makes the work's topic clear, it asks for the name as the agent's first
command, before it reads a file, plans or edits. The moment carries the rule:
a name states an intention, which is what an agent holds at its first topical
turn and the one thing no amount of reading improves — while any later moment
is one the agent reaches with work already under way, and weighs against it.
There is no mechanism behind this, which is exactly why the wording and the
position are pinned by a test rather than left to whoever edits the string
next.

> `crates/uze-workspace/src/worktree.rs::naming_is_the_first_thing_asked_for`

### Work that reaches a commit unnamed is named from that commit

Naming has an automatic half, and it is a Git fact read on the evaluation
pass that already runs — no harness is asked anything, so it behaves the
same on all four and on the next one, and it covers every completion
behaviour rather than only the one that publishes. It applies at `Ready`
and nowhere else, and a derived name the project's vocabulary would refuse
from an agent is never written on its behalf. The subject keeps the commit's
first words, at most as many as an agent's name may carry and never ending on
a connective, so a long subject still names the work rather than leaving it
on the generated branch.

> `crates/uze-application/src/application/services/tasks/tests.rs::the_first_commit_names_work_nobody_named`
> `crates/uze-application/src/application/services/tasks/tests.rs::a_commit_outside_the_vocabulary_leaves_the_generated_name`

### An automatic name never overwrites a chosen one

`agent/` is UZE's own branch namespace: a branch inside it is still UZE's to
name, and putting a name outside it is what naming does. So "outside the
prefix" and "somebody chose this" are the same fact, and every automatic
mechanism that could rename (the first-commit derivation, the publish-time
fallback) asks that one predicate rather than inventing a second notion of
"unnamed". Only one automatic rename can ever happen to a task. Asking by
name is not automatic: the agent's own command renames however often it is
asked, and the last name given is the one that stands.

> `crates/uze-workspace/src/task.rs::only_a_branch_outside_uzes_namespace_reads_as_named`
> `crates/uze-application/src/application/services/tasks/tests.rs::naming_again_renames_and_the_last_name_stands`

### Where the person signs, nothing is delivered unsigned

A delivery signs, right before it pushes or merges, each commit that has no
signature, and writes nothing else of it again. It works on objects and one
ref, never on the checkout: a key that fails leaves the branch as it was, and
a push that fails can be made again. What an agent commits after the gate
began is kept and not delivered.

> `crates/uze-workspace/src/landing/tests/signing.rs::unsigned_commits_already_on_the_target_are_signed_before_they_land`
> `crates/uze-workspace/src/landing/tests/signing.rs::a_merge_keeps_what_only_it_holds`
> `crates/uze-workspace/src/landing/tests/signing.rs::a_key_that_fails_delivers_nothing_and_leaves_the_branch_as_it_was`
> `crates/uze-workspace/src/landing/tests/signing.rs::a_push_that_fails_after_signing_is_followed_by_one_that_lands`
> `crates/uze-workspace/src/landing/tests/signing.rs::a_commit_made_while_the_gate_runs_is_not_delivered`
> `crates/uze-workspace/src/landing/tests/signing.rs::a_branch_moved_while_the_key_was_waited_for_is_not_delivered`
> `crates/uze-workspace/src/landing/tests/signing.rs::what_an_agent_leaves_in_its_checkout_meanwhile_is_kept`

### The checkout's HEAD is the truth about a task's branch

`task.branch` is a cache of a Git fact, re-read on every evaluation. A branch
renamed outside UZE reaches the sidebar, delivery and sync — and, more
importantly, never leaves UZE asking Git about a ref that no longer exists,
where `commits_ahead` answers `0` and a task with work reads as having none.

> `crates/uze-application/src/application/services/tasks/tests.rs::a_branch_renamed_by_hand_is_adopted_and_still_reaches_ready`

### What a machine lacks is reported, never installed on its own

What a project declares (`agents.yaml`) is compared with what the Store
holds from files alone: no acquisition, no network. A plugin a project stops
declaring owes nothing and stays on the machine, where every harness keeps
reading it, because other projects share it and machine scope is `uze remove
<plugin> -m`'s.

> `tests/project/consumer.rs::drift::a_manifest_edit_is_visible_to_the_plan_before_anything_is_installed`
> `tests/project/consumer.rs::drift::a_plugin_the_manifest_no_longer_declares_owes_nothing_and_stays_installed`
> `tests/project/consumer.rs::drift::a_region_an_earlier_release_left_reads_as_stale_until_install_removes_it`


## Input (M6)

### A keystroke reaches an action through the keymap, and nothing else reads a key

`uze-keys` names every action, says where each is live, and answers both
directions: what a keystroke means, and what key reaches a meaning. One
adapter (`src/ui/keys.rs`) speaks the terminal's dialect — the mirror of
`src/ui/theme.rs` for colour — and the PTY encoder is sanctioned by name
because translating a keystroke into bytes for a pane is not binding it.

> `tests/architecture/layering.rs::architecture_rules_hold` (rule: *one module names a physical key*)

### Every key uze prints came from the keymap

No rendering module contains a chord written as a literal. A help line, a
footer hint and a menu entry all ask `chord_for`, so a rebound key is right
everywhere at once and an invented one cannot be printed at all. The
hand-typed list this replaced had already fallen out of step with the
dispatcher for nine of its bindings.

> `tests/architecture/layering.rs::architecture_rules_hold` (rules: *no surface writes a key down*, *no surface draws its own arrow keys*)
> `src/ui/widget/hint.rs::a_hint_line_reads_its_keys_off_the_keymap`

### Every chord has something to click; not every control needs a chord

An action bound outside the pane names the control that performs it, or is
declared keyboard-only with a written reason. The converse is deliberately
not required: "new space" is a button and an index entry with no key, and
that is a finished design. This is what keeps the keyboard an accelerator
rather than the way in.

> `tests/architecture/affordances.rs::every_action_says_where_its_pointer_lands`
> `tests/architecture/affordances.rs::a_bound_action_is_never_reachable_by_keyboard_alone_without_a_reason`

### Modality is a value, not an order of match arms

What is open is a stack of scopes; the innermost answers first, a sealing
surface answers for everything but `global`, and the pane is total:
what nothing claims is the program's. The doors to the surfaces are one
scope pushed innermost over the pane and over each surface, rather than
the same four chords written once per surface. This replaced two hand-ordered `match` guards — one of which was
wrong, firing three chords through an open overlay while five others were
correctly swallowed.

> `uze-keys::keymap::tests::a_sealed_surface_answers_for_everything_except_global`
> `uze-keys::keymap::tests::the_pane_receives_anything_nothing_claims`

### A key means one thing per keyboard

Two actions may not share a mnemonic — a letter, a digit, a function key —
within management or within the workspace. Structural keys stay
contextual. A keymap that breaks this is refused rather than resolved by
order, which is what retired `r` meaning both *remove* and *refresh*.

> `uze-keys::keymap::tests::one_chord_names_one_action_within_a_keyboard`
> `src/ui/tests/marketplace.rs::a_letter_names_one_action_and_refreshing_has_its_own`

### A question is answered with the arrows and enter

Every question the product asks — a dialog, recent's discard, the code
surface's delete — has two answers drawn as buttons. The arrows move
between them, enter takes the one the keyboard is on, esc withdraws it,
and no letter answers it: a second, invisible way to say yes is a key
pressed by habit on the wrong question.

> `src/ui/tests/plugins.rs::remove_confirmation_flow`
> `src/ui/tests/overlays.rs::the_arrows_choose_an_answer_and_enter_takes_it`
> `src/ui/orchestrator/tests/tasks.rs::discarding_a_preserved_task_is_asked_for_rather_than_done_on_the_keystroke`
> `src/ui/orchestrator/tests/recent.rs::a_question_opens_on_its_way_out_and_the_arrow_reaches_going_ahead`

### A control of an extension's view answers the keyboard

Every `Button`, `Toggle`, `Select`, `Field` and `Form` of a declared view or
overlay is reached with the arrows, both ways and in the order drawn, and
enter or space does what a click does, once it is in sight. A drawer does
the same with the keys it already holds and takes none more, and a slot the
keys are never in draws no focus.

Focus is on a control only while the frame has a click target for it. A
repeated one is known by its row's item, so focus never slides to another
row: it ends with what it was on, and the Enter on its way does nothing.

> `crates/uze-extensions/src/declared/input_tests.rs::focus_moves_through_the_controls_in_the_order_drawn_and_back`
> `crates/uze-extensions/src/declared/input_tests.rs::nothing_in_a_section_takes_focus`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_views_controls_are_walked_and_pressed_from_the_keyboard`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_drawers_controls_take_no_key_that_types_in_the_pane`
> `src/ui/extension_view/tree/tests.rs::the_controls_told_of_are_the_ones_a_press_reaches`
> `crates/uze-extensions/src/declared/input_tests.rs::a_rows_control_is_known_by_what_its_row_holds`
> `crates/uze-extensions/src/declared/input_tests.rs::enter_waits_for_the_frame_that_shows_what_it_presses`

### A move with no key is still reachable from the keyboard

One chord per meaning keeps the keymap short, so the rarer moves hold
none. Each is then a row of the index (F1) wherever it applies — the
management screen's offers and screen-wide actions, what recent's
selected row offers, delivering a whole space — so leaving a move unbound
never leaves a keyboard user without it.

> `src/ui/orchestrator/tests/recent.rs::the_index_offers_what_the_selected_row_offers`

### Leaving uze is never one bare keystroke away

Management owns the whole keyboard, which is why its actions may hold bare
letters — and it is a modal over a session full of running agents, so the
one action that cannot be taken back is the one that may not be a single
letter. `esc` there closes the modal; quitting is `ctrl+q`, global and
named as such.

> `uze-keys::load::tests::leaving_uze_is_never_one_bare_keystroke_away`

### A keymap that cannot be used never takes the keyboard away

A chord that is another key on a terminal, or one that conflicts, is an
error and the keymap already in force stays in force. A chord this
terminal cannot send is never bound. An entry naming something this build
does not know is a warning, so a keymap written for a newer uze still
loads.

> `uze-keys::load::tests::a_file_that_cannot_be_used_leaves_the_keyboard_alone`
> `uze-keys::load::tests::a_keymap_written_for_a_newer_uze_still_loads`
> `src/keymap.rs::tests::a_file_that_would_take_the_keyboard_away_says_so_and_changes_nothing`
> `src/ui/tests/keys.rs::a_key_this_terminal_cannot_send_is_never_bound`

### What can be done to a thing is answered once

An entity's offers come from the application layer, and the detail view's
buttons and the index both read that one list. A detail view draws a button
for what can be done now and for nothing else.

> `uze-application::application::offers::tests::an_action_that_cannot_run_says_why_rather_than_doing_nothing`
> `src/ui/tests/layout.rs::every_drawer_draws_what_its_row_can_do_as_buttons`
> `src/ui/tests/plugins.rs::the_drawer_offers_what_can_be_done_as_buttons`

---

## Platforms (windows-support)

### A guard that cannot run on this platform is never installed

A `deny`, `ask` or `transform` group with a handler that has no spelling
for this platform's shell refuses the whole package before the Store holds
any of it: delivered without its guard, the package would let through what
the guard checks.

> `crates/uze-application/src/application/tests.rs::a_package_whose_guard_cannot_run_here_is_not_installed`

### Every platform's hook wrapper answers as the contract records

The generated wrapper of the platform the suite runs on (`exec` on Unix,
`exec.ps1` on Windows) answers every recorded fixture with the recorded
exit, decision and reason; a guard that cannot decide denies.

> `crates/uze-integrations/src/hooks/wrapper_parity_tests.rs::every_fixture_is_answered_as_recorded_on_this_platform`
> `crates/uze-integrations/src/hooks/host_wrapper_tests.rs::a_guard_that_cannot_decide_denies`

### A hook entry's line exits with its wrapper's code

A hook entry a harness runs as one line of its own PowerShell exits with
the code the wrapper chose: Windows PowerShell's `-Command` otherwise
reports 1 for any failure, and Codex let a call through on that 1 where
the wrapper's 2 denies (measured on Codex 0.162.1 in Windows Sandbox).

> `crates/uze-platform/src/shell.rs::tests::a_line_exits_with_its_command_s_code_under_a_host_s_powershell`

### A project command never runs in a shell it was not written for

A setup step or gate with no spelling for this platform is not run, and is
said at placement and in `uze status`; a gate without one refuses delivery.

> `crates/uze-workspace/src/checkout/tests.rs::a_checkout_placed_where_its_gate_cannot_run_says_so`
> `tests/acceptance/workspace_health.rs::status_names_a_gate_this_machine_cannot_run`

### A plain project command means one thing on every platform

A plain `setup` or `gate` line runs in the portable shell on Linux, macOS
and Windows, through `uze shell -c` under the same timeout and process
group as `sh`, and delivers to its programs what `sh` would. A line the
portable shell cannot run, or would run differently from `sh`, keeps its
POSIX-only meaning and is never run there. Only `machine::portable_shell`
names the shell's crate.

> `crates/uze-core/src/machine/portable_shell/tests.rs::every_refused_line_names_its_construct_and_column`
> `crates/uze-core/src/machine/shell.rs::tests::a_project_command_runs_as_its_shape_and_platform_say`
> `tests/cli/portable_shell.rs::every_generated_line_delivers_what_sh_would`
> `tests/cli/portable_shell.rs::a_timeout_ends_the_line_and_everything_it_started`
> `tests/architecture/layering.rs::the_portable_shell_is_reached_through_one_module`

### A label is held under a name every filesystem takes

A delivered skill or agent is written under `file_name_for` its label
(`flow:review` is `flow-review` on Windows), and a receipt is matched to a
label through what it holds, never by reading a label back out of a name.

> `crates/uze-platform/src/fs_name.rs::a_label_becomes_a_name_ntfs_holds`
> `crates/uze-core/src/delivery/exposure.rs::a_label_names_the_artifact_that_holds_it`

### Nothing UZE links needs a privilege

A link to a directory reads through, reads back as a link and is removed
alone on every platform (a junction on Windows, which any user may make).

> `crates/uze-platform/src/fs.rs::a_directory_link_reads_through_and_goes_alone`

### A child with no terminal still runs, and asks nobody

A tree started with no terminal runs a line of this platform's shell and
reports its exit: Windows PowerShell given no console at all ran nothing.

> `crates/uze-platform/src/process.rs::a_shell_line_with_no_terminal_still_runs`

### A cross-process lock leaves its holder readable

An exclusive holder refuses another holder, and what it wrote in the lock
file (its pid) stays readable to whoever needs to name it.

> `crates/uze-platform/src/lock.rs::an_exclusive_holder_refuses_another_and_keeps_its_contents_readable`

### A harness is found wherever its installer put it

The shim and setup find a harness through one lookup: this process's
`PATH`, the one a new shell searches, then where its installer documents
putting it, never anything that leads back to UZE.

> `crates/uze-core/src/machine/harness_runtime.rs::a_harness_off_every_path_is_found_where_its_installer_puts_it`

---

## The workspace's two layouts

### The focused layout always leaves a way back, and the menu is never a layout

In the focused layout the top strip's left edge is the control that brings
the sidebar back, whichever surface the pane shows, and the menu of agents
is never written to the layout: a restart with it open starts focused with
it closed. The menu binds no key, so it cannot take `Esc` from the agent.

> `src/ui/orchestrator/tests/focus.rs::the_strip_begins_with_the_way_back_and_names_the_space_in_front`
> `src/ui/orchestrator/tests/focus.rs::the_menu_is_not_remembered`
> `src/ui/orchestrator/tests/focus.rs::escape_is_the_agents_with_the_menu_open`

### The pane is sized by what is drawn, in both layouts

The attach handshake, the per-frame resize and the room a drawer shares
read one layout, so the first frame never resizes a pane that was just
made, and the floating menu never resizes it at all.

> `src/ui/orchestrator/tests/focus.rs::the_handshake_sizes_the_pane_as_the_frame_does`
> `src/ui/orchestrator/tests/focus.rs::focus_gives_the_pane_the_columns_the_sidebar_leaves`
> `src/ui/orchestrator/tests/focus.rs::pressing_the_chip_opens_the_menu_of_agents_over_the_pane`

### The management modal's door is in the bar in both layouts

> `src/ui/orchestrator/tests/focus.rs::the_bar_stands_in_both_layouts`
> `src/ui/orchestrator/tests/modal.rs::the_sidebar_header_names_the_column_and_the_bar_offers_the_modal`

### UZE's own parts of the bar stand whatever an extension does

Its door, its warning and its restart, in that order, take their room before
any extension's doors and items. The door stands at every width that holds
it; a notice says less where the row is short, and is left out where even
that does not fit.

> `src/ui/orchestrator/tests/slots.rs::the_bars_own_parts_stand_wherever_the_row_holds_them_whatever_extensions_do`
> `src/ui/orchestrator/tests/slots.rs::the_restart_says_less_before_it_is_left_out`

### Neither the pointer nor the clock moves anything on the bar

An item keeps the columns its tree is measured at, and whether it is drawn
is read from it at rest. A line sliding under the pointer, a row lit to its
edges and a time growing a digit change its own cells and no target.

> `src/ui/orchestrator/tests/slots.rs::the_pointer_never_moves_what_stands_on_the_bar`
> `src/ui/orchestrator/tests/slots.rs::a_time_growing_moves_nothing_on_the_bar`

### Every plugin surface on the bar keeps a way in while the row holds one

An item is the door of what it opens only while it is drawn: withheld,
drawing no cell or with no room, the surface gets a door of its own. A
column less costs at most the last surface its way in, and only when the
narrowest form of every one before it leaves no room.

> `src/ui/orchestrator/tests/slots.rs::a_column_less_costs_at_most_one_surface_its_way_in`
> `src/ui/orchestrator/tests/slots.rs::an_item_that_draws_no_cell_gives_its_door_back`
> `src/ui/orchestrator/tests/slots.rs::a_withheld_item_gives_its_door_back_and_the_door_says_why`
> `src/ui/orchestrator/tests/declared.rs::an_update_waiting_for_consent_leaves_the_bar_and_its_door_standing`

## What heads an extension's surface

### A view that says nothing of its header is headed as it always was

With no region written, the row is the manifest's title, cell for cell, at
every width.

> `src/ui/extension_view/header/tests.rs::no_header_is_drawn_as_the_title_alone`

### The host's parts of a drawer are never its author's

The mark that closes it, Esc, its hairline, the edge that sizes it and the
banner of a broken save stand whatever the view puts in its header, and the
door, the index and the consent keep the manifest's title.

> `src/ui/orchestrator/tests/declared_gestures.rs::a_hidden_title_leaves_the_hosts_parts`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_broken_save_keeps_the_last_header`

### Neither the pointer nor the clock moves anything in a header

Which nodes stand, where and how wide is read from the row at rest. A column
less costs at most the next thing in one order, what leaves, leaves whole,
and what fits the room it gave up is drawn.

> `src/ui/extension_view/header/tests.rs::the_pointer_and_the_clock_move_nothing`
> `src/ui/extension_view/header/tests.rs::what_does_not_fit_leaves_in_order_and_whole`

### What is typed goes to a field only while its caret is in sight

A field is typed into once the person opened it there, and only while it is
drawn with its caret and its surface holds the keys. Whatever breaks that
ends the typing for good: the field, the surface or the keys coming back
resume nothing, and only Tab moves it to another field. A paste goes where a
letter does, and what is no field's is the pane's, once. In a view or an
overlay, where no pane waits, a letter brings a field scrolled away back into
sight and goes into it.

A form's field is the form's item's too: with another in its place the typing
is over, and nothing typed for one is sent for the other.

What is typed for a field that went with no gesture of the person's reaches
nothing, Enter included: no action, no chosen row, no pane. A gesture that is
not text, or a second with no key, ends that.

> `src/ui/orchestrator/tests/declared_walks.rs::what_is_typed_goes_where_the_frame_says_in_any_order`
> `src/ui/orchestrator/tests/declared_cut_short.rs::what_is_typed_for_a_field_that_went_is_for_nothing_else`
> `src/ui/orchestrator/tests/declared_cut_short.rs::typing_the_person_ended_holds_nothing_back`
> `src/ui/orchestrator/tests/declared_cut_short.rs::a_gesture_that_leaves_the_field_typed_into_ends_nothing`
> `src/ui/orchestrator/tests/declared_cut_short.rs::a_form_about_another_item_leaves_what_is_typed_for_nothing`
> `src/ui/orchestrator/tests/declared_keys.rs::a_field_that_went_is_not_typed_into_when_it_is_back`
> `src/ui/orchestrator/tests/declared_keys.rs::a_paste_goes_where_a_letter_does`
> `src/ui/orchestrator/tests/declared_keys.rs::a_drawer_typed_into_is_drawn_by_a_heavy_edge`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_drawers_field_takes_what_is_typed_only_while_it_is_typed_into`

### What is drawn on top is what answers

The client's layers are one list: a frame is drawn by it and the last one
standing is the front. A key and the pointer are for the front alone, and a
press that misses its targets reaches nothing under it. A question under
another waits for it, and while one stands nothing else opens. One that has
just come to the front answers nothing until a frame has shown it for 300 ms.

> `src/ui/orchestrator/tests/layers.rs::the_layers_are_drawn_in_the_order_decided`
> `src/ui/orchestrator/tests/layers.rs::the_layer_on_top_on_the_screen_is_the_one_that_answers`
> `src/ui/orchestrator/tests/layers.rs::the_answers_shown_are_the_ones_pressed`
> `src/ui/orchestrator/tests/layers.rs::the_question_under_another_is_answered_after_it`
> `src/ui/orchestrator/tests/layers.rs::nothing_opens_while_a_question_stands`
> `src/ui/orchestrator/tests/layers.rs::a_question_answers_nothing_until_it_was_seen`
> `src/ui/orchestrator/tests/layers.rs::a_burst_answers_one_question`
> `src/ui/orchestrator/tests/layers.rs::nothing_the_pointer_does_on_the_overview_reaches_the_pane`
> `src/ui/orchestrator/tests/layers.rs::nothing_pasted_on_the_overview_reaches_the_pane`
> `src/ui/orchestrator/tests/declared_walks.rs::what_is_typed_goes_where_the_frame_says_in_any_order`

### In a drawer, no control means no key

An action answers its key, and stands in the index, only while the view as
bound holds a control for it, or a row is chosen that it acts on and the
view names it nowhere; never while the surface waits, needs review or
failed.

> `src/ui/orchestrator/tests/declared_gestures.rs::a_drawers_key_does_nothing_its_controls_do_not_show`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_drawer_whose_controls_carry_their_own_item_lists_no_action`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_row_chosen_is_the_control_of_what_acts_on_it`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_forms_action_is_never_run_by_its_key`

### What leaves a header keeps a key

Its tabs answer the tab keys and its buttons' actions their own, drawn or
not, while the drawer holds the keys, and a letter is never one of them.

> `src/ui/orchestrator/tests/declared_gestures.rs::a_header_answers_a_click_and_a_key_alike`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_focused_drawers_action_answers_its_key_and_the_index`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_key_that_types_is_never_a_drawers_action`
> `src/ui/orchestrator/tests/declared_gestures.rs::a_drawers_header_keeps_tab_for_its_tabs_and_its_button_out_of_the_ring`

---

## This page

### Every citation on this page names a test that exists

Each entry above is tied to the test that proves it, and a tie nothing
checks is one that quietly comes undone: a refactor moves a file, the
property still reads as guarded, and nothing guards it. Every
`` `<path>.rs::<name>` `` here is resolved against the tree, so a moved or
deleted test surfaces on the change that moved it — the same discipline
`journey validate` enforces for a journey's `proves:` one tier up.

Structural only, deliberately. It cannot tell you a property drifted away
from the test that still bears its name, and nothing can.

> `tests/architecture/invariants_citations.rs::every_invariant_cites_a_test_that_exists`
