# Changelog

All notable changes to UZE are documented here, generated from Conventional
Commits by `git-cliff` (`make changelog`). Until v1, UZE ships only SemVer
pre-releases — see `docs/versioning.md`.

## [1.0.0-beta.27](https://github.com/uze-sh/uze/compare/v1.0.0-beta.26...v1.0.0-beta.27) - 2026-12-05

### Features

- **workspace:** Add a focused layout with a floating menu of agents ([#413](https://github.com/uze-sh/uze/pull/413)) ([216d94a](https://github.com/uze-sh/uze/commit/216d94a44e27b9a855cfc898199395a167f22e37))
- **extensions:** Switch the architect extension off by default ([#414](https://github.com/uze-sh/uze/pull/414)) ([d4ee632](https://github.com/uze-sh/uze/commit/d4ee6327d7c3357793fae91f04abc997638a36e6))
- **ui:** Restyle the bar's door, separate items with a dot, count withheld extensions ([#416](https://github.com/uze-sh/uze/pull/416)) ([274cd2f](https://github.com/uze-sh/uze/commit/274cd2f79f22525d6f02a0eeebf94dfa72fee5b1))

### Fixes

- **ui:** Drop the held surface when the space overview opens over it ([#415](https://github.com/uze-sh/uze/pull/415)) ([2d14386](https://github.com/uze-sh/uze/commit/2d1438684c8babf8e480e7f09e09f30a6e0cd705))
- **ui:** Draw the space overview's drawer before its reads arrive ([#417](https://github.com/uze-sh/uze/pull/417)) ([f45678f](https://github.com/uze-sh/uze/commit/f45678fb0189ed2a9a2d7b077f3701743a8aae6e))

## [1.0.0-beta.26](https://github.com/uze-sh/uze/compare/v1.0.0-beta.25...v1.0.0-beta.26) - 2026-12-03

### Fixes

- **testkit:** Find uze-fake-harness under cargo's build-dir layout v2 ([#386](https://github.com/uze-sh/uze/pull/386)) ([e2cfbb5](https://github.com/uze-sh/uze/commit/e2cfbb55eec2aa007135f9a2256b73f7170a3b9e))
- **deps:** Ignore the chrono unmaintained advisory rmcp pulls in ([#388](https://github.com/uze-sh/uze/pull/388)) ([3f1374a](https://github.com/uze-sh/uze/commit/3f1374adc4748d78d85690cff77bce8ba41de32e))
- **conformance:** Answer Claude Code's --add-dir trust question on screen ([#389](https://github.com/uze-sh/uze/pull/389)) ([640a279](https://github.com/uze-sh/uze/commit/640a27934f70521f2d89669667306070fead8cb6))
- **web:** Bump next to 16.4.5 ([#404](https://github.com/uze-sh/uze/pull/404)) ([b42aa3d](https://github.com/uze-sh/uze/commit/b42aa3dcb7f2566a1e2381404d9e04f485c99195))
- **deps:** Bump url to 2.5.9 ([#407](https://github.com/uze-sh/uze/pull/407)) ([ea4d6e9](https://github.com/uze-sh/uze/commit/ea4d6e914b9836c3b1b86582706a33d863af1712))
- **integrations:** Answer a denied Stop with continue on Antigravity ([#408](https://github.com/uze-sh/uze/pull/408)) ([123c543](https://github.com/uze-sh/uze/commit/123c543e1162b0e2114e46da1a9260073821515f))
- **web:** Stop the hero stage from clipping the recording frame horizontally ([#411](https://github.com/uze-sh/uze/pull/411)) ([40237ef](https://github.com/uze-sh/uze/commit/40237ef966ba3dc65077eb9e3fa029eb180d8386))

### Tests

- **core:** Cover the paths mutants exposed in uze-core ([#382](https://github.com/uze-sh/uze/pull/382)) ([86b8c87](https://github.com/uze-sh/uze/commit/86b8c8793163d45bb4013d592cc1680ba1781514))
- **integrations:** Cover the paths mutants exposed in uze-integrations ([#381](https://github.com/uze-sh/uze/pull/381)) ([cac3cba](https://github.com/uze-sh/uze/commit/cac3cbaf90c93a99d9172fb557ca1c80c2a85c5b))
- **application:** Cover the paths mutants exposed in uze-application ([#383](https://github.com/uze-sh/uze/pull/383)) ([170fbbc](https://github.com/uze-sh/uze/commit/170fbbc2bbe5c35a47a200b1ec0e371f5830ce18))
- **journeys:** Wait for the ready state in 04-workspace/03-naming-the-work ([#387](https://github.com/uze-sh/uze/pull/387)) ([e81c3e5](https://github.com/uze-sh/uze/commit/e81c3e5a5ff59b25d4d4aaa3fc111910152dec3d))
- **extensions:** Cover the paths mutants exposed in the architect surface ([#390](https://github.com/uze-sh/uze/pull/390)) ([5924d61](https://github.com/uze-sh/uze/commit/5924d61b2d47f37a31701cd822df2102ce4dec4d))
- **extensions:** Cover the paths mutants exposed in the code, review and spec surfaces ([#391](https://github.com/uze-sh/uze/pull/391)) ([4acec14](https://github.com/uze-sh/uze/commit/4acec1457e0e410304bf5f705b710dc37c68d00b))
- **extensions:** Cover the paths mutants exposed in the declared extension engine ([#392](https://github.com/uze-sh/uze/pull/392)) ([c7ff0b1](https://github.com/uze-sh/uze/commit/c7ff0b125140996a112fe3d1a36f3cb3d71f8e38))
- **workspace:** Cover the paths mutants exposed in uze-workspace ([#393](https://github.com/uze-sh/uze/pull/393)) ([1474a7c](https://github.com/uze-sh/uze/commit/1474a7c8c9417e448f041f7c06d4c8be9a822d07))
- **extensions:** Cover the paths mutants exposed in the declared modules ([#395](https://github.com/uze-sh/uze/pull/395)) ([de1c0a0](https://github.com/uze-sh/uze/commit/de1c0a07b17955e4581ae8c40b5ee2a6eed5a83c))
- **extensions:** Cover the paths mutants exposed in the architect drawing ([#397](https://github.com/uze-sh/uze/pull/397)) ([04e4ae0](https://github.com/uze-sh/uze/commit/04e4ae02fc44fbbc638156521a56c1f6e31a9591))
- **terminal:** Cover the paths mutants exposed in uze-terminal ([#394](https://github.com/uze-sh/uze/pull/394)) ([6fba537](https://github.com/uze-sh/uze/commit/6fba537194acee9ad20c24797129401c8c7d1e7e))
- **extensions:** Cover the paths mutants exposed in the review surface's modules ([#398](https://github.com/uze-sh/uze/pull/398)) ([ec8f1d3](https://github.com/uze-sh/uze/commit/ec8f1d32f5ff04b4dd0d8e706038ef39fbb0d54a))
- **extensions:** Cover the paths mutants exposed in the code surface's modules ([#396](https://github.com/uze-sh/uze/pull/396)) ([6308afc](https://github.com/uze-sh/uze/commit/6308afc954dcfa3a4a9c26f587ad8e9552668930))
- **extensions:** Cover the paths mutants exposed in the shared canvas and readers ([#399](https://github.com/uze-sh/uze/pull/399)) ([033f31a](https://github.com/uze-sh/uze/commit/033f31a36966fe33bbd35774ffb967cdbf2fd393))
- **extensions:** Cover the paths mutants exposed in markdown and spec ([#400](https://github.com/uze-sh/uze/pull/400)) ([b88fe2d](https://github.com/uze-sh/uze/commit/b88fe2d5ee5ca73756681007b983a486b200fe5d))
- **extensions:** Cover the paths mutants exposed in the picture decoders ([#401](https://github.com/uze-sh/uze/pull/401)) ([6985ca5](https://github.com/uze-sh/uze/commit/6985ca525619eed6058d732a2f9b5e51d5fd6eb8))

### Dependencies

- **deps:** Bump taiki-e/install-action from 2.89.1 to 2.90.3 ([#384](https://github.com/uze-sh/uze/pull/384)) ([0614eb2](https://github.com/uze-sh/uze/commit/0614eb22dbcda1edce662943cc503e0f129ca7b2))
- **deps:** Bump toml_edit to 0.25.19 ([#385](https://github.com/uze-sh/uze/pull/385)) ([e03289b](https://github.com/uze-sh/uze/commit/e03289bf62949c577a435fac7a3749588accb544))
- **deps:** Bump taiki-e/install-action from 2.90.3 to 2.90.5 ([#402](https://github.com/uze-sh/uze/pull/402)) ([825f4e4](https://github.com/uze-sh/uze/commit/825f4e441d8826dea57f43469288853174c1f862))
- **deps:** Bump the cargo-dependencies group with 2 updates ([#403](https://github.com/uze-sh/uze/pull/403)) ([175b312](https://github.com/uze-sh/uze/commit/175b312c293aa90adaca9d64b9d1ce6ae50e5eab))
- **deps:** Bump taiki-e/install-action from 2.90.5 to 2.90.8 ([#405](https://github.com/uze-sh/uze/pull/405)) ([06dac94](https://github.com/uze-sh/uze/commit/06dac9403ca6a4266d9139db219ebfbf2100d65b))
- **deps:** Bump the cargo-dependencies group across 1 directory with 6 updates ([#406](https://github.com/uze-sh/uze/pull/406)) ([938b486](https://github.com/uze-sh/uze/commit/938b4869062deae5fb81e54bdf93c23cbc631ea7))
- **deps:** Bump the cargo-dependencies group with 4 updates ([#410](https://github.com/uze-sh/uze/pull/410)) ([5a79338](https://github.com/uze-sh/uze/commit/5a79338cca4c3f48624ab0de72c078f40698f669))
- **deps:** Bump taiki-e/install-action from 2.90.8 to 2.90.11 ([#409](https://github.com/uze-sh/uze/pull/409)) ([259e3aa](https://github.com/uze-sh/uze/commit/259e3aadcac80c220b35951603c490e35c9e5776))

## [1.0.0-beta.25](https://github.com/uze-sh/uze/compare/v1.0.0-beta.24...v1.0.0-beta.25) - 2026-11-09

### Fixes

- **review:** Fold comment cards at words without losing characters ([#359](https://github.com/uze-sh/uze/pull/359)) ([4ff786f](https://github.com/uze-sh/uze/commit/4ff786fe8b5d5ba1da60be6722e5b36517422b49))
- **script:** Count what pad writes before it allocates ([#364](https://github.com/uze-sh/uze/pull/364)) ([a5f3dbb](https://github.com/uze-sh/uze/commit/a5f3dbba1d42a4b300871d22ba151ab242426c66))
- **terminal:** Stop every pane before serve returns ([#366](https://github.com/uze-sh/uze/pull/366)) ([2f2bd6d](https://github.com/uze-sh/uze/commit/2f2bd6dd72db42aa3a0c9c8525ce5d1ca5df1002))
- **platform:** Refuse a symlink before narrowing a runtime directory ([#370](https://github.com/uze-sh/uze/pull/370)) ([2ae1562](https://github.com/uze-sh/uze/commit/2ae15624cc09a6e2b77b65ecdc68e5262aa49297))
- **git:** Check a remembered git dir against the worktree at its path ([#373](https://github.com/uze-sh/uze/pull/373)) ([1d61762](https://github.com/uze-sh/uze/commit/1d6176289ffeb9608c82d56670d6ffc763d9c352))
- **workspace:** Make a declared link only inside its checkout ([#372](https://github.com/uze-sh/uze/pull/372)) ([115b76b](https://github.com/uze-sh/uze/commit/115b76b85bf7ac52bf90c1a2c815e14c2e87f83e))
- **conformance:** Answer agy's file-creation menu by its new footer ([#375](https://github.com/uze-sh/uze/pull/375)) ([5086dc7](https://github.com/uze-sh/uze/commit/5086dc70e4b556438d91c703bee4e92f6d91f853))
- **workspace:** Keep the record of a plugin secret the keychain kept ([#374](https://github.com/uze-sh/uze/pull/374)) ([e778b79](https://github.com/uze-sh/uze/commit/e778b7936ab8e6e440463f0cf42701148f17ef15))
- **ui:** Emit the OSC 52 clipboard write before drawing the frame ([#376](https://github.com/uze-sh/uze/pull/376)) ([08fdd09](https://github.com/uze-sh/uze/commit/08fdd098def77517849d59ebda27f03f2f1e4933))
- **terminal:** Keep focus on a closed shell's agent in remove_tab ([#377](https://github.com/uze-sh/uze/pull/377)) ([a57905a](https://github.com/uze-sh/uze/commit/a57905a7d00c70d73dbaa3bc82a5f9d55a2e1242))
- **deps:** Bump rmcp to 3.9.0 for RUSTSEC-2026-0462 ([#378](https://github.com/uze-sh/uze/pull/378)) ([e534928](https://github.com/uze-sh/uze/commit/e534928e169080d6357e47e0afc99b8021babb89))

### Tests

- **keys:** Cover the paths mutants exposed in uze-keys ([#361](https://github.com/uze-sh/uze/pull/361)) ([7b8138a](https://github.com/uze-sh/uze/commit/7b8138a677f7d44bd2e68bb907223014385fe4d8))
- **theme,git:** Cover the paths mutants exposed in uze-theme and uze-git ([#362](https://github.com/uze-sh/uze/pull/362)) ([617abf7](https://github.com/uze-sh/uze/commit/617abf717f258811f01ebc864f518fce0c1250b3))
- **terminal:** Stop relying on sleep surviving a rename ([#367](https://github.com/uze-sh/uze/pull/367)) ([6f32ffe](https://github.com/uze-sh/uze/commit/6f32ffe0d507fee2493fdd68976932efbe9af3ad))
- **script:** Cover the paths mutants exposed in uze-script ([#365](https://github.com/uze-sh/uze/pull/365)) ([1bb345c](https://github.com/uze-sh/uze/commit/1bb345c0f3225874f7adb2740e2e486b2598457c))
- **platform:** Cover the paths mutants exposed in uze-platform ([#371](https://github.com/uze-sh/uze/pull/371)) ([304b0e5](https://github.com/uze-sh/uze/commit/304b0e5cef90537341a3f789e738e03e37a0c33a))
- **journeys:** Wait for the task store to settle before tampering in 06-recovery/05 ([#380](https://github.com/uze-sh/uze/pull/380)) ([f1d3224](https://github.com/uze-sh/uze/commit/f1d322414fd8f46cad8b328949896261c4abd555))

### Dependencies

- **deps:** Bump taiki-e/install-action from 2.87.32 to 2.89.1 ([#368](https://github.com/uze-sh/uze/pull/368)) ([88274db](https://github.com/uze-sh/uze/commit/88274db3eba64215e24721816a698e9948413b09))
- **deps:** Bump the cargo-dependencies group with 2 updates ([#369](https://github.com/uze-sh/uze/pull/369)) ([9197713](https://github.com/uze-sh/uze/commit/9197713c40bdc2eb1982d1a3d83806454070f763))

## [1.0.0-beta.24](https://github.com/uze-sh/uze/compare/v1.0.0-beta.23...v1.0.0-beta.24) - 2026-11-04

### Fixes

- **review:** Resolve the review by the agent in front of a checkout ([#357](https://github.com/uze-sh/uze/pull/357)) ([ed3d05d](https://github.com/uze-sh/uze/commit/ed3d05d79888ca718ddb737c8c9a97166c76a1f8))
- **shim:** Point reporter hooks at uze instead of the launcher ([#356](https://github.com/uze-sh/uze/pull/356)) ([d5d0221](https://github.com/uze-sh/uze/commit/d5d0221092f09881f17f9cf9ce7d26612f419a8b))

### Tests

- **contract:** Cover the paths mutants exposed in uze-contract ([#358](https://github.com/uze-sh/uze/pull/358)) ([b0ee375](https://github.com/uze-sh/uze/commit/b0ee3752c2e27b2f0f003c266a2a705bf1f3ffd0))

## [1.0.0-beta.23](https://github.com/uze-sh/uze/compare/v1.0.0-beta.22...v1.0.0-beta.23) - 2026-11-03

### Features

- **workspace:** Open pane paths in the code surface on ctrl+click ([#339](https://github.com/uze-sh/uze/pull/339)) ([885c73f](https://github.com/uze-sh/uze/commit/885c73f5e2b2448499076cd52ea07ba727974907))
- **code:** Add file tabs, a files search and unsaved buffers to the code surface ([#341](https://github.com/uze-sh/uze/pull/341)) ([9e8102c](https://github.com/uze-sh/uze/commit/9e8102c9a079c3f429e69c6562ed9af9ecc733b0))
- **platform:** Confine extension programs on Windows with AppContainer ([#340](https://github.com/uze-sh/uze/pull/340)) ([1123bd0](https://github.com/uze-sh/uze/commit/1123bd065ae8b1221990a754fb69ac6577f7cd86))
- **ui:** List every harness's machine-level resources in the Overview ([#342](https://github.com/uze-sh/uze/pull/342)) ([8027f0d](https://github.com/uze-sh/uze/commit/8027f0d02d8aa80db79e1f0923f1f1f821f80426))
- **review:** Add a built-in review extension for agent branches ([#343](https://github.com/uze-sh/uze/pull/343)) ([b09b1a9](https://github.com/uze-sh/uze/commit/b09b1a9271d39bcce72629e5af255949975ae642))
- **delivery:** Deliver each harness from a vendor store under the uze home ([#345](https://github.com/uze-sh/uze/pull/345)) [**breaking**] ([0f26e8a](https://github.com/uze-sh/uze/commit/0f26e8a990530e50bd2e4f6be5127ff5d8b07fda))
- **extensions:** Store extension preferences in config.toml ([#346](https://github.com/uze-sh/uze/pull/346)) [**breaking**] ([6d557af](https://github.com/uze-sh/uze/commit/6d557afe7f18ad1ddb9f72e68a986e85ab3282a2))
- **code:** Add a search tab to the code surface ([#349](https://github.com/uze-sh/uze/pull/349)) ([3fafc20](https://github.com/uze-sh/uze/commit/3fafc205e9da1004d4f135641807f8cbe75d298a))

### Fixes

- **review:** Hide the review door on a checkout with no changes ([#344](https://github.com/uze-sh/uze/pull/344)) ([0fb5ef3](https://github.com/uze-sh/uze/commit/0fb5ef375adc58002a715e4d592623290c70f055))
- **code:** Keep unsaved work when a path is sent to a kept surface ([#350](https://github.com/uze-sh/uze/pull/350)) ([aefa20e](https://github.com/uze-sh/uze/commit/aefa20ef35c60e0c103ab57af6fd9d824198a250))
- **overview:** Move the header's figures to a card under the section menu ([#351](https://github.com/uze-sh/uze/pull/351)) ([3c3fb03](https://github.com/uze-sh/uze/commit/3c3fb03b7dbf2cbeff2e3d1b360b466c6b6155ed))
- **ui:** Call ask_project_labels after draining project_labels reads ([#355](https://github.com/uze-sh/uze/pull/355)) ([515d52b](https://github.com/uze-sh/uze/commit/515d52b0f6a14f85cea7231aa83ac1e001467400))

### Refactor

- **core:** Bound earlier-release support by a release floor and reshape the home ([#347](https://github.com/uze-sh/uze/pull/347)) ([8963aac](https://github.com/uze-sh/uze/commit/8963aacd4ed0e993aaa7b3fb5a90a50b28f863e7))

### Documentation

- **openspec:** Archive eight delivered changes ([#348](https://github.com/uze-sh/uze/pull/348)) ([e772b8f](https://github.com/uze-sh/uze/commit/e772b8fa5983fb80bd8d1fa2d1dd5c08093ad9ca))

### Tests

- **document:** Cover the paths mutants exposed in uze-document ([#353](https://github.com/uze-sh/uze/pull/353)) ([f349c45](https://github.com/uze-sh/uze/commit/f349c4562cde99f56cbc1a6230df1701847e004c))

### CI

- **mutants:** Add a hand-started cargo-mutants workflow ([#352](https://github.com/uze-sh/uze/pull/352)) ([d50ee2a](https://github.com/uze-sh/uze/commit/d50ee2a1ba3bbbb119d6fd10597915303cd311cc))

## [1.0.0-beta.22](https://github.com/uze-sh/uze/compare/v1.0.0-beta.21...v1.0.0-beta.22) - 2026-10-31

### Features

- **updates:** Add UZE_RELEASE_CHANNEL and a periodic plugin update pass ([#333](https://github.com/uze-sh/uze/pull/333)) ([7f15b59](https://github.com/uze-sh/uze/commit/7f15b5922e098885193979b17471c0c91c055e1f))
- **cli:** Move plugin installs from uze install to uze add ([#337](https://github.com/uze-sh/uze/pull/337)) [**breaking**] ([76abcdc](https://github.com/uze-sh/uze/commit/76abcdc466e33fb05790fe678aa43c7a9389f184))

### Fixes

- **contributions:** Group heatmap authors by email ([#332](https://github.com/uze-sh/uze/pull/332)) ([034adab](https://github.com/uze-sh/uze/commit/034adab7442fdcc4a5c88b682c7971d1e0a2fb3b))
- **integrations:** Align hooks and inspection with current harness releases ([#334](https://github.com/uze-sh/uze/pull/334)) ([5a8e0e3](https://github.com/uze-sh/uze/commit/5a8e0e3f2114220200d6e4b00a1c55424971392f))

### Documentation

- **web:** Document extensions, release channels and the security model ([#335](https://github.com/uze-sh/uze/pull/335)) ([e02fbeb](https://github.com/uze-sh/uze/commit/e02fbeb3e9d614d5a331bd631153058b466f7599))

## [1.0.0-beta.21](https://github.com/uze-sh/uze/compare/v1.0.0-beta.20...v1.0.0-beta.21) - 2026-10-30

### Features

- **workspace:** Run plain setup and gate lines in a portable shell ([#302](https://github.com/uze-sh/uze/pull/302)) ([aa45711](https://github.com/uze-sh/uze/commit/aa45711c20d358f00094d1ead6aa80a0ed88b0d7))
- **opencode:** Replace per-capability plugins with one uze.ts plugin ([#301](https://github.com/uze-sh/uze/pull/301)) [**breaking**] ([fa73394](https://github.com/uze-sh/uze/commit/fa73394bdd1880d2cb822dc3f9c46e3cc3050318))
- **extensions:** Add the plugin extension platform to the workspace ([#309](https://github.com/uze-sh/uze/pull/309)) ([2a76efa](https://github.com/uze-sh/uze/commit/2a76efa73687bf8e0ab5fec9cc7bad5fdcde945f))
- **workspace:** Restore each tab's surface with Entry::Return and hold ([#317](https://github.com/uze-sh/uze/pull/317)) ([283d615](https://github.com/uze-sh/uze/commit/283d6156e8942acc6f36dbf93c9bd3032dd309f4))
- **workspace:** Read each space overview section without a project ([#320](https://github.com/uze-sh/uze/pull/320)) ([7845d86](https://github.com/uze-sh/uze/commit/7845d865b4190aea7af88b820d2555c57a685526))
- **architect:** Resolve C4 views as a zoom tree by boundary scope ([#321](https://github.com/uze-sh/uze/pull/321)) ([bdba0a8](https://github.com/uze-sh/uze/commit/bdba0a8bd868e905bb41f2dba85787e8be630e13))
- **workspace:** Add launch overrides to the new agent popup ([#324](https://github.com/uze-sh/uze/pull/324)) ([955b584](https://github.com/uze-sh/uze/commit/955b584e64b6e13a594e5296d75b57213558d8a2))
- **authoring:** Add *.uze linguist attributes on extension scaffold ([#326](https://github.com/uze-sh/uze/pull/326)) ([d5f0add](https://github.com/uze-sh/uze/commit/d5f0add044cd9b0943004c4e83a710166fda60a7))
- **workspace:** Replace Continue in with a Restart in overrides panel ([#327](https://github.com/uze-sh/uze/pull/327)) ([98d1210](https://github.com/uze-sh/uze/commit/98d1210f2fad45d5a06d61a55d21e6f0ae7319db))
- **marketplace:** Ship the official extensions as workspace@uze, declarable by projects ([#328](https://github.com/uze-sh/uze/pull/328)) ([c7974f0](https://github.com/uze-sh/uze/commit/c7974f0c422e473de3c72d02d5e666b03ebccd89))
- **workspace:** Open the new agent popup on the last override selection ([#330](https://github.com/uze-sh/uze/pull/330)) ([a439291](https://github.com/uze-sh/uze/commit/a4392910bb34a204a2dbd7db7b22029b64438604))

### Fixes

- **antigravity:** Follow the tool shapes agy 1.4.7 declares ([#310](https://github.com/uze-sh/uze/pull/310)) ([f5a7972](https://github.com/uze-sh/uze/commit/f5a7972ef0dbe8053d434b868c063143b5b7a89a))
- **landing:** Skip the target rebase for a published branch ([#316](https://github.com/uze-sh/uze/pull/316)) ([75d6760](https://github.com/uze-sh/uze/commit/75d67602965f8ba4dba42c51b31849dc4738865d))
- **web:** Bump next to 16.4.3 and refresh web dependencies ([#319](https://github.com/uze-sh/uze/pull/319)) ([9fc417e](https://github.com/uze-sh/uze/commit/9fc417e407ba6e19e0f380489cf3a690663b66f1))
- **workspace:** Key held surfaces by agent instead of by tab ([#322](https://github.com/uze-sh/uze/pull/322)) ([089f97f](https://github.com/uze-sh/uze/commit/089f97f48ee56d9891893d0a0dc4d371f478ebb1))
- **extensions:** Prune stale compiled views ([#325](https://github.com/uze-sh/uze/pull/325)) ([2ca4e88](https://github.com/uze-sh/uze/commit/2ca4e8822b07234b16c0d27982e61b71d8e7b00e))
- **security:** Fix 16 findings of the 2026-10-30 security audit ([#329](https://github.com/uze-sh/uze/pull/329)) [**breaking**] ([539101e](https://github.com/uze-sh/uze/commit/539101efe610e3aa3976c573837e3db058837b67))

### Documentation

- **openspec:** Archive ten delivered changes ([#323](https://github.com/uze-sh/uze/pull/323)) ([bffce2f](https://github.com/uze-sh/uze/commit/bffce2f9ac2e1fd53c1b1aaae1affa7ddd7f58d4))

### Dependencies

- **deps:** Bump taiki-e/install-action from 2.87.29 to 2.87.32 ([#311](https://github.com/uze-sh/uze/pull/311)) ([b79eebe](https://github.com/uze-sh/uze/commit/b79eebe0d73d8ff1a0e49e6dcda264f219f69ba7))
- **deps:** Bump Swatinem/rust-cache from 2.9.2 to 2.9.3 ([#312](https://github.com/uze-sh/uze/pull/312)) ([41cc2f7](https://github.com/uze-sh/uze/commit/41cc2f71b0fff9fa6092c310b6091235a65423a9))
- **deps:** Bump the cargo-dependencies group across 1 directory with 2 updates ([#314](https://github.com/uze-sh/uze/pull/314)) ([89a5644](https://github.com/uze-sh/uze/commit/89a564494109bc2b1786bc32929684d61140fee5))

### Chore

- **repo:** Highlight .uze components as KDL on GitHub ([#315](https://github.com/uze-sh/uze/pull/315)) ([d954926](https://github.com/uze-sh/uze/commit/d9549260ccd491041510ef92052cf573d33945ba))
- **marketplace:** Set categories for the gsd, focus and contributions plugins ([#318](https://github.com/uze-sh/uze/pull/318)) ([d01d65c](https://github.com/uze-sh/uze/commit/d01d65c1989ca38bec36f4315c6eb60518138de0))

## [1.0.0-beta.20](https://github.com/uze-sh/uze/compare/v1.0.0-beta.19...v1.0.0-beta.20) - 2026-10-23

### Features

- **ui:** Mark running and finished shells on the tab strip ([#298](https://github.com/uze-sh/uze/pull/298)) ([4c5468c](https://github.com/uze-sh/uze/commit/4c5468c5143526f1c5c2c1ca786c0e27408c6b72))
- **ui:** Add per-project labels kept in config.toml ([#299](https://github.com/uze-sh/uze/pull/299)) ([9ba1102](https://github.com/uze-sh/uze/commit/9ba11027cb23b66f79df9563e79a145b5ab99e23))
- **cli:** Add uze usage to report uze's CPU, memory and disk ([#300](https://github.com/uze-sh/uze/pull/300)) ([3c284cf](https://github.com/uze-sh/uze/commit/3c284cf6f0b5ada099a3955c67f43ea6d5313317))

### Dependencies

- **deps:** Bump taiki-e/install-action from 2.87.28 to 2.87.29 ([#303](https://github.com/uze-sh/uze/pull/303)) ([cda92ef](https://github.com/uze-sh/uze/commit/cda92ef18dd8978a8280fc5fe29673a307788bd6))
- **deps:** Bump actions/setup-node from 7.0.0 to 7.1.0 ([#304](https://github.com/uze-sh/uze/pull/304)) ([3e9b881](https://github.com/uze-sh/uze/commit/3e9b88156f9d6cb81bb96b373b9d020ffebe0a98))
- **deps:** Bump dtolnay/rust-toolchain ([#305](https://github.com/uze-sh/uze/pull/305)) ([968982f](https://github.com/uze-sh/uze/commit/968982f7d0e5006cc5a7421a8b81878153dcd234))
- **deps:** Bump the cargo-dependencies group with 5 updates ([#306](https://github.com/uze-sh/uze/pull/306)) ([ab4c85e](https://github.com/uze-sh/uze/commit/ab4c85e3bd331acbe51f6fdba90edb5c2afe0ac0))

## [1.0.0-beta.19](https://github.com/uze-sh/uze/compare/v1.0.0-beta.18...v1.0.0-beta.19) - 2026-10-21

### Fixes

- **claude:** Read AGENTS.md natively instead of projecting an import ([#291](https://github.com/uze-sh/uze/pull/291)) ([0026831](https://github.com/uze-sh/uze/commit/00268317d892f593ce883aab1b0ab1bc7b5a8a50))
- **update:** Count the settle window from the release's publication ([#292](https://github.com/uze-sh/uze/pull/292)) ([eab69c2](https://github.com/uze-sh/uze/commit/eab69c2c10535320a7c76aabaf6e02af1ce49e32))
- **upgrade:** Flush the staged binary through a writable handle ([#294](https://github.com/uze-sh/uze/pull/294)) ([7ec624d](https://github.com/uze-sh/uze/commit/7ec624d8d78b78d969186a300f28d52ab5608861))
- **release:** Name the user in the tag push credential helper ([#296](https://github.com/uze-sh/uze/pull/296)) ([87852d7](https://github.com/uze-sh/uze/commit/87852d7cc6c3e291ee98a8f8fc9e28e832ff7b6b))
- **antigravity:** Name delivered agents without the colon 1.4.4 refuses ([#297](https://github.com/uze-sh/uze/pull/297)) ([c8e9958](https://github.com/uze-sh/uze/commit/c8e9958ffc22388f3217adac08cbb5dd155437c7))

### Chore

- **openspec:** Archive three implemented changes and record ADR-058 and ADR-059 ([#290](https://github.com/uze-sh/uze/pull/290)) ([952424a](https://github.com/uze-sh/uze/commit/952424ab6ad8aece5677dfec7a34dc3376ac632f))

### Style

- **ui:** Explain each workspace setting in the space overview drawer ([#289](https://github.com/uze-sh/uze/pull/289)) ([60b1340](https://github.com/uze-sh/uze/commit/60b13402566ad3d04120282cdb8032a6efeb52f2))
- **ui:** Label harness status rows by deliverer instead of mechanism ([#293](https://github.com/uze-sh/uze/pull/293)) ([db0f3cb](https://github.com/uze-sh/uze/commit/db0f3cb1098adaaa8522f48e2869fd08969a36bf))

## [1.0.0-beta.18](https://github.com/uze-sh/uze/compare/v1.0.0-beta.17...v1.0.0-beta.18) - 2026-10-20

### Features

- **ui:** Add the design-system skill and make every foot hint act on click ([#279](https://github.com/uze-sh/uze/pull/279)) ([559ab9f](https://github.com/uze-sh/uze/commit/559ab9f7cc1680f2cbe60440347971d73845f3f7))
- Move UZE's AGENTS.md regions into launch context and rules ([#280](https://github.com/uze-sh/uze/pull/280)) [**breaking**] ([4ff171d](https://github.com/uze-sh/uze/commit/4ff171d98993397b2bab1757f7dd56355f786046))
- **workspace:** Remove the space root and choose each agent's directory ([#285](https://github.com/uze-sh/uze/pull/285)) [**breaking**] ([56e1f07](https://github.com/uze-sh/uze/commit/56e1f07f620f315173813e8569ad1e4a8928bb6b))

### Fixes

- **remove:** Forget each receipt as soon as it is detached ([#281](https://github.com/uze-sh/uze/pull/281)) ([635225e](https://github.com/uze-sh/uze/commit/635225eef57d4f0388a316c6f624375d8125e763))

### Documentation

- Move path-specific guidance from AGENTS.md into .agents/rules ([#283](https://github.com/uze-sh/uze/pull/283)) ([86fa65c](https://github.com/uze-sh/uze/commit/86fa65c36dd74a03ef535227a85184c7b8fc29f1))

### Tests

- **remove:** Give the several-hook-groups test a handler Windows can run ([#284](https://github.com/uze-sh/uze/pull/284)) ([1616aab](https://github.com/uze-sh/uze/commit/1616aab9517ccadfb9203f5680207be7021d6604))

### Style

- **ui:** Lift only the sidebar's space in front onto the panel ([#282](https://github.com/uze-sh/uze/pull/282)) ([4e31f58](https://github.com/uze-sh/uze/commit/4e31f58c2204b67ef9a924747666862e19896f99))

## [1.0.0-beta.17](https://github.com/uze-sh/uze/compare/v1.0.0-beta.16...v1.0.0-beta.17) - 2026-10-18

### Features

- **ui:** Resize the sidebar timeline by dragging any section header at the foot ([#269](https://github.com/uze-sh/uze/pull/269)) ([5293cf1](https://github.com/uze-sh/uze/commit/5293cf1b40549acab943f0808bbce611852085bc))
- **workspace:** Add per-harness agent context for memory and briefings ([#268](https://github.com/uze-sh/uze/pull/268)) ([22b9d49](https://github.com/uze-sh/uze/commit/22b9d4917309be4e0b63682d5d06842ef3bf0dad))
- **workspace:** Add the space overview with an editable settings form ([#270](https://github.com/uze-sh/uze/pull/270)) ([74d325c](https://github.com/uze-sh/uze/commit/74d325c029bc643df77f849d3879b10abad3b9bd))
- **memory:** Add word search to agent memory and the space overview ([#272](https://github.com/uze-sh/uze/pull/272)) ([cc4cdb3](https://github.com/uze-sh/uze/commit/cc4cdb34d6e535545d13584935e21bbd036ccecc))
- **web:** Add the home Features section rendered from captured TUI takes ([#274](https://github.com/uze-sh/uze/pull/274)) ([f9f836e](https://github.com/uze-sh/uze/commit/f9f836e8dca8771bde66c0e1b21b725e15b27ef2))
- **memory:** Mark facts citing paths missing from the checkout ([#277](https://github.com/uze-sh/uze/pull/277)) ([98a87d7](https://github.com/uze-sh/uze/commit/98a87d7c5606fc1be953937f0cb2a143eb593401))

### Fixes

- **telemetry:** Bound the OTLP flush at exit to 500ms ([#265](https://github.com/uze-sh/uze/pull/265)) ([d53457f](https://github.com/uze-sh/uze/commit/d53457f04aeee8989d0195267154910d7f338434))
- **context:** Compose only plugins declared in agents.yaml into AGENTS.md ([#271](https://github.com/uze-sh/uze/pull/271)) ([916fb3a](https://github.com/uze-sh/uze/commit/916fb3a581ce7b2c0895e50bdf805eb674f74061))
- **workspace:** Reclaim orphaned Integrating tasks with a per-project delivery lock ([#273](https://github.com/uze-sh/uze/pull/273)) ([342f6d7](https://github.com/uze-sh/uze/commit/342f6d711dce23c07d827770bbce813875ea33c1))
- **ui:** List machine facts in the space overview's Memory tab ([#275](https://github.com/uze-sh/uze/pull/275)) ([bc0c7f8](https://github.com/uze-sh/uze/commit/bc0c7f83a9bd5bfd3bbce99c0c94dd7529bbfb43))
- **terminal:** End processes that left a pane's group when it closes ([#276](https://github.com/uze-sh/uze/pull/276)) ([8fa99c2](https://github.com/uze-sh/uze/commit/8fa99c2dafca24b297a3961ce449258de6a21952))

### Refactor

- **cli:** Render uze inspect with a row per harness ([#266](https://github.com/uze-sh/uze/pull/266)) ([327baf8](https://github.com/uze-sh/uze/commit/327baf8c7b9f73ddb01f4611026fc7bd544439d1))
- **home:** Move per-project locks into the project's record directory ([#267](https://github.com/uze-sh/uze/pull/267)) ([5d4fefa](https://github.com/uze-sh/uze/commit/5d4fefaf7f8f79028bb8eec83c0ccd2660bfd7c3))

## [1.0.0-beta.16](https://github.com/uze-sh/uze/compare/v1.0.0-beta.15...v1.0.0-beta.16) - 2026-10-17

### Features

- **integrations:** Refresh harness deliveries for current vendor releases ([#239](https://github.com/uze-sh/uze/pull/239)) ([fd0b4a7](https://github.com/uze-sh/uze/commit/fd0b4a738f7986aef9a48b191a0d764694ebfb21))
- **workspace:** Replace the work modal with a recent mode in the sidebar ([#240](https://github.com/uze-sh/uze/pull/240)) [**breaking**] ([27a0c9a](https://github.com/uze-sh/uze/commit/27a0c9a34dbbebccbb9f6a5c83e8f5f1820558d7))
- **playground:** Ping-pong plugin declaring every capability uze delivers ([#241](https://github.com/uze-sh/uze/pull/241)) ([9d903f3](https://github.com/uze-sh/uze/commit/9d903f3ab4b552515e1a618fe5201d29a1619701))
- **ui:** Make every keyboard hint a pointer target ([#251](https://github.com/uze-sh/uze/pull/251)) ([66e9f11](https://github.com/uze-sh/uze/commit/66e9f111d72996f5ed87b9f55848181b699c6ebc))
- **workspace:** Add a context menu to recent rows ([#255](https://github.com/uze-sh/uze/pull/255)) ([bbc36ae](https://github.com/uze-sh/uze/commit/bbc36ae3bfb75dc893260f0256549e31ab65c798))
- **workspace:** Add switch_harness to continue an agent on another harness ([#258](https://github.com/uze-sh/uze/pull/258)) ([ac43cec](https://github.com/uze-sh/uze/commit/ac43cec8bc3a948775780fb062d79f2af55f9ad9))
- **workspace:** Replace delivery handoff/pr with merge/push and add workspace.actions ([#259](https://github.com/uze-sh/uze/pull/259)) [**breaking**] ([7330f52](https://github.com/uze-sh/uze/commit/7330f523e9c7da027f3987838a1038035c375ce2))
- **code:** Render PNG, JPEG, GIF, WebP, BMP and ICO files as images ([#262](https://github.com/uze-sh/uze/pull/262)) ([5d2280c](https://github.com/uze-sh/uze/commit/5d2280c6d3b98d2ebc3ed7be4ec3a214bf57d019))
- **web:** Play the site's recordings as asciinema casts of real takes ([#263](https://github.com/uze-sh/uze/pull/263)) ([1d0b3a6](https://github.com/uze-sh/uze/commit/1d0b3a65e2258d4caaffc8c95029ef8dd90ab1e5))

### Fixes

- **workspace:** Place a resumed agent at its own checkout path ([#242](https://github.com/uze-sh/uze/pull/242)) ([5e95f3d](https://github.com/uze-sh/uze/commit/5e95f3dee3d6ba0ad67163e0060aee2e0d9a5d03))
- **antigravity:** Adopt a staged plugin identical to the generated one ([#243](https://github.com/uze-sh/uze/pull/243)) ([a95e027](https://github.com/uze-sh/uze/commit/a95e02762c2bc5c8bf05a4c8461ea44346c40a54))
- **trust:** Require whitespace before an inline `!` command in Skills ([#249](https://github.com/uze-sh/uze/pull/249)) ([c8eb86c](https://github.com/uze-sh/uze/commit/c8eb86c65d0e60c25cf2c36304153b38e858d342))
- **workspace:** Open manage from recent in one click ([#250](https://github.com/uze-sh/uze/pull/250)) ([d328454](https://github.com/uze-sh/uze/commit/d328454882199371e72d82c29aeb5575de443fb8))
- **ui:** Render the commit popover body as reflowed markdown ([#253](https://github.com/uze-sh/uze/pull/253)) ([322a695](https://github.com/uze-sh/uze/commit/322a695c074fe161e993df913980ec10f39770c6))
- **workspace:** Trim a subagent's freed checkout on the next collection ([#254](https://github.com/uze-sh/uze/pull/254)) ([66491d7](https://github.com/uze-sh/uze/commit/66491d775edba97da9cf47a950d78be1f60aa3fb))
- **workspace:** List every recorded agent in recent ([#256](https://github.com/uze-sh/uze/pull/256)) ([79afdb8](https://github.com/uze-sh/uze/commit/79afdb87b4ac11d7519aa2ca741d39aadb4a5d3f))
- Harden process signals, slot Git calls and generated hook wrappers ([#257](https://github.com/uze-sh/uze/pull/257)) ([9b89f28](https://github.com/uze-sh/uze/commit/9b89f2891a1c5ff311d5172eee479bf20981ab87))
- **workspace:** Leave subagent checkouts out of recent ([#261](https://github.com/uze-sh/uze/pull/261)) ([f68bb1b](https://github.com/uze-sh/uze/commit/f68bb1b11c0b4c3f5767c13721a380d9002ffb97))

### Documentation

- **openspec:** Archive eight delivered changes ([#260](https://github.com/uze-sh/uze/pull/260)) ([3406d1e](https://github.com/uze-sh/uze/commit/3406d1e6b9669b45c0dc87f14205b86a7eabe7a5))

### Dependencies

- **deps:** Bump actions/upload-artifact from 7.0.1 to 7.0.2 ([#244](https://github.com/uze-sh/uze/pull/244)) ([25ca1dc](https://github.com/uze-sh/uze/commit/25ca1dc4b8b08bb553269ebb3be8e8d03c953851))
- **deps:** Bump dtolnay/rust-toolchain from 7e38f4b43b4db5c8dd498af069a4f6196df1d067 to e2a55d2ffb04f378e9626c28d38b36d230d1e12f ([#245](https://github.com/uze-sh/uze/pull/245)) ([0162387](https://github.com/uze-sh/uze/commit/016238711f05f771339df46acd1d54660e36465f))
- **deps:** Bump taiki-e/install-action from 2.87.25 to 2.87.28 ([#246](https://github.com/uze-sh/uze/pull/246)) ([3299a64](https://github.com/uze-sh/uze/commit/3299a64a40754333c26a9b74080c21045fd1d4bc))
- **deps:** Bump actions/download-artifact from 8.0.1 to 8.0.2 ([#247](https://github.com/uze-sh/uze/pull/247)) ([8bb5673](https://github.com/uze-sh/uze/commit/8bb56732c8effa6f0ef3b776928a813333203987))
- **deps:** Bump the cargo-dependencies group with 7 updates ([#248](https://github.com/uze-sh/uze/pull/248)) ([3b09029](https://github.com/uze-sh/uze/commit/3b090299bd2d772131340484a579b4a2b3ec87e6))

### Chore

- **openspec:** Adopt openspec@ai and gate CI on openspec validate --strict ([#252](https://github.com/uze-sh/uze/pull/252)) ([29b3a37](https://github.com/uze-sh/uze/commit/29b3a37154359c1933c982bbae29c163e65cf595))

## [1.0.0-beta.15](https://github.com/uze-sh/uze/compare/v1.0.0-beta.14...v1.0.0-beta.15) - 2026-10-14

### Features

- **workspace:** Place new agents on the remote-tracking target tip ([#233](https://github.com/uze-sh/uze/pull/233)) ([d7ca536](https://github.com/uze-sh/uze/commit/d7ca5364a8142e62f6e264b51f645bf5c6bcd744))

### Fixes

- **terminal:** Ask every live server for its protocol instead of trusting its image ([#229](https://github.com/uze-sh/uze/pull/229)) ([1c53c0e](https://github.com/uze-sh/uze/commit/1c53c0ee68f29f6a2123ad5e28868c9fdfaf20a9))
- **terminal:** Pass the client's palette to `terminal serve` at start ([#230](https://github.com/uze-sh/uze/pull/230)) ([91cc5ec](https://github.com/uze-sh/uze/commit/91cc5ec3b80587498667a6842fc19e68b8d9d3d9))
- **workspace:** Release slots held by a stale tip or a harness daemon ([#232](https://github.com/uze-sh/uze/pull/232)) ([48e675e](https://github.com/uze-sh/uze/commit/48e675eeddf22be78bb57b17f2d7433cefe4d830))
- **ui:** Slide section rows and flat-row details under the pointer ([#234](https://github.com/uze-sh/uze/pull/234)) ([8d5f8e7](https://github.com/uze-sh/uze/commit/8d5f8e77bc88f7d176c569ffb8a807fa4111ea54))
- Harden workspace crates against races, panics and unsafe writes ([#235](https://github.com/uze-sh/uze/pull/235)) ([453132b](https://github.com/uze-sh/uze/commit/453132bea25e98467e895e12df3be4b5b7b2a56a))
- **workspace:** Admit a launch of an agent recorded without a launch key ([#236](https://github.com/uze-sh/uze/pull/236)) ([334fe6f](https://github.com/uze-sh/uze/commit/334fe6fe0620e43c734d8d35bc9f915ba4b845cc))

### CI

- **windows:** Skip the Defender exclusion when its service is not running ([#231](https://github.com/uze-sh/uze/pull/231)) ([ce5ca00](https://github.com/uze-sh/uze/commit/ce5ca003beab582c70e27da370291d695418bfab))
- **release:** Install Bun for the release gate ([#237](https://github.com/uze-sh/uze/pull/237)) ([5b44ce7](https://github.com/uze-sh/uze/commit/5b44ce7a819466cbc46c7755ccf260cf19a659ed))

## [1.0.0-beta.14](https://github.com/uze-sh/uze/compare/v1.0.0-beta.13...v1.0.0-beta.14) - 2026-10-13

### Features

- **workspace:** Shelve agent work in refs/uze/shelf instead of parking checkouts ([#223](https://github.com/uze-sh/uze/pull/223)) [**breaking**] ([81a427b](https://github.com/uze-sh/uze/commit/81a427b4d5e5996c1ad24f58057953155c3358a9))
- **workspace:** Name agent work by default ([#219](https://github.com/uze-sh/uze/pull/219)) ([1484727](https://github.com/uze-sh/uze/commit/1484727c86614717e821217210e02880cf0ce828))

### Fixes

- **security:** Require operator consent for code a project manifest declares ([#220](https://github.com/uze-sh/uze/pull/220)) [**breaking**] ([3578398](https://github.com/uze-sh/uze/commit/35783988f5d0a9249fcc10a3ba96f946c6819c40))
- **terminal:** Classify a pane's program as the pane from its first connection ([#222](https://github.com/uze-sh/uze/pull/222)) ([acfca9c](https://github.com/uze-sh/uze/commit/acfca9c3d42db1a44ff8187aa8e132b79a5cc578))

### Performance

- **workspace:** Cache evaluation repository reads ([#213](https://github.com/uze-sh/uze/pull/213)) ([8f28a86](https://github.com/uze-sh/uze/commit/8f28a868d76cf703c9309ae7d499dfe61db68727))
- **conformance:** End Lab waits on ready-screen markers instead of fixed sleeps ([#221](https://github.com/uze-sh/uze/pull/221)) ([a00d2b5](https://github.com/uze-sh/uze/commit/a00d2b56655bc6ddecbf43688752dd70b8ef7938))

### Refactor

- **web:** Simplify opengraph image ([#215](https://github.com/uze-sh/uze/pull/215)) ([7e31f89](https://github.com/uze-sh/uze/commit/7e31f89f3295dd2f86d97be61d4d171bbdabd1af))

### Documentation

- **release:** Condense generated install guidance ([#214](https://github.com/uze-sh/uze/pull/214)) ([01377a4](https://github.com/uze-sh/uze/commit/01377a461727aae8457be98f9c4e56701d9b92bb))
- **openspec:** Add the frozen add-extension-platform change ([#136](https://github.com/uze-sh/uze/pull/136)) ([78890be](https://github.com/uze-sh/uze/commit/78890bed588aeffc76d0abde448a2d2cb8e9ef77))
- **openspec:** Propose tracking the repositories an agent touches ([#224](https://github.com/uze-sh/uze/pull/224)) ([cca01b6](https://github.com/uze-sh/uze/commit/cca01b64255226e44b778d9207fffa4991adaf04))

### CI

- **release:** Build release binaries under bash on Windows runners ([#226](https://github.com/uze-sh/uze/pull/226)) ([4848b95](https://github.com/uze-sh/uze/commit/4848b95972d842ff1e58d0fd2331979b8c835839))
- **release:** Write the release tag in publish, after the build and the signature ([#227](https://github.com/uze-sh/uze/pull/227)) ([72f1173](https://github.com/uze-sh/uze/commit/72f11738e0618f1b7fc90ad1c79da1def37416b7))

### Dependencies

- **deps:** Bump dtolnay/rust-toolchain ([#216](https://github.com/uze-sh/uze/pull/216)) ([4b5ce37](https://github.com/uze-sh/uze/commit/4b5ce377588d0d3c4f5f4992f384bbecda166ddf))
- **deps:** Bump taiki-e/install-action from 2.87.21 to 2.87.25 ([#217](https://github.com/uze-sh/uze/pull/217)) ([533cf60](https://github.com/uze-sh/uze/commit/533cf600c7c7d2dbe7100cd7be443760af97e67a))
- **deps:** Bump the cargo-dependencies group with 3 updates ([#218](https://github.com/uze-sh/uze/pull/218)) ([b634721](https://github.com/uze-sh/uze/commit/b634721f2a919e531e0ce605c11a204bdd265bb2))

## [1.0.0-beta.13](https://github.com/uze-sh/uze/compare/v1.0.0-beta.12...v1.0.0-beta.13) - 2026-10-07

### Features

- **theme:** Add an adaptive theme that follows the system color scheme ([#205](https://github.com/uze-sh/uze/pull/205)) ([3453abb](https://github.com/uze-sh/uze/commit/3453abb92f299300580c42e1f9bcc6727d5799aa))
- **code:** Hide files.exclude patterns from the file tree ([#207](https://github.com/uze-sh/uze/pull/207)) ([3e7d65d](https://github.com/uze-sh/uze/commit/3e7d65d9ab94bd8cf3fc7b756148ca549662c4e9))
- **highlight:** Vendor a PowerShell grammar for the code surface ([#209](https://github.com/uze-sh/uze/pull/209)) ([e289167](https://github.com/uze-sh/uze/commit/e28916736fe5c660513acd41f72a27c5909b20bd))
- **workspace:** Render a generated shell tab label as its foreground process ([#210](https://github.com/uze-sh/uze/pull/210)) ([00124c9](https://github.com/uze-sh/uze/commit/00124c93cba5e21c6ab25ec181eb275720da960a))
- **hooks:** Add exec-form handlers, transform and plugin requirements ([#204](https://github.com/uze-sh/uze/pull/204)) ([3aa314d](https://github.com/uze-sh/uze/commit/3aa314da67042cb94bf0062afa7d62745f7232e3))

### Fixes

- **setup:** Retry official installers that exit unsuccessfully ([#208](https://github.com/uze-sh/uze/pull/208)) ([c0261e9](https://github.com/uze-sh/uze/commit/c0261e9afa77446220d0c3dd9ff9dc8e46f18fd3))

### Documentation

- **openspec:** Propose project-rules and plugin-rules ([#203](https://github.com/uze-sh/uze/pull/203)) ([dcaad17](https://github.com/uze-sh/uze/commit/dcaad17aff7cb76abfc4a5c57f4ea06aa78a5a0a))

### Tests

- **platform:** Fix the stdio pty deadlock that hung Test (macos) ([#211](https://github.com/uze-sh/uze/pull/211)) ([6d8ab27](https://github.com/uze-sh/uze/commit/6d8ab279178d39af76d81755976832b7bc12ae56))

### Other

- **conformance:** Trim the Lab image's build context and duplicated layers ([#206](https://github.com/uze-sh/uze/pull/206)) ([134a9d2](https://github.com/uze-sh/uze/commit/134a9d2c8a4aaf3640108dff037f529898e94dd3))

## [1.0.0-beta.12](https://github.com/uze-sh/uze/compare/v1.0.0-beta.11...v1.0.0-beta.12) - 2026-10-06

### Features

- **theme:** Adopt a monochrome default across the TUI, CLI and site ([#193](https://github.com/uze-sh/uze/pull/193)) ([ed42e59](https://github.com/uze-sh/uze/commit/ed42e5979478d5c4b5a75b5cb8c6da9f358fa51b))
- **ui:** Share one drawer width across the management screens ([#195](https://github.com/uze-sh/uze/pull/195)) ([15d0e32](https://github.com/uze-sh/uze/commit/15d0e322eae8849eb91d2fe2edfd8b6eb70555b0))
- **manifest:** Move agents.yaml workspace keys under `workspace:` ([#196](https://github.com/uze-sh/uze/pull/196)) [**breaking**] ([7965baf](https://github.com/uze-sh/uze/commit/7965bafa9c2ffba3c07f374ce85c08b607ea622b))
- **spec:** List ADRs from `workspace.artifacts` as a Decisions subject ([#197](https://github.com/uze-sh/uze/pull/197)) ([3bf25bc](https://github.com/uze-sh/uze/commit/3bf25bc54708c8f6948af63200fc39069af6ede7))
- **ui:** Render backtick-quoted spans in toasts as inline code ([#199](https://github.com/uze-sh/uze/pull/199)) ([9b7d720](https://github.com/uze-sh/uze/commit/9b7d720df5253d53652ddd8868cf3dcad7e2130e))
- **ui:** Draw an open surface's navigation in the tab strip's leading slot ([#198](https://github.com/uze-sh/uze/pull/198)) ([bf23993](https://github.com/uze-sh/uze/commit/bf2399324949ed7146ff0de88722c4a92d856cd8))
- **site:** Pin the home hero and hand off to the session on scroll ([#201](https://github.com/uze-sh/uze/pull/201)) ([a7c5e85](https://github.com/uze-sh/uze/commit/a7c5e85d84337d23eabfdc7ddb281492f33a37cd))

### CI

- Fail the Gate on jobs cancelled without a runner ([#194](https://github.com/uze-sh/uze/pull/194)) ([5f89998](https://github.com/uze-sh/uze/commit/5f8999863b043e024a4e05f9cd93a61b16bca091))
- **test:** Run the workspace suite with cargo-nextest ([#200](https://github.com/uze-sh/uze/pull/200)) ([35c92fd](https://github.com/uze-sh/uze/commit/35c92fd21f5734d2b9f8cbc7227922db75ab485a))

## [1.0.0-beta.11](https://github.com/uze-sh/uze/compare/v1.0.0-beta.10...v1.0.0-beta.11) - 2026-10-05

### Features

- Add native Windows x64 and Arm builds as an experimental platform ([#190](https://github.com/uze-sh/uze/pull/190)) ([384106e](https://github.com/uze-sh/uze/commit/384106eba3de4b9dbee35260f5c65b98f18d3326))

### CI

- **release:** Build Windows archives in the release package matrix ([#191](https://github.com/uze-sh/uze/pull/191)) ([0cd5328](https://github.com/uze-sh/uze/commit/0cd5328bc2b73d041f1e84762f5a723e04a7842f))

## [1.0.0-beta.10](https://github.com/uze-sh/uze/compare/v1.0.0-beta.9...v1.0.0-beta.10) - 2026-10-03

### Features

- **ui:** Replace the manage modal sidebar with tabs and a marketplace tree ([#181](https://github.com/uze-sh/uze/pull/181)) ([5e28bb6](https://github.com/uze-sh/uze/commit/5e28bb67b53c40ae33f7d2c689d8a04d11b70d6d))
- **marketplace:** Read plugin description and keywords from plugin.json ([#186](https://github.com/uze-sh/uze/pull/186)) [**breaking**] ([22b5555](https://github.com/uze-sh/uze/commit/22b5555a4cb837e5446ae33019df2cad66645329))
- **theme:** Replace the status.working braille spinner with a · ∙ + ∗ twinkle ([#187](https://github.com/uze-sh/uze/pull/187)) ([1143832](https://github.com/uze-sh/uze/commit/114383254c68f72fd68692da51758fcbf84840ee))

### Fixes

- **update:** Record the mirror head in catalogue.json on every fetch ([#188](https://github.com/uze-sh/uze/pull/188)) ([353719f](https://github.com/uze-sh/uze/commit/353719f78ae82198f26cc5d4e6981963112fc1b1))

### Refactor

- Split main.rs, the orchestrator and runtime.rs by concern ([#180](https://github.com/uze-sh/uze/pull/180)) ([3b9462c](https://github.com/uze-sh/uze/commit/3b9462c4f67d4252eaf98513ecebc8fc0f7de73b))
- **integrations:** Declare each harness's HookTarget in its own vertical ([#183](https://github.com/uze-sh/uze/pull/183)) ([be5acbd](https://github.com/uze-sh/uze/commit/be5acbdb538a947c7e2f70920d70f8120cb44448))
- **keys:** Reduce the default keymap to one chord per action ([#184](https://github.com/uze-sh/uze/pull/184)) ([081204d](https://github.com/uze-sh/uze/commit/081204d72c5b4c9ec2a0d093cb5656e5b2072b19))

### Documentation

- Mark macOS as stable and archive support-macos ([#182](https://github.com/uze-sh/uze/pull/182)) ([64f28ba](https://github.com/uze-sh/uze/commit/64f28bad6ed31050ce4070f7074867ecf99f0a5c))
- **openspec:** Archive eleven delivered changes, aligned with the code ([#185](https://github.com/uze-sh/uze/pull/185)) ([a2037c9](https://github.com/uze-sh/uze/commit/a2037c9a1476dfd0e7c0498d41ab5ce8bcd42f6b))

## [1.0.0-beta.9](https://github.com/uze-sh/uze/compare/v1.0.0-beta.8...v1.0.0-beta.9) - 2026-10-03

### Features

- **spec:** Read Superpowers and GSD projects in the spec surface ([#175](https://github.com/uze-sh/uze/pull/175)) ([676a1b1](https://github.com/uze-sh/uze/commit/676a1b1acb583dbf7bef9f72ee9c661d0494b8ce))

### Fixes

- **ui:** Scope health alerts to configured harnesses ([#176](https://github.com/uze-sh/uze/pull/176)) ([74f8bf3](https://github.com/uze-sh/uze/commit/74f8bf3ad0f0b7572529c42e7dbe626255d786a7))
- **ui:** Drop controls from extension empty states ([#177](https://github.com/uze-sh/uze/pull/177)) ([88cb84b](https://github.com/uze-sh/uze/commit/88cb84b0637339590da3ea1dcf04eb7a96d888a4))

### Refactor

- **setup:** Remove the shell rc PATH block take-back ([#174](https://github.com/uze-sh/uze/pull/174)) ([4d3994e](https://github.com/uze-sh/uze/commit/4d3994e8048573901b20cf1b1ca76fd59112c743))

### Documentation

- **demo:** Re-record every demo GIF against the current CLI ([#178](https://github.com/uze-sh/uze/pull/178)) ([b7dda12](https://github.com/uze-sh/uze/commit/b7dda12ee577a827772d258fcfc52d17ad703f8b))

## [1.0.0-beta.8](https://github.com/uze-sh/uze/compare/v1.0.0-beta.7...v1.0.0-beta.8) - 2026-10-01

### Fixes

- **setup:** Run provisioning commands without a controlling terminal ([#172](https://github.com/uze-sh/uze/pull/172)) ([a68e873](https://github.com/uze-sh/uze/commit/a68e8738d241a275098c0dc19e3a1d0f50dc06a0))

## [1.0.0-beta.7](https://github.com/uze-sh/uze/compare/v1.0.0-beta.6...v1.0.0-beta.7) - 2026-10-01

### Features

- **ui:** Add host text selection to the agent drawer ([#169](https://github.com/uze-sh/uze/pull/169)) ([c8928ef](https://github.com/uze-sh/uze/commit/c8928ef2f9e2b1199024c2fafdcb51f7612ce5f3))

### Fixes

- **telemetry:** Silence spans opened under timer-driven TUI passes ([#170](https://github.com/uze-sh/uze/pull/170)) ([1c09d41](https://github.com/uze-sh/uze/commit/1c09d41f568fd3a806336a9715b9122dbbebc1ae))

### Dependencies

- **deps:** Bump taiki-e/install-action from 2.87.19 to 2.87.21 ([#167](https://github.com/uze-sh/uze/pull/167)) ([501f52d](https://github.com/uze-sh/uze/commit/501f52d4038190ba38d12dc86da7c5577cb6a562))
- **deps:** Bump rmcp and thiserror ([#168](https://github.com/uze-sh/uze/pull/168)) ([5d035da](https://github.com/uze-sh/uze/commit/5d035daafe0272d219e4a074f6db36f9411cf6de))

## [1.0.0-beta.6](https://github.com/uze-sh/uze/compare/v1.0.0-beta.5...v1.0.0-beta.6) - 2026-10-01

### Features

- **code:** Add pointer text selection with copy-on-release to the diff and editor ([#161](https://github.com/uze-sh/uze/pull/161)) ([14bb61b](https://github.com/uze-sh/uze/commit/14bb61b6cd257ae46fe9261064568c6ba7119cdb))
- **cli:** Rewrite command reports around one output grammar ([#160](https://github.com/uze-sh/uze/pull/160)) ([9aa82ec](https://github.com/uze-sh/uze/commit/9aa82ecfcf0bf16ae6d9684c09105082814de964))
- **workspace:** List prompt history in the agent drawer ([#162](https://github.com/uze-sh/uze/pull/162)) ([1c255f3](https://github.com/uze-sh/uze/commit/1c255f384a81009ec17d72342be9f16ca214e997))
- **ui:** Move pointer text selection into a host-owned selection module ([#165](https://github.com/uze-sh/uze/pull/165)) ([7380f7a](https://github.com/uze-sh/uze/commit/7380f7a82aaf2838a1e2436a6260c2d01d7556da))

### Fixes

- **ui:** Render toasts above every surface and route their gestures first ([#163](https://github.com/uze-sh/uze/pull/163)) ([f799b40](https://github.com/uze-sh/uze/commit/f799b40a1207b0c8a7c27a09b58fabab598007b9))
- **web:** Bump next to 16.3.8 for GHSA-vcvr-r3jv-pc5j ([#164](https://github.com/uze-sh/uze/pull/164)) ([b26a439](https://github.com/uze-sh/uze/commit/b26a439a01246e2d5e4936b2517ec11b6b66374a))

## [1.0.0-beta.5](https://github.com/uze-sh/uze/compare/v1.0.0-beta.4...v1.0.0-beta.5) - 2026-09-30

### Features

- Separate the package manager and the workspace ([#157](https://github.com/uze-sh/uze/pull/157)) ([ae58e9f](https://github.com/uze-sh/uze/commit/ae58e9fc638747a7d3b2460ee5307f663e0751d5))

### Fixes

- **workspace:** Set up the harnesses the machine has before it opens ([#158](https://github.com/uze-sh/uze/pull/158)) ([3d384a1](https://github.com/uze-sh/uze/commit/3d384a1d098c91db49cd19df13837e33113b9fc9))

## [1.0.0-beta.4](https://github.com/uze-sh/uze/compare/v1.0.0-beta.3...v1.0.0-beta.4) - 2026-09-29

### Features

- **delivery:** Deliver the whole plugin to every harness in its own dialect ([#155](https://github.com/uze-sh/uze/pull/155)) ([10e5878](https://github.com/uze-sh/uze/commit/10e5878e7bbcd6ddc92029b5dd37a61674a95f93))

### Refactor

- **ui:** Remove the subagent rows from the workspace sidebar ([#153](https://github.com/uze-sh/uze/pull/153)) ([a7abdac](https://github.com/uze-sh/uze/commit/a7abdac071b9dc3c0392e6fa1a0a7f1d70213f55))

## [1.0.0-beta.3](https://github.com/uze-sh/uze/compare/v1.0.0-beta.2...v1.0.0-beta.3) - 2026-09-28

### Features

- **spec:** Read Spec Kit projects in the spec surface ([#142](https://github.com/uze-sh/uze/pull/142)) ([90050cc](https://github.com/uze-sh/uze/commit/90050cc8923722244e132b8dea600fcb507c82f9))
- **code:** Render an empty state for binary files in contents and diff ([#143](https://github.com/uze-sh/uze/pull/143)) ([9b5eb94](https://github.com/uze-sh/uze/commit/9b5eb94ab9f366311ed7eacba51535ab9a4e8169))
- **extensions:** Add an enable/disable switch for built-in extensions ([#145](https://github.com/uze-sh/uze/pull/145)) ([b796c0d](https://github.com/uze-sh/uze/commit/b796c0dfa6d1dca75d2739a2082ebba7c7af8367))
- **ui:** Split the plugins screen into a marketplace rail and plugin table ([#144](https://github.com/uze-sh/uze/pull/144)) ([9e8620a](https://github.com/uze-sh/uze/commit/9e8620a826f26d68d5573a263a5858fb4ffac809))
- **web:** Add the animated delivery illustration to the landing page ([#151](https://github.com/uze-sh/uze/pull/151)) ([addb43c](https://github.com/uze-sh/uze/commit/addb43cd0a6aaa7626433e6747f923e39e9d3d3d))

### Fixes

- **core:** Hold plugin, marketplace and alias names to lowercase kebab-case ([#146](https://github.com/uze-sh/uze/pull/146)) ([4bab676](https://github.com/uze-sh/uze/commit/4bab676182c6c91f5fe883cbf223c5f33904b483))
- **code:** Route presses on the content scrollbar to the code surface ([#149](https://github.com/uze-sh/uze/pull/149)) ([6352d37](https://github.com/uze-sh/uze/commit/6352d3786933f5be6fd268958bc639a41b73d35b))
- **ui:** Anchor pane text selection to the scrollback ([#147](https://github.com/uze-sh/uze/pull/147)) ([b009c93](https://github.com/uze-sh/uze/commit/b009c93aa67eda2a19c0afc02c836dd9d742afe0))

### Documentation

- **demo:** Re-record every demo against the current build ([#150](https://github.com/uze-sh/uze/pull/150)) ([f8add83](https://github.com/uze-sh/uze/commit/f8add835c3f7c4fbee0337a9e4c576db64ab5686))

### CI

- Reuse proven E2E legs and run the journeys and the Lab in parallel ([#148](https://github.com/uze-sh/uze/pull/148)) ([5392815](https://github.com/uze-sh/uze/commit/5392815c47cd5eb0532c138dd9d8b80a37a4f32a))

## [1.0.0-beta.2](https://github.com/uze-sh/uze/compare/v1.0.0-beta.1...v1.0.0-beta.2) - 2026-09-27

### Features

- **spec:** Add the spec surface for OpenSpec changes and tasks ([#138](https://github.com/uze-sh/uze/pull/138)) ([47988ef](https://github.com/uze-sh/uze/commit/47988ef86478d3d8022ddad60ada98416c2c4f51))

### Fixes

- **antigravity:** Read an empty `agy plugin list` as no imports ([#135](https://github.com/uze-sh/uze/pull/135)) ([b8c7f84](https://github.com/uze-sh/uze/commit/b8c7f84882457771f5c65f7770fd35376bfd86ce))
- **ui:** Resume a task on enter in the work list instead of opening its slot as a space ([#139](https://github.com/uze-sh/uze/pull/139)) ([5a46a0a](https://github.com/uze-sh/uze/commit/5a46a0ab171ea8b8ebc40104c4bdec6a29b17f65))

### Performance

- **checkout:** Remember whether a branch is integrated per pair of commits ([#140](https://github.com/uze-sh/uze/pull/140)) ([a1809de](https://github.com/uze-sh/uze/commit/a1809dec613f15f622cb36810de40c8a63c82227))

### Documentation

- **openspec:** Archive nine delivered changes ([#137](https://github.com/uze-sh/uze/pull/137)) ([6e6a83c](https://github.com/uze-sh/uze/commit/6e6a83c6fc57dbd40c9ec1f7f383c718243a66c1))

## [1.0.0-beta.1](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.10...v1.0.0-beta.1) - 2026-09-27

### Features

- **worktree:** Account for checkouts by recorded ownership ([#128](https://github.com/uze-sh/uze/pull/128)) ([8a32af3](https://github.com/uze-sh/uze/commit/8a32af396e4f9c418745a555ab8dd292a2e2f605))
- **web:** Add a changelog page rendered from CHANGELOG.md ([#133](https://github.com/uze-sh/uze/pull/133)) ([e62c9df](https://github.com/uze-sh/uze/commit/e62c9df45b4a1f09ac015ad9a81431b037152b82))
- **ui:** List the code surface's changes flat with a per-file context menu ([#132](https://github.com/uze-sh/uze/pull/132)) ([d135f87](https://github.com/uze-sh/uze/commit/d135f8799dc387d0da5aa3753cda43df64dcdea4))

### Fixes

- **ui:** Move the pull/push counts to the header and fix the changes tree indent ([#129](https://github.com/uze-sh/uze/pull/129)) ([a363801](https://github.com/uze-sh/uze/commit/a363801dd8d35cde4901b946dfd39366e25fc82a))
- **agent:** Label an agent in the operator's checkout on `agent work name` ([#130](https://github.com/uze-sh/uze/pull/130)) ([8476a17](https://github.com/uze-sh/uze/commit/8476a17bb5c03334be5ea143050e091b64be75d6))
- **code:** Repair text input and grammar detection in the file editor ([#134](https://github.com/uze-sh/uze/pull/134)) ([e91e523](https://github.com/uze-sh/uze/commit/e91e5238b7f6bf57afee13608d85fe14fcb2860c))

### Chore

- **versioning:** Move the release series from alpha to 1.0.0-beta ([#131](https://github.com/uze-sh/uze/pull/131)) ([a87fa45](https://github.com/uze-sh/uze/commit/a87fa450c8506c28c2ff5c94daf5642d3ba7fa23))

## [0.0.0-alpha.10](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.9...v0.0.0-alpha.10) - 2026-09-26

### Features

- **workspace:** Ring the terminal bell when an agent turn settles ([#108](https://github.com/uze-sh/uze/pull/108)) ([adbeef1](https://github.com/uze-sh/uze/commit/adbeef1de00866036a3c0dee8a4b9eb1c530e5b7))
- **marketplace:** Add a transport ladder and canonical https identity for marketplaces ([#106](https://github.com/uze-sh/uze/pull/106)) ([42afc3a](https://github.com/uze-sh/uze/commit/42afc3ae63e0a161f00745ab3f86a724abf29637))
- **workspace:** Copy a pane's selected text via OSC 52 on mouse release ([#113](https://github.com/uze-sh/uze/pull/113)) ([bd75266](https://github.com/uze-sh/uze/commit/bd752669b7584bcfeb05177306b92926fb2043dd))
- **ui:** Rename the sidebar header's "new" control to "+ space" ([#114](https://github.com/uze-sh/uze/pull/114)) ([c550d29](https://github.com/uze-sh/uze/commit/c550d29559b39ce25e3f2022a63be38e0861eec1))
- **ui:** Move the new-agent control to the selected space's sidebar row ([#116](https://github.com/uze-sh/uze/pull/116)) ([f2df12f](https://github.com/uze-sh/uze/commit/f2df12fc0ea4853b7e08ae62139d4b9a97143201))
- **cli:** Flatten the command grammar ([#112](https://github.com/uze-sh/uze/pull/112)) [**breaking**] ([b471fb4](https://github.com/uze-sh/uze/commit/b471fb45fb38854c2c7de545560f8e939ee9215a))
- **ui:** Render the code and architect extensions in the pane area ([#120](https://github.com/uze-sh/uze/pull/120)) ([4a83e85](https://github.com/uze-sh/uze/commit/4a83e85c4c627da276082293a1139c815048608b))
- **ui:** Start the agent directly when one harness is set up ([#126](https://github.com/uze-sh/uze/pull/126)) ([d6efaef](https://github.com/uze-sh/uze/commit/d6efaef6124db28f3782aba551b80d6a505efb07))

### Fixes

- **ui:** Move the rename caret with the arrow, home, end and delete keys ([#115](https://github.com/uze-sh/uze/pull/115)) ([97f6ffa](https://github.com/uze-sh/uze/commit/97f6ffae3717d88a416d3743cc4e4dce6779b220))
- **ui:** Route sidebar clicks past a shell that started a harness ([#117](https://github.com/uze-sh/uze/pull/117)) ([65e5aa1](https://github.com/uze-sh/uze/commit/65e5aa1043ef4852ee4037bce6f160c877ec1978))

### Documentation

- Move the documentation domain to uze.sh ([#119](https://github.com/uze-sh/uze/pull/119)) ([d73157f](https://github.com/uze-sh/uze/commit/d73157f652c58b949d0ee5c64395c12ac9a1de16))
- **demo:** Re-record the demos against the pane-area extensions ([#124](https://github.com/uze-sh/uze/pull/124)) ([f54551e](https://github.com/uze-sh/uze/commit/f54551eb877f34ea231a24efbb43bd937265c532))
- **web:** Rewrite the docs into guide, advanced and reference sections ([#125](https://github.com/uze-sh/uze/pull/125)) ([1d23262](https://github.com/uze-sh/uze/commit/1d23262f18c8b46c0efc4fe816063f3859471f57))

### Dependencies

- **deps:** Bump tailscale/github-action from 3.3.0 to 4.2.0 ([#109](https://github.com/uze-sh/uze/pull/109)) ([284e619](https://github.com/uze-sh/uze/commit/284e619ee306b2e50ec547cb9092c898f08867f5))
- **deps:** Bump taiki-e/install-action from 2.87.12 to 2.87.17 ([#110](https://github.com/uze-sh/uze/pull/110)) ([43ac795](https://github.com/uze-sh/uze/commit/43ac795027396234b4a48b269cda35f3b793ba95))
- **deps:** Bump the cargo-dependencies group with 5 updates ([#111](https://github.com/uze-sh/uze/pull/111)) ([0cfd9db](https://github.com/uze-sh/uze/commit/0cfd9dbcf4c3fa85cf368dda8eddf3b93bbdf1e6))
- **deps:** Bump taiki-e/install-action from 2.87.17 to 2.87.19 ([#121](https://github.com/uze-sh/uze/pull/121)) ([1e61362](https://github.com/uze-sh/uze/commit/1e61362d9e16d9e65e97ea45c0a6b5c241280615))
- **deps:** Bump noyalib from 0.0.45 to 0.0.51 in the cargo-dependencies group ([#122](https://github.com/uze-sh/uze/pull/122)) ([dbf49cb](https://github.com/uze-sh/uze/commit/dbf49cb9c0d000d683e9da2e4c14db43a14a007d))

### Chore

- Point repository references at uze-sh/uze ([#123](https://github.com/uze-sh/uze/pull/123)) ([d5d75a2](https://github.com/uze-sh/uze/commit/d5d75a2b3d8e99d96e5ffbde1ff2307bfbcce316))

### Style

- **ui:** Draw the new-agent control in the current agent's hue ([#118](https://github.com/uze-sh/uze/pull/118)) ([fd3755d](https://github.com/uze-sh/uze/commit/fd3755d7e7b972c198fae4d331477c46c615c344))

## [0.0.0-alpha.9](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.8...v0.0.0-alpha.9) - 2026-09-23

### Features

- **update:** Add `uze upgrade`, announce only an installed update, read its notes in a modal ([#100](https://github.com/uze-sh/uze/pull/100)) ([b2f3ab5](https://github.com/uze-sh/uze/commit/b2f3ab5889b6b3138fb6b90410c826a69d1223bf))
- **workspace:** Run harness setup on first run and list only configured agents ([#103](https://github.com/uze-sh/uze/pull/103)) ([a848e65](https://github.com/uze-sh/uze/commit/a848e6502c6f75c9cca1fb7511059858073a9014))

### Refactor

- **ui:** Share the card grid between extensions and integrations ([#102](https://github.com/uze-sh/uze/pull/102)) ([bc1ef00](https://github.com/uze-sh/uze/commit/bc1ef001786476677d113688f4a3ec3961d563cd))
- **workspace:** Tighten the sidebar's indents and space gaps ([#101](https://github.com/uze-sh/uze/pull/101)) ([417c597](https://github.com/uze-sh/uze/commit/417c5977fccb212c19c8077ea5fd952ea95f7866))

## [0.0.0-alpha.8](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.7...v0.0.0-alpha.8) - 2026-09-22

### Fixes

- **terminal:** End forward_events when the client's channel hangs up ([#96](https://github.com/uze-sh/uze/pull/96)) ([4241541](https://github.com/uze-sh/uze/commit/42415412f0db7d3a745fe38a0e24950de653aeec))
- **observability:** Record a prompt's length in its span, not the prompt ([#97](https://github.com/uze-sh/uze/pull/97)) ([ac2c822](https://github.com/uze-sh/uze/commit/ac2c822af0aa5366198b7c37f74db0b084b02d23))

### Refactor

- **workspace:** Rework the sidebar's space column ([#98](https://github.com/uze-sh/uze/pull/98)) ([cf2ca07](https://github.com/uze-sh/uze/commit/cf2ca076073bcfb8735dbe3a02f60b7a5b1676a5))

### CI

- Borrow a macOS runner for a session a person drives ([#95](https://github.com/uze-sh/uze/pull/95)) ([98214bb](https://github.com/uze-sh/uze/commit/98214bbe5beac8e41ffd5d37548ec6611905c327))

## [0.0.0-alpha.7](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.6...v0.0.0-alpha.7) - 2026-09-21

### Features

- **extensions:** Add the architect extension and the code surface's map ([#77](https://github.com/uze-sh/uze/pull/77)) ([d8dc084](https://github.com/uze-sh/uze/commit/d8dc084cf00d30804247f0d43a5f6213a2fe1dd1))
- **workspace:** Isolate one agent instead of choosing a kind of space ([#79](https://github.com/uze-sh/uze/pull/79)) [**breaking**] ([07aad6d](https://github.com/uze-sh/uze/commit/07aad6dcf6359604e226ef031a9b7215acabab78))
- Carry every record across a version, and give every agent its work's state ([#80](https://github.com/uze-sh/uze/pull/80)) [**breaking**] ([08e6468](https://github.com/uze-sh/uze/commit/08e6468bf1723c0185b3f99fd109cc1f8adff685))
- **observability:** Keep a journal nobody has to turn on ([#82](https://github.com/uze-sh/uze/pull/82)) ([61d4c56](https://github.com/uze-sh/uze/commit/61d4c56cae9d57ac8c789a7c4ea9cfd30e065897))
- **ui:** Read the strip's right end as three zones, not a row of chips ([#83](https://github.com/uze-sh/uze/pull/83)) ([f0e4902](https://github.com/uze-sh/uze/commit/f0e49025a38c315e2504756e6bddac509b5d967d))
- **architect:** Make a region legible, and remember where you left off ([#85](https://github.com/uze-sh/uze/pull/85)) ([e4c38e6](https://github.com/uze-sh/uze/commit/e4c38e6e6680cc0e10d9e85a827196d80c944e83))
- **code:** Viewport-bounded rendering, cached reads, and a single-row nav ([#84](https://github.com/uze-sh/uze/pull/84)) ([efb09b5](https://github.com/uze-sh/uze/commit/efb09b57dffcd035ac087e68eaad3d820ded6359))
- **architect:** Add uze agent artifacts check ([#89](https://github.com/uze-sh/uze/pull/89)) ([ce8fd8f](https://github.com/uze-sh/uze/commit/ce8fd8f9af26c81f266bf6dabef5b57f3eccc135))
- **workspace:** Name a request the way its own forge does ([#91](https://github.com/uze-sh/uze/pull/91)) ([d3ab490](https://github.com/uze-sh/uze/commit/d3ab490949131733c15db90b216e6cf7d10711aa))
- **plugins:** Report installed freshness against the marketplace mirror ([#88](https://github.com/uze-sh/uze/pull/88)) ([818737c](https://github.com/uze-sh/uze/commit/818737c9cb60980b35c6765336c8983ebf14234a))

### Fixes

- **workspace:** Recover from a task document this build cannot read ([#74](https://github.com/uze-sh/uze/pull/74)) ([aeab1d7](https://github.com/uze-sh/uze/commit/aeab1d720d773af5c3c1351724e7418afa760263))
- **terminal:** Never end a live server that can still serve the client ([#75](https://github.com/uze-sh/uze/pull/75)) ([3e1d25f](https://github.com/uze-sh/uze/commit/3e1d25f10f05f2d7dfe96496aa331fbe5f230b68))
- **ui:** Say configured or nothing on a harness card ([#76](https://github.com/uze-sh/uze/pull/76)) ([65ba209](https://github.com/uze-sh/uze/commit/65ba209220d84c375af0d2838cc0bc2c04915ea7))
- **workspace:** Close an agent's shell tabs with the agent tab ([#87](https://github.com/uze-sh/uze/pull/87)) ([bcd0ff4](https://github.com/uze-sh/uze/commit/bcd0ff46b048fd0261674b670e5208ebe1382b22))

### Refactor

- **ui:** Assemble chrome from one widget vocabulary ([#78](https://github.com/uze-sh/uze/pull/78)) ([cd8ab4b](https://github.com/uze-sh/uze/commit/cd8ab4b93629bbe08d31b67534263b21be8e3cda))
- **cli:** Move the context verbs under `uze agent` ([#90](https://github.com/uze-sh/uze/pull/90)) ([9cfd05d](https://github.com/uze-sh/uze/commit/9cfd05d3fc4abb312cce09180368ee563256a497))

### Documentation

- Give every document one home, and one source for the architecture ([#81](https://github.com/uze-sh/uze/pull/81)) ([5318a81](https://github.com/uze-sh/uze/commit/5318a8149cc3202362af1e9b1d8290a99bb8ecea))
- **openspec:** Archive seven delivered changes, fix the Lab's settle clock ([#86](https://github.com/uze-sh/uze/pull/86)) ([6074674](https://github.com/uze-sh/uze/commit/60746742d2722ca6096e969beaa9b84f1292ecda))
- **web:** Split the workspace pages, add Extensions, and re-record every demo ([#93](https://github.com/uze-sh/uze/pull/93)) ([e105d23](https://github.com/uze-sh/uze/commit/e105d23a13e1ef6a635eed61bf493865cb6c9eed))

### CI

- **deps:** Pin dtolnay/rust-toolchain to v1 ([#69](https://github.com/uze-sh/uze/pull/69)) ([690beac](https://github.com/uze-sh/uze/commit/690beac442c99e10e1018909c5c8803272f26004))

### Dependencies

- **deps:** Bump the cargo-dependencies group across 1 directory with 4 updates ([#73](https://github.com/uze-sh/uze/pull/73)) ([50ad05a](https://github.com/uze-sh/uze/commit/50ad05a79044e672f15ff0b2ba384ad8270267d4))

## [0.0.0-alpha.6](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.5...v0.0.0-alpha.6) - 2026-09-18

### Features

- **workspace:** Identify agents at launch and place them by the space's kind ([#67](https://github.com/uze-sh/uze/pull/67)) ([e3ebc12](https://github.com/uze-sh/uze/commit/e3ebc127c15e950467d1d5ee83011f230cb531db))

### Fixes

- **ui:** Keep what the operator chose across spaces, drawers and screens ([#71](https://github.com/uze-sh/uze/pull/71)) ([56a44cd](https://github.com/uze-sh/uze/commit/56a44cdbc5a60a71c5b37e675407ad60d9d7490d))

### Refactor

- **ui:** Open management as a modal over the workspace ([#66](https://github.com/uze-sh/uze/pull/66)) ([7f8ae03](https://github.com/uze-sh/uze/commit/7f8ae039bca78e91b044bde49d40fcc9db042ef0))

### Dependencies

- **deps:** Bump taiki-e/install-action from 2.87.8 to 2.87.12 ([#68](https://github.com/uze-sh/uze/pull/68)) ([701e60b](https://github.com/uze-sh/uze/commit/701e60b1fa4ef959df5ba80d8b3d9aae688a746e))

## [0.0.0-alpha.5](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.4...v0.0.0-alpha.5) - 2026-09-13

### Features

- Make every shortcut optional, configurable, and visible ([#48](https://github.com/uze-sh/uze/pull/48)) ([e0136c7](https://github.com/uze-sh/uze/commit/e0136c75f1fe77beb3bfd0d7261670e5d328cb4d))
- **ui:** One code surface for a checkout — its changes, its files, its history ([#51](https://github.com/uze-sh/uze/pull/51)) ([6ceeaf2](https://github.com/uze-sh/uze/commit/6ceeaf209b5fc04e546cf519d8cce3349e176170))
- Choose the glyph set apart from the palette ([#58](https://github.com/uze-sh/uze/pull/58)) ([5a69b27](https://github.com/uze-sh/uze/commit/5a69b27bcf6f83f5bd87671a7af0314daadcc7b2))
- **theme:** Carry dracula, catppuccin mocha and tokyo night ([#61](https://github.com/uze-sh/uze/pull/61)) ([4988067](https://github.com/uze-sh/uze/commit/49880670b96ea711b7cd1687f5d7602ed1d95072))
- Auto-update the installed binary and announce new releases ([#60](https://github.com/uze-sh/uze/pull/60)) ([7c758d7](https://github.com/uze-sh/uze/commit/7c758d7b74d0e016feb385d7000e542d2a7fbb8e))

### Fixes

- Say `delivering` once, and name the package job by its platform ([#47](https://github.com/uze-sh/uze/pull/47)) ([9d1786a](https://github.com/uze-sh/uze/commit/9d1786add509dd09de92b863b8f225631020ad95))
- **profiles:** Write only what each harness accepts, preview it first ([#59](https://github.com/uze-sh/uze/pull/59)) ([32b13ed](https://github.com/uze-sh/uze/commit/32b13edd677d323a330e03436a37c4a50c468e59))
- **worktree:** Never replay delivered work, one task per reused slot ([#62](https://github.com/uze-sh/uze/pull/62)) ([83b63c1](https://github.com/uze-sh/uze/commit/83b63c11805225dbdde964d4aeff726e8028fd4a))
- Fail closed on hooks, delivery, updates and the terminal runtime ([#63](https://github.com/uze-sh/uze/pull/63)) ([ba0448f](https://github.com/uze-sh/uze/commit/ba0448f09545834043cb536d22df2cd4fcdaa611))
- **ui:** Caption agents by harness id; keep forked children out of terminal tests ([#64](https://github.com/uze-sh/uze/pull/64)) ([ef6e703](https://github.com/uze-sh/uze/commit/ef6e703ef2f60eb29ce6c430033acd0f159927a6))

### Refactor

- **ui:** Act on a row from its drawer, not from a menu ([#57](https://github.com/uze-sh/uze/pull/57)) ([eb2c501](https://github.com/uze-sh/uze/commit/eb2c5012bb60db36a804f4fadc337b59be6a424c))

### Documentation

- Archive four delivered changes and record what they decided ([#49](https://github.com/uze-sh/uze/pull/49)) ([fde7fa7](https://github.com/uze-sh/uze/commit/fde7fa756e3102b0ffd2958c6bf4fb0e8d5087b5))

### Tests

- **conformance:** Follow the AGY 1.1.28 and codex 0.154.0 drifts ([#50](https://github.com/uze-sh/uze/pull/50)) ([37373a2](https://github.com/uze-sh/uze/commit/37373a2e7f95ad92589575ff236ab2953c838f9d))

### Dependencies

- **deps:** Bump taiki-e/install-action from 2.87.5 to 2.87.8 ([#52](https://github.com/uze-sh/uze/pull/52)) ([affec1b](https://github.com/uze-sh/uze/commit/affec1b61402cc0e6d8949a72f9d6c586f5d33cc))
- **deps:** Bump actions/download-artifact from 7.0.0 to 8.0.1 ([#53](https://github.com/uze-sh/uze/pull/53)) ([af37cd5](https://github.com/uze-sh/uze/commit/af37cd5046a1f20d2ab8897c983087dfb4d14fcb))
- **deps:** Bump actions/attest-build-provenance from 3.0.0 to 4.2.2 ([#54](https://github.com/uze-sh/uze/pull/54)) ([c7e9c43](https://github.com/uze-sh/uze/commit/c7e9c431f172c2c399290fd52082c282ce62f024))
- **deps:** Bump the cargo-dependencies group with 3 updates ([#55](https://github.com/uze-sh/uze/pull/55)) ([0b8707b](https://github.com/uze-sh/uze/commit/0b8707b26691f32de534dd74f65a1226de0886a4))
- **deps:** Bump noyalib from 0.0.39 to 0.0.41 ([#56](https://github.com/uze-sh/uze/pull/56)) ([d47fd35](https://github.com/uze-sh/uze/commit/d47fd355cd657fa6997fd4a0172217df3c21e02b))

## [0.0.0-alpha.4](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.3...v0.0.0-alpha.4) - 2026-09-08

### Features

- **ui:** One layout file for both modes, and the changes list scrolls and folds ([#39](https://github.com/uze-sh/uze/pull/39)) ([0761f70](https://github.com/uze-sh/uze/commit/0761f7044787b7e2694ef5f3c83b60728c7722d3))
- Hold the read paths to a budget, and trace every action to its end ([#40](https://github.com/uze-sh/uze/pull/40)) ([7fa6555](https://github.com/uze-sh/uze/commit/7fa6555b6ccd12dc4553df21ff996131014f16b7))
- Name the work an agent does, and make agents.yaml declarative both ways ([#43](https://github.com/uze-sh/uze/pull/43)) ([4c1d6fa](https://github.com/uze-sh/uze/commit/4c1d6fadddb2cf62a69ebdfcfb810d0b52ffcc3d))
- Ask for the work's name at the agent's first action, not its first commit ([#45](https://github.com/uze-sh/uze/pull/45)) ([9471449](https://github.com/uze-sh/uze/commit/94714491a6125c503b9cfe4b8fc19ba1596fbbf7))

### Fixes

- **ui:** Management keeps what it resolved, and resolves it at launch ([#36](https://github.com/uze-sh/uze/pull/36)) ([607610f](https://github.com/uze-sh/uze/commit/607610f2bc1611a383806c7cbbb8045d93c0af3f))
- Make uze hold on macOS, and prove it on a macOS runner ([#35](https://github.com/uze-sh/uze/pull/35)) ([3dacd42](https://github.com/uze-sh/uze/commit/3dacd423c7d71a06ba0e5774aa487a9705fe84b3))
- **claude:** Two threads projecting at once never pick the same temp name ([#42](https://github.com/uze-sh/uze/pull/42)) ([38a4080](https://github.com/uze-sh/uze/commit/38a408087775f350972998fe96dcdf46e9d87831))
- **workspace:** Read publication from the remote, not from UZE's own records ([#44](https://github.com/uze-sh/uze/pull/44)) ([be64456](https://github.com/uze-sh/uze/commit/be64456130fe48326ca0c631ed26c70e8a3a3fed))

### Performance

- Stop asking Git what cannot have changed, and fix what the change badge reports ([#41](https://github.com/uze-sh/uze/pull/41)) ([adf40d2](https://github.com/uze-sh/uze/commit/adf40d294dddea4041474f7e5164d4ed1245745f))

### Documentation

- Catch up to agents.yaml, correct the matrix, and make the marks visible ([#37](https://github.com/uze-sh/uze/pull/37)) ([2a0127d](https://github.com/uze-sh/uze/commit/2a0127db1e15e8dc1ce8274d8f328e034e0619a3))
- Say what ships today, and link where a reader can actually go ([#38](https://github.com/uze-sh/uze/pull/38)) ([b63d4d4](https://github.com/uze-sh/uze/commit/b63d4d476c7da9ebf078befd8773e4b1ccf78178))

## [0.0.0-alpha.3](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.2...v0.0.0-alpha.3) - 2026-09-07

### Features

- **journeys:** Perform a user's flow, then check the machine it left behind ([#29](https://github.com/uze-sh/uze/pull/29)) ([29363f8](https://github.com/uze-sh/uze/commit/29363f8bd6e9756e90be980f6e43413ce2eb6259))
- **marketplace:** A marketplace is a git repository, local or remote ([#28](https://github.com/uze-sh/uze/pull/28)) [**breaking**] ([db42e8c](https://github.com/uze-sh/uze/commit/db42e8cd8931cc9167fa4d48704701beaf02398e))
- **cli:** Ask, instead of acting on a decision nobody made ([#30](https://github.com/uze-sh/uze/pull/30)) ([494df79](https://github.com/uze-sh/uze/commit/494df792efde1824dbe0e79429461f6344e11b3e))
- **ui:** Say profiles is beta on the row that opens it ([#32](https://github.com/uze-sh/uze/pull/32)) ([e8e6e48](https://github.com/uze-sh/uze/commit/e8e6e48faf1f5acb940eed26d3fdb3aa25b23294))
- **workspace:** An agent that comes back comes back to its conversation ([#33](https://github.com/uze-sh/uze/pull/33)) ([f96159b](https://github.com/uze-sh/uze/commit/f96159b3bf0657e0486c7fe8c39a78516c81d34d))

### Fixes

- **workspace:** Put the caption's gold on the agent, not on the branch ([#27](https://github.com/uze-sh/uze/pull/27)) ([f16317e](https://github.com/uze-sh/uze/commit/f16317ed7a3a35008b061db82a171cfd24ae1531))
- **workspace:** A squash merge is a delivery, and an agent starts where the team is ([#31](https://github.com/uze-sh/uze/pull/31)) ([189db64](https://github.com/uze-sh/uze/commit/189db645e15008ea0d1561cdae55d63959e41ea4))

## [0.0.0-alpha.2](https://github.com/uze-sh/uze/compare/v0.0.0-alpha.1...v0.0.0-alpha.2) - 2026-09-06

### Features

- Hand the request to its agent, and let the sidebar scroll ([#20](https://github.com/uze-sh/uze/pull/20)) [**breaking**] ([6965b48](https://github.com/uze-sh/uze/commit/6965b48c425919387ce32a14a9c11a082afe7758))
- **theme:** Tokenize the UI behind one design vocabulary ([#21](https://github.com/uze-sh/uze/pull/21)) ([3474a01](https://github.com/uze-sh/uze/commit/3474a01d1ffb2c4e9eb1290897c6bc5a2dfdcfc9))
- Split what a project declares from what resolving it produced ([#23](https://github.com/uze-sh/uze/pull/23)) [**breaking**] ([4756844](https://github.com/uze-sh/uze/commit/4756844428ca216ea6a3cc36a65c14477b75a6a3))
- **release:** Write the notes, name the assets, own the toolchain ([#25](https://github.com/uze-sh/uze/pull/25)) [**breaking**] ([96d9528](https://github.com/uze-sh/uze/commit/96d9528b4c24cb08c1e8d23e9f7f2dbe2fef069c))

### Fixes

- **release:** Build the musl targets, and let a half-finished release finish ([#16](https://github.com/uze-sh/uze/pull/16)) ([ae3587a](https://github.com/uze-sh/uze/commit/ae3587aaebd5c56d4e5d3f5046c2377ed31b208a))
- **release:** Check out before downloading, not after ([#17](https://github.com/uze-sh/uze/pull/17)) ([266442f](https://github.com/uze-sh/uze/commit/266442fbe87dc79351514ba2adcf942308e0fdbd))
- Make the TUI's clickable chrome and the install surface behave ([#18](https://github.com/uze-sh/uze/pull/18)) ([015fbaa](https://github.com/uze-sh/uze/commit/015fbaa0dc71d54b2827d85dc663a5096c161883))
- **runtime:** Give a projection the lifetime of the project it serves ([#22](https://github.com/uze-sh/uze/pull/22)) ([8ff4b17](https://github.com/uze-sh/uze/commit/8ff4b178984c0f29af9a452f77c303ff44e6c072))
- **workspace:** Two bugs in the workspace/management round trip ([#24](https://github.com/uze-sh/uze/pull/24)) ([00149a0](https://github.com/uze-sh/uze/commit/00149a05d6d7a5282758772fbb5eb33f3a05ed48))

## [0.0.0-alpha.1](https://github.com/uze-sh/uze/releases/tag/v0.0.0-alpha.1) - 2026-09-05

### Features

- Add Rust project composition CLI ([502554c](https://github.com/uze-sh/uze/commit/502554c1344895797aa25cf7a1be46fb3c0d29a0))
- Add OpenCode peer integration conformance ([89e3256](https://github.com/uze-sh/uze/commit/89e3256a1126a8101799138eeec4e01187a9b620))
- Compose stored environments through integrations ([26b66c3](https://github.com/uze-sh/uze/commit/26b66c3a8da86483249863ce81ef015b470a0275))
- Compose project and store environments ([6fed786](https://github.com/uze-sh/uze/commit/6fed786ab2deb4ef2043363e839806ba2c1aecf4))
- Enable transparent harness attachment for Claude Code and Codex ([a09f0cc](https://github.com/uze-sh/uze/commit/a09f0cc46bdcf560eb00abcf6a72329828a54ba8))
- Close Agent Skills behavioral E2E for Claude Code and Codex ([f6b5a79](https://github.com/uze-sh/uze/commit/f6b5a79d18624818a178214679fad228537b9274))
- Enable MCP as UZE's second capability ([4330325](https://github.com/uze-sh/uze/commit/4330325b62073604b65be64a1f6c6b824ebfd9bf))
- Add package-centric UZE application lifecycle ([e2c29b5](https://github.com/uze-sh/uze/commit/e2c29b5f267ad56b8126a6fc5800553c3de15902))
- Add package-centric terminal UI ([dea652b](https://github.com/uze-sh/uze/commit/dea652b571564db16348ef78d9123eff2ceb788c))
- **gemini:** Add an experimental fourth harness to test the extracted core ([ee4c4a6](https://github.com/uze-sh/uze/commit/ee4c4a6a50407df91e216d440b604d7c86d43c13))
- **acquisition:** Add package provenance, git sources and a consent boundary ([e38b0d0](https://github.com/uze-sh/uze/commit/e38b0d07829e069da08d120e9dcefdd02401a16a))
- Refine package-centric terminal interface ([a329d30](https://github.com/uze-sh/uze/commit/a329d30db518deb27588a6c4395312776a4c69f0))
- **setup:** Provision harnesses through integration routes ([8f1e4f8](https://github.com/uze-sh/uze/commit/8f1e4f81633c59ec94ad5851ba4598154fe9c677))
- **setup:** Stream official installer progress ([9fd79bc](https://github.com/uze-sh/uze/commit/9fd79bc7031e2b05d2a3924ed0247e7990a407e0))
- **playground:** Deploy portable test plugin to WSL lab ([2058196](https://github.com/uze-sh/uze/commit/20581962f526fded178d2fe665876b57e4a70c10))
- **instructions:** Reconcile portable AGENTS.md across all four harnesses ([3eabb84](https://github.com/uze-sh/uze/commit/3eabb84eeceb1bf5f4fc8f34689e0b4cc3b7747f))
- **context:** Add portable project context reconciliation ([3b45217](https://github.com/uze-sh/uze/commit/3b45217c162fd56e75255b926be1bafee375cc0e))
- **context:** Add portable uze skill and project status ([d4dc682](https://github.com/uze-sh/uze/commit/d4dc682f1686c75f4ea336851f3add5272b7fd46))
- **exposure:** Short naming, legacy receipt reuse and collision handling ([3d7ff98](https://github.com/uze-sh/uze/commit/3d7ff98f36ed0f18c1a77d20f4cfb8ca961f0866))
- **application:** Seed builtin official uze skill globally ([2a0422d](https://github.com/uze-sh/uze/commit/2a0422d526e34c59d86d64a351dfc2e8ef3dfeee))
- **marketplace:** Official marketplace contract + generic default-plugin bootstrap ([a1922d8](https://github.com/uze-sh/uze/commit/a1922d86c5238ba221786724506a20bf96b78535))
- **tui:** Rebuild TUI as sidebar-navigated product surface, wire update_plugin ([2af8b0b](https://github.com/uze-sh/uze/commit/2af8b0b4dca7eb6d8fd0cb4cbade74daa0c6d986))
- **tui:** Harness compatibility table, drop redundant hints, version in footer ([a0c0163](https://github.com/uze-sh/uze/commit/a0c0163553548f0026d14fcfa142e86a5cdd1544))
- **runtime:** Add experimental PATH shim for Claude runtime context projection ([79027ba](https://github.com/uze-sh/uze/commit/79027baed8c1374dce6f755fb8b39a819bc53d9b))
- **runtime:** Automate PATH integration for the harness shim ([12c72ca](https://github.com/uze-sh/uze/commit/12c72ca72de298a4845d82dd4c69213fa881ae04))
- **projection:** Establish native-first plugin delivery ([5ffc135](https://github.com/uze-sh/uze/commit/5ffc135bfda73dca92a95680742cd439fff1d31c))
- **migration:** Safe decomposed to native migration for exact coverage ([ac8fe03](https://github.com/uze-sh/uze/commit/ac8fe03d50d3958db306442f8ff7332ca66869e1))
- **marketplace:** Add marketplace registry and plugin install via name@marketplace ([7ae67fb](https://github.com/uze-sh/uze/commit/7ae67fbce266c664188dd88fa5886fc0b18f767d))
- Implement Project Agent Environment with agents.lock ([9e55f2f](https://github.com/uze-sh/uze/commit/9e55f2f573f8d029eb1aa9e4405ca0efd9a6ffa1))
- Improve CLI help with colors and shorter descriptions ([bf0154e](https://github.com/uze-sh/uze/commit/bf0154e7019714be2bec86c5bbee116423921b90))
- Reorganize CLI commands by category and improve help ([c6081ea](https://github.com/uze-sh/uze/commit/c6081ead4b75e846cdabcb2e039d43828ce5012e))
- Reorganize CLI commands, add colored help, and progress feedback ([61e3ee0](https://github.com/uze-sh/uze/commit/61e3ee0c1c7e15e7a7fef728470304457c6e2e16))
- **performance:** Cache harness detection to make CLI ops millisecond-fast ([45357ed](https://github.com/uze-sh/uze/commit/45357ed90e97ba2b8d88e114869be0746d7592f6))
- **ui:** Support multiple marketplaces in browse, install, and add flows ([fdc5012](https://github.com/uze-sh/uze/commit/fdc50120b2a695871a63737010f43762a2e6ef93))
- **ui:** Rebuild TUI to match imported design; fix harness provisioning bugs ([6bd9147](https://github.com/uze-sh/uze/commit/6bd9147e98e635b68e3a0d8c99c7594b210e2f5f))
- **ui:** Harness status glossary and friendlier status display ([b52c4d0](https://github.com/uze-sh/uze/commit/b52c4d01123eb2eae01f7cd84f827198843728a6))
- **cli:** Redesign command grammar around explicit Project/Machine boundary ([435bdc0](https://github.com/uze-sh/uze/commit/435bdc01f95cdeb82b375138faa48b7c60845f38))
- **claude:** Add Generated Native Package projection tier; generalize runtime-shim boundary ([eb95c8c](https://github.com/uze-sh/uze/commit/eb95c8c0abccacdf25af064a9cee1641bf162066))
- **integrations:** Extend Generated Native Package to Codex/Gemini; add Integration Conformance Test Suite ([254a6ae](https://github.com/uze-sh/uze/commit/254a6ae49f29632af473950f0aa7985aff60bced))
- **application:** Rename marketplace root manifest to agents.json [**breaking**] ([e459bae](https://github.com/uze-sh/uze/commit/e459bae3657371e33ebdd52ddd4c6bef6fa7f549))
- **ui:** Workspace-aware Overview with semantic health states ([57ddd2e](https://github.com/uze-sh/uze/commit/57ddd2e6741b601ffc1ecab039862563aa459289))
- **capabilities:** Add Command as a first-class capability ([c3e288e](https://github.com/uze-sh/uze/commit/c3e288eea8d369b3b21a7fb07e7a3e2376dd29ac))
- **capabilities:** Expose stable namespaced invocation labels ([841d683](https://github.com/uze-sh/uze/commit/841d6837b1c68ada8fc41ef52daf5ff8f9ba5502))
- **integrations:** Make Antigravity CLI the Google-family v0 harness ([d17b565](https://github.com/uze-sh/uze/commit/d17b565b37dbe23ddd716b08c6cf052e844d79c3))
- **capabilities:** Replace canonical Command with Skill + invocation policy ([6eceb2e](https://github.com/uze-sh/uze/commit/6eceb2e627089621ebc7751e1b045475233254a2))
- **conformance:** Python Real-Harness + Synthetic World lab, vertical per harness ([3ce45ef](https://github.com/uze-sh/uze/commit/3ce45ef3a80d595832fb220830c2a18d2895f2de))
- **conformance:** Add opencode vertical to the Python lab ([df2b0d1](https://github.com/uze-sh/uze/commit/df2b0d1bd60be4926e50fb589c54ef448aac2f01))
- **conformance:** Lab-watch becomes a live follower of the newest TUI recording ([03ac435](https://github.com/uze-sh/uze/commit/03ac435f58d3bd1304c3505c2d114a605300b6b3))
- **conformance:** Add isolated marketplace fixture ([3924872](https://github.com/uze-sh/uze/commit/39248727b0c587a44269aeb0a052691995f80c26))
- **opencode:** Migrate integration to v2 ([071cfc0](https://github.com/uze-sh/uze/commit/071cfc020e6700f468546a13ef947ce8d37b04b2))
- **opencode:** Promote MCP to native via opencode mcp add CLI ([4a5e169](https://github.com/uze-sh/uze/commit/4a5e169ab39941aa222d10b20372993d3dd6e5a6))
- **help:** Improve CLI header formatting ([3f7e00b](https://github.com/uze-sh/uze/commit/3f7e00bd3140e9c21ea3156a0b8f66dc5bab1ede))
- **agents:** Add native harness projections ([e9abe5f](https://github.com/uze-sh/uze/commit/e9abe5f35784e10aa6088a15094a6bbc64e0f40e))
- **hooks:** Add canonical hook model and discovery ([78795de](https://github.com/uze-sh/uze/commit/78795deda829cf9be7b8a643ee107bee2502dda8))
- **hooks:** Deliver portable hooks across all four harnesses ([a8a6eec](https://github.com/uze-sh/uze/commit/a8a6eec7da8bc688e25aa3538df9343fc65a4496))
- **install:** Add official Linux install script ([3c73d78](https://github.com/uze-sh/uze/commit/3c73d786c1e522c585316545a8e8c0d8718b7570))
- **hooks:** Align projections with real harness contracts and lab evidence ([2cb8c8b](https://github.com/uze-sh/uze/commit/2cb8c8b999a5be9f401925dd1580097e89d5c171))
- **conformance:** Gate evidence integrity and agent exploration modes ([544265c](https://github.com/uze-sh/uze/commit/544265c5ed94a5c3c700db88f5642435398b45f8))
- **web:** Add Fumadocs documentation site ([9695781](https://github.com/uze-sh/uze/commit/96957818907840e2d0fd17bbb3aff2a6acb420f6))
- Unify harness display names across CLI, TUI, and docs ([e27c384](https://github.com/uze-sh/uze/commit/e27c38406ec4ee925038fbfabefc8a5bdfba9294))
- Redesign docs site UI/UX, add plugin-authoring guide, fix Antigravity invocation prefix ([30ed520](https://github.com/uze-sh/uze/commit/30ed520d35d8605508b8760242654e7175800ccc))
- **maintenance:** Reconcile safe environment state ([5acbf5f](https://github.com/uze-sh/uze/commit/5acbf5fae4a86fa3e733a713d2fbcaebe9c6d080))
- **maintenance:** Reconcile orphaned receipts left by package renames ([9499ced](https://github.com/uze-sh/uze/commit/9499ced79f8af0a1c73080fd004fe778499641a0))
- **tui:** Unify workspace and harness setup ([ec2648f](https://github.com/uze-sh/uze/commit/ec2648f0d450e2344a130169e8ca1d88abfd3855))
- **profiles:** Add Profiles/Preferences vertical slice ([d69a4bd](https://github.com/uze-sh/uze/commit/d69a4bd843d1199b875c81816f9e4ed31aab9975))
- **tui:** Add persistent terminal workspace ([0978e7b](https://github.com/uze-sh/uze/commit/0978e7bc6c791f161bb7951b96c50391f6813742))
- **tui:** Add agent-launching tabs and split the TUI into per-mode modules ([21576f1](https://github.com/uze-sh/uze/commit/21576f10352f5f92c1e16bba0b45b10ce111d972))
- **tui:** Group workspace tabs into persistent, agent-aware Spaces ([d4de376](https://github.com/uze-sh/uze/commit/d4de376ab85b75da5090210544c56ea8aa01e8d2))
- **tui:** Add contextual git diff overlay ([91e7da6](https://github.com/uze-sh/uze/commit/91e7da62ac9536358d1c2d3e654bcd80579859e1))
- **tui:** Refine git worktree changes navigator ([3104382](https://github.com/uze-sh/uze/commit/3104382f69e12bca6670a99c4282ac629f019f05))
- **tui:** Polish the workspace toggle, tab strip, and git changes overlay ([710f461](https://github.com/uze-sh/uze/commit/710f46114f334135d1d63c7e54e58250d1b6d2c6))
- **terminal:** Report xterm mouse-tracking mode on pane snapshots/damage ([023106b](https://github.com/uze-sh/uze/commit/023106b7d2141c5f69160fb99102959729a05ce3))
- **tui:** Surface per-harness agent support and bracketed paste ([48d6f6e](https://github.com/uze-sh/uze/commit/48d6f6e9c1048af1c47cb4982984283f086d70c4))
- **tui:** Animate in-flight agents and make the context menu a real menu ([f3417cd](https://github.com/uze-sh/uze/commit/f3417cd7c1a9d7a6dbe35ad297796809763a84e4))
- **skill:** Add the /uze:worktree concurrent-worktree coordinator ([6e81603](https://github.com/uze-sh/uze/commit/6e8160329d28da1f1ca37b6484af699e541b4119))
- **tui:** Add extensions and improve agent support ([5f98f64](https://github.com/uze-sh/uze/commit/5f98f6423988141c9eaae3e010a183912c88043c))
- **manager:** Refine catalog and detail panels ([10a74c2](https://github.com/uze-sh/uze/commit/10a74c217fd2357fb13e44942dbaad2215a2a82e))
- **tui:** Record and browse agent prompt history ([a7f9914](https://github.com/uze-sh/uze/commit/a7f99148a35d1f4d4c4bb4c93c1272c09afb5b76))
- **worktree:** Isolate concurrent agents at launch and project the policy [**breaking**] ([144e98d](https://github.com/uze-sh/uze/commit/144e98d982df9bab784c7169c0ed576036324687))
- **tui:** Apply the updates uze can settle on its own when it opens ([6380b42](https://github.com/uze-sh/uze/commit/6380b425f17a8234d4cc16771e261838979ec802))
- **tui:** Mark which isolated checkout an agent tab runs in ([948aa7a](https://github.com/uze-sh/uze/commit/948aa7a6de7c2d2746b09db61e7689d279c56f99))
- **hooks:** Make the portable tool vocabulary carry its fields ([d19eb87](https://github.com/uze-sh/uze/commit/d19eb8775fb8c0eb077a6600732902c6d0a1176e))
- **hooks:** Handlers read the context from the environment, answer with an exit code [**breaking**] ([a154155](https://github.com/uze-sh/uze/commit/a15415555045570b73963d08bc0c9094361c211c))
- **hooks:** Compile the hook into a wrapper the harness runs directly ([ff727d2](https://github.com/uze-sh/uze/commit/ff727d24687ffc7cde57b6a8615d0af63a946f66))
- **hooks:** The OpenCode plugin becomes the wrapper ([8a141a3](https://github.com/uze-sh/uze/commit/8a141a35878fb586fe084685633265892865ac8e))
- **hooks:** Report which route delivered a hook, and what it needs ([87f3379](https://github.com/uze-sh/uze/commit/87f337926deb79e2c1394b25b79071c4da228600))
- **conformance:** Serve Antigravity's feature-flag plane in the synthetic world ([cbafa36](https://github.com/uze-sh/uze/commit/cbafa36626f8748eb0ec65a375b6afd7421305c4))
- **conformance:** Serve Antigravity's signed-in plane in the synthetic world ([2dfc669](https://github.com/uze-sh/uze/commit/2dfc6698577338bd3020d64d91e232312197e404))
- **git:** Take the repository write lock in write ([c5603b8](https://github.com/uze-sh/uze/commit/c5603b832f4c52f98d6456bb6ccd31f86e61a298))
- **core:** Add the task model and retire linked-worktree discovery ([b89f021](https://github.com/uze-sh/uze/commit/b89f02144ef32fe2153b14c082952fed50f77cec))
- **core:** Reusable checkout slots with adoption and safe pruning ([6625693](https://github.com/uze-sh/uze/commit/662569333545ef168282e202287efa3839e30643))
- Every agent starts in a slot of its own; the seat rule is removed [**breaking**] ([002fdc2](https://github.com/uze-sh/uze/commit/002fdc21ce5bc48f4790329b323b3a38e262f28c))
- **core:** Readiness and delivery of a task's work ([f49ea2b](https://github.com/uze-sh/uze/commit/f49ea2b9a55ed0034660dd6776389fe45ef56224))
- **tui:** Tasks are evaluated when a pane goes quiet and delivered with one action ([7151aac](https://github.com/uze-sh/uze/commit/7151aac12cce9bd1a9e3d8711b3d5bfeea400a17))
- **worktree:** Project the slot model, rewrite the Skill, and prove the engine end to end ([e7494cb](https://github.com/uze-sh/uze/commit/e7494cbb378cce2c22768b28fa28f936f9b0d107))
- **terminal:** One server per user, spaces born from a root, focus per client [**breaking**] ([b61b636](https://github.com/uze-sh/uze/commit/b61b636f7cb939581f17a8bd43cd734d9bde9665))
- **worktree:** A slot belongs to its repository, and returns to the pool ([fc490fd](https://github.com/uze-sh/uze/commit/fc490fd1f388b90e3d4a70f5a4845abd45cd050c))
- **tui:** The new-space prompt chooses a root from the directories that exist ([54f0477](https://github.com/uze-sh/uze/commit/54f04775d12d031b4408cb7fdbaa2b6ae14f4f61))
- **tui:** The open root picker has the sidebar to itself ([27fe921](https://github.com/uze-sh/uze/commit/27fe9218c41502b9fd1ccff4d881fac7b3228b1b))
- **terminal:** A tab belongs with the agent it was born from [**breaking**] ([6376e9d](https://github.com/uze-sh/uze/commit/6376e9dcc37dff4137d5962c1dad1845b8068380))
- **tui:** Status marks read by color, and say what they mean ([bfdbd6f](https://github.com/uze-sh/uze/commit/bfdbd6f9c3af674151eedeec7a8e3092bf4f11e3))
- **conformance:** Add isolation contract proving worktree scoping in a real harness ([40db70f](https://github.com/uze-sh/uze/commit/40db70f2046cffcb768879115b972b35c5ad0ef9))
- **terminal:** Drag-to-reorder tabs within a space ([8b0baaa](https://github.com/uze-sh/uze/commit/8b0baaa9ac62610e535466c6cf10c41456135f36))
- **tui:** An agent outside any slot wears a glyph, its branch and an agent label ([0db64d8](https://github.com/uze-sh/uze/commit/0db64d80330996cbc4c9452c82c0bdd3b3208969))
- **tui:** An agent in the operator's tree shows what a pull and a push would move ([f8946b3](https://github.com/uze-sh/uze/commit/f8946b3039a7a40b7ad1fe5ee19c6a0189377ec4))
- **tui:** A space header flips between its name and its root ([49bc63b](https://github.com/uze-sh/uze/commit/49bc63b808bce922d77bdb6cbfdc9599c11b4e09))
- **tui:** The overview lists recent prompts as a table grouped by age ([611f522](https://github.com/uze-sh/uze/commit/611f5226978f0dad528d6fcda0259dbac6c84551))
- **tui:** The Git extension keeps a commit timeline in the sidebar ([71472f5](https://github.com/uze-sh/uze/commit/71472f5542c5523d8349ecfe32678351f0f15b75))
- **web:** Rebuild the landing page around a recording of the real TUI ([06119f1](https://github.com/uze-sh/uze/commit/06119f180311e2a24fbd1fa327b4e44282b8275c))
- **worktree:** A task whose checkout was removed is put back on its branch ([2dadf7b](https://github.com/uze-sh/uze/commit/2dadf7b8b18bd0bbf50a39d92518b1f20b59a3ed))
- **web:** Show the workspace running two harnesses at once, on the site and in the README ([2464ca1](https://github.com/uze-sh/uze/commit/2464ca1256fea2cec5f947ca1c1f49b3df6800fd))
- **terminal:** "+ new" opens a space over a directory another already holds ([b2ae681](https://github.com/uze-sh/uze/commit/b2ae681657d5ac24aebd132e8d797d1a068af846))
- **web:** The browser tab carries the tagline, not just the name ([a11d05a](https://github.com/uze-sh/uze/commit/a11d05aa1cc6019681287bb02712082d326767da))

### Fixes

- Consolidate package lifecycle safety ([72c2eae](https://github.com/uze-sh/uze/commit/72c2eae65dcf31075ff32639b3cbdd25b18e309b))
- Make routed conformance gateway ready and identifiable ([72ea7d4](https://github.com/uze-sh/uze/commit/72ea7d4182778b24fe60fc1283ab052b00261c2d))
- Point tooling paths at e2e/ and add OpenCode routed-gateway smoke ([ffe6104](https://github.com/uze-sh/uze/commit/ffe6104e68ad3b245b294d0958108083431a8121))
- **dx:** Prepare detected harnesses during plugin add ([e062005](https://github.com/uze-sh/uze/commit/e062005900515a00e2ea9a9991754f583faecffa))
- **integrations:** Repair broken test build and opencode provisioning gambiarra ([675efa0](https://github.com/uze-sh/uze/commit/675efa0700f8b18e082b2efa29ea1db37014443a))
- Consolidate shared skill naming and polish the TUI ([b3a730a](https://github.com/uze-sh/uze/commit/b3a730a8cbec68dbb5d00932b7316d20a3bfd742))
- **tests:** Make harness detection deterministic for CI ([9d96e51](https://github.com/uze-sh/uze/commit/9d96e51690e59c04ede91ee48dde0c9e7364ba70))
- **tui:** Compact remove confirmation and protect official marketplace plugins ([79b44c3](https://github.com/uze-sh/uze/commit/79b44c35ef5609a529b121b6f26ffaea98c7cbd0))
- **integrations:** Compute exact native package coverage for Codex and Gemini ([f08da26](https://github.com/uze-sh/uze/commit/f08da26110d56903e3eec69b856e4bbb61db44b7))
- Marketplace add is idempotent; complete the Project Agent Environment ([12252e1](https://github.com/uze-sh/uze/commit/12252e1f7355fc668aacb04f1514f35f99db20f9))
- **integrations:** Reject unsafe manifest paths via shared predicate; remove dead foreign importer; fix CI test isolation ([1769519](https://github.com/uze-sh/uze/commit/17695196902bcdd5e0c7b9526b7b31dcdb9f4c81))
- **codex:** Use the update subcommand, not a nonexistent --upgrade flag; fix e2e Dockerfile build path ([c3350a7](https://github.com/uze-sh/uze/commit/c3350a7f76cad6e0b2bcbfe0faeadfe5e45a3072))
- **application:** Republish derived views before attaching default plugins ([4e766f7](https://github.com/uze-sh/uze/commit/4e766f702ab0651f991ddf04b1fc3f3998bf91ac))
- **ui:** Keep the titlebar health-only and make it open the Doctor page ([edb4738](https://github.com/uze-sh/uze/commit/edb47384dadfd5fdb0f663f1030ad71fac2835b5))
- **cli:** Capture vendor CLI output and own the install report ([ece9556](https://github.com/uze-sh/uze/commit/ece95567278c3ea8650ed532268b48b5f4f2f0bd))
- **integrations:** Declare native package delivery as the primary route ([7715137](https://github.com/uze-sh/uze/commit/7715137f642da907ebc20969ea693b00f1e1e9de))
- **application:** Migrate legacy skill names to stable labels ([c7db9d3](https://github.com/uze-sh/uze/commit/c7db9d328142ed9f04213eedd25c8796fb78e6b4))
- **integrations:** Reject unsafe CLI tokens in package and MCP names ([70ceb32](https://github.com/uze-sh/uze/commit/70ceb3258b54b6697cde25fa42d74e19c628f076))
- **opencode:** Target the V1 channel for provisioning and delivery ([12ac1bc](https://github.com/uze-sh/uze/commit/12ac1bc4a94e0b9e03f20cc46252d9d20983350a))
- **projection:** Shared-root superset keeps both vendors' invocation policy ([145e626](https://github.com/uze-sh/uze/commit/145e6269d2c961c900326f4b4f362c5d2473618c))
- **integrations:** Make plugin install idempotent for owned antigravity native package ([4a2eca3](https://github.com/uze-sh/uze/commit/4a2eca3695c6ef180295a1a0f2e072d12b283c24))
- **cli:** Spinner ghost log duplication on plugin/marketplace install ([84dfc42](https://github.com/uze-sh/uze/commit/84dfc42eaf308777dd139fa26784f74e377dfaa1))
- **make:** Auto-detect the last lab run for lab-watch instead of defaulting to antigravity ([74d69d6](https://github.com/uze-sh/uze/commit/74d69d6f81be0d59db033b819894ce4f33328be4))
- **conformance:** Strip terminal mouse/focus reporting from lab-watch output ([dab1b80](https://github.com/uze-sh/uze/commit/dab1b80a25102881dc4a73d53020fe669afa459c))
- **conformance:** Tolerate latest antigravity request order ([9e8da4b](https://github.com/uze-sh/uze/commit/9e8da4bde8b6b520219089aab6b924af28558edd))
- **opencode:** Preserve qualified skill labels ([1a466d7](https://github.com/uze-sh/uze/commit/1a466d700f5fa9ffab75cbf143e0dcc3b175f3f8))
- **antigravity:** Preserve model-only skill policy ([a0d5430](https://github.com/uze-sh/uze/commit/a0d5430d23a3bd3bbadc33fba28b816486402e1e))
- **tests:** Make MCP fixture coverage-robust for opencode native ([ed300b3](https://github.com/uze-sh/uze/commit/ed300b30ab93a90a4380b906b86aa226effe91d5))
- **lab:** Stop clobbering the scripted tool with a Bash default ([fd83c33](https://github.com/uze-sh/uze/commit/fd83c3300626e516a8acde6fba2b5a8f2dec9184))
- Ignore Playwright MCP debug output ([44ce09a](https://github.com/uze-sh/uze/commit/44ce09a416ab44167f4be5fab8a2365a84ce64fe))
- **setup:** Create default harness shims ([3908e0a](https://github.com/uze-sh/uze/commit/3908e0a5833e8f1f83aa2854a8eb453b8c42a947))
- **antigravity:** Stop mangling generated-plugin paths for real agy ([a322aba](https://github.com/uze-sh/uze/commit/a322abaec39baf7f7e1b3c10c6bf61d5b743676d))
- **ci:** Reuse collected coverage data ([dcac21c](https://github.com/uze-sh/uze/commit/dcac21cb60f71cd304241d81d8b1665970d8a404))
- **conformance:** Adapt AGY confirmation deadlock ([8ec794c](https://github.com/uze-sh/uze/commit/8ec794cca301f19e98736498399e8216a9294664))
- **workspace:** Inherit cwd for new agents ([a915fef](https://github.com/uze-sh/uze/commit/a915fefa360bffd7c64f6efab713be1746d26a73))
- **codex:** Map auto profiles to no approvals ([7eb563b](https://github.com/uze-sh/uze/commit/7eb563bbc471a18035e88c5ef245ba8f972f2689))
- **core:** Sweep /proc for hook-handler stragglers sharing a killed PGID ([642ac8e](https://github.com/uze-sh/uze/commit/642ac8e9a0fb7286650139a09ca489459f638ba3))
- **runtime:** Harden child process execution ([59be367](https://github.com/uze-sh/uze/commit/59be367642b7282fc288f3a4ea657ca516ca8698))
- **tui:** Scroll alternate-screen agents without mouse tracking ([660ac8a](https://github.com/uze-sh/uze/commit/660ac8abbad178440eee6409e085c2bc6bc22b82))
- **terminal:** Preserve scrollback in embedded panes ([5f20e3f](https://github.com/uze-sh/uze/commit/5f20e3f24401951c855dd5d4c7790a8ebb9dc2bc))
- **subprocess:** Kill process groups through kill(2), not /bin/kill ([aa01c57](https://github.com/uze-sh/uze/commit/aa01c57f3c2939871955a776846ba90323ad88c2))
- **tui:** Stop the user's own typing from re-arming the agent spinner ([1d1fb86](https://github.com/uze-sh/uze/commit/1d1fb8610626cd824e2fe606f1f531426d3c47d7))
- **tui:** Scope the git changes view to the tab's own checkout ([34755e8](https://github.com/uze-sh/uze/commit/34755e8a0f93e9cb631a6bf5f186111c25d57877))
- **tui:** Read an agent tab's state from what its pane actually paints ([441bbf9](https://github.com/uze-sh/uze/commit/441bbf9caff2b910739fd25d5c9eed8271255cdd))
- **core:** Close the worktree policy vocabulary and say what replaced the key ([dd66614](https://github.com/uze-sh/uze/commit/dd6661469233a77f247cad2950b2d7cbf0663b54))
- **codex:** Mirror the generated envelope as real bytes, not Store symlinks ([fa0ca86](https://github.com/uze-sh/uze/commit/fa0ca8648d8af1893d40aa22a83ececdac23707b))
- **antigravity:** Put the generated hooks.json entries at the document root ([440a69d](https://github.com/uze-sh/uze/commit/440a69d809a388026bca2f6afeb3baef308840e0))
- **hooks:** A matcher names every tool its alias binds ([43f0159](https://github.com/uze-sh/uze/commit/43f01598fb8e3fd506f6cfb539417c7c51ca13ba))
- **hooks:** The fallback route's default reason names no packager ([80426c6](https://github.com/uze-sh/uze/commit/80426c6a0cd54f08cb1f0b73749fbb3e148bc1b5))
- **conformance:** Identity does not survive a capture inside a string ([558fb1b](https://github.com/uze-sh/uze/commit/558fb1bf179c9c72feaa255f727d2dd59cf72e74))
- **hooks:** Emit Antigravity's Stop entry in the flat shape its parser accepts ([133e65b](https://github.com/uze-sh/uze/commit/133e65b8b2c91a6bcbf73708dd85cb0f852b3f78))
- **conformance:** Read what the harness sent, and what it rendered ([fd297aa](https://github.com/uze-sh/uze/commit/fd297aac96a99c31df2b2c061ceebeebf669727d))
- **antigravity:** Deliver hooks where the harness actually reads them ([9b71675](https://github.com/uze-sh/uze/commit/9b716752f64b5d0aca9806f74e000edc25954dcf))
- **tui:** Sidebar agent labels, spacing, and space/agent hierarchy ([e7176cd](https://github.com/uze-sh/uze/commit/e7176cd6a32c197737ab90f06b64b8560ac451d3))
- **tui:** An agent carries one name in the sidebar and in the strip ([6146f8a](https://github.com/uze-sh/uze/commit/6146f8a5445427d29cc5722aaf04f3b2eff9417d))
- **tui:** The task status tells the truth, and only where it has one ([2118582](https://github.com/uze-sh/uze/commit/211858217c0f7f0519bc6eb95b47bc7733941234))
- **tui:** A slot's row belongs to the agent sitting in it now ([22ebb37](https://github.com/uze-sh/uze/commit/22ebb3737d833b40422be344c968a0bb2adde346))
- **core:** A delivered task still in its slot is read again ([7a492dd](https://github.com/uze-sh/uze/commit/7a492dd020aff4139acaa50805c7584840d43a08))
- **core:** A task that ended in its slot is still read while it sits there ([f7919bc](https://github.com/uze-sh/uze/commit/f7919bcd9143c8a47989a4429554a3ab5af3f9f7))
- **tui:** A picked directory opens its project, not a slot inside it ([0f65cf1](https://github.com/uze-sh/uze/commit/0f65cf1989a089c6db0d9830fee29dd973358671))
- **worktree:** A delivered agent still writing keeps its slot ([5ce405a](https://github.com/uze-sh/uze/commit/5ce405a17e90196a0b61208aebe11ec540508ba8))
- **tui:** A delivery's outcome lands next to its own trigger ([de6ac07](https://github.com/uze-sh/uze/commit/de6ac07636b6ed89de934df96605298ae3b905a8))
- **tui:** An agent outside any slot says so by its branch's hue, not a mark ([49fefc2](https://github.com/uze-sh/uze/commit/49fefc2e0a2e4d9de581824913718098ce280bb4))
- **tui:** The sidebar keeps what it resolved across a Ctrl+O round trip ([284676c](https://github.com/uze-sh/uze/commit/284676c7209123e3fde90cbc88402d33e0c48b12))
- **setup:** A harness that was not provisioned fails setup instead of reading as ready ([2fead6c](https://github.com/uze-sh/uze/commit/2fead6c960a79a14f26dda111272382d67809ecf))
- **conformance:** Assert the Antigravity API-key hook path now that 1.1.25 runs it ([eadeeff](https://github.com/uze-sh/uze/commit/eadeeff6a6bd9bd7a6f0675e534c970131058437))
- **tui:** The status catalog opens from the task mark alone ([27d9517](https://github.com/uze-sh/uze/commit/27d95175695970e6fa811c5c3d31e6656e97c130))
- **tui:** The root picker's prompt stands where the first space's header stood ([10623f4](https://github.com/uze-sh/uze/commit/10623f48e61b1de487363fae0667669f8d838de6))
- **tui:** The plugins drawer fetches the detail of a row nobody navigated to ([255b10f](https://github.com/uze-sh/uze/commit/255b10f8e624b5d4129848471344dcef4895d2f6))
- **tui:** Side panels meet the frame's right edge, and Profiles keeps the shared inset ([48bc9a4](https://github.com/uze-sh/uze/commit/48bc9a41ecdb09e4cf4ed3678e2d9f79ecbf06dd))
- **openspec:** The archive guidance parses, so config.yaml is read again ([58915dd](https://github.com/uze-sh/uze/commit/58915dd2a248427ae69585593ababcbba261539e))
- **tui:** The harness drawer reports declared context support, not a project's ([fadcdd3](https://github.com/uze-sh/uze/commit/fadcdd3aa53a687469356ceb41a929ac9ca713a7))
- **worktree:** A slot a pane still sits in is never handed to the next agent ([cacd591](https://github.com/uze-sh/uze/commit/cacd5913021c4ac8dbc74c81f633d26fa3cb9874))
- **web:** The capability table answers whether a route works, not whether it is native ([de380b5](https://github.com/uze-sh/uze/commit/de380b515c2977d215ec1f3c5c4e69363c6874e7))
- **conformance:** The claude first-run drive reads a screen spaced by cursor moves ([c29c127](https://github.com/uze-sh/uze/commit/c29c127792c4b816d4e0806dcebc0c7262cb0334))
- **terminal:** Drop the second #[test] on restoring_rebuilds_which_tab_belongs_with_which ([8c1a7a2](https://github.com/uze-sh/uze/commit/8c1a7a24ae9de2765457392a3780b06d57ea656c))

### Performance

- **application:** Cache attachment inspection verdicts on read paths ([14ff137](https://github.com/uze-sh/uze/commit/14ff13733e1978481340c604b1a91c689306ab16))
- **terminal:** Frame the wire protocol with length-prefixed bincode ([4b2033d](https://github.com/uze-sh/uze/commit/4b2033d0d21ceac0ba16fc211a31d441e80567b4))
- **core:** Canonicalize a PATH entry only when it could be the shims directory ([8bcc9e3](https://github.com/uze-sh/uze/commit/8bcc9e39e9aa892da9dbcaa62a1a65e92e2e05ed))

### Refactor

- Separate peer harness integrations from core ([6246d48](https://github.com/uze-sh/uze/commit/6246d48cf51f8bc0a7195009b54fb0a0c6f6f53e))
- **tests:** Make the product suite deterministic end to end ([95eacdc](https://github.com/uze-sh/uze/commit/95eacdce1c375049872228a49784e18c30f4a3da))
- **core:** Move vendor knowledge out of the Store and UzeHome ([a393d77](https://github.com/uze-sh/uze/commit/a393d771295468c6b9f7fd079bdf40af699c3666))
- **workspace:** Extract harness-agnostic uze core ([38c1877](https://github.com/uze-sh/uze/commit/38c18773e0a5359daedf2e9c207c891a474bb5e6))
- **workspace:** Split application and integrations layers ([2ee26b9](https://github.com/uze-sh/uze/commit/2ee26b93fd80874cfa9882dd1e89fc6d94fbbecb))
- **playground:** Shorten skill and MCP names for real distribution ([210a829](https://github.com/uze-sh/uze/commit/210a829090834505b71043a6c771fd9b89a475f2))
- **tui:** Finish native decomposition slice and rename to ui ([6ad360f](https://github.com/uze-sh/uze/commit/6ad360f92b894db61d853c1d11cdd31eb854dc24))
- Mod.rs -> self-named files; decompose claude into submodules ([68c4f5a](https://github.com/uze-sh/uze/commit/68c4f5aa237abb40c95f43efdf694994754eb848))
- **integrations:** Decompose codex/gemini/opencode into submodules ([42a03c7](https://github.com/uze-sh/uze/commit/42a03c7b798c10e9ea5296956639e06406b9adb9))
- **opencode:** Resolve opencode2 through the PATH shim, not a symlink alias ([b31416c](https://github.com/uze-sh/uze/commit/b31416ce816efc6503a69d1cd877d8f4880be406))
- **ui:** Surface-based visual redesign without emoji or borders ([2cb5ac5](https://github.com/uze-sh/uze/commit/2cb5ac50ce341e8babcc8b84f2ef59aa9593c4c8))
- **ui:** Align harness drawer key/value label column ([479c6af](https://github.com/uze-sh/uze/commit/479c6af5e0611efd07229da385106f657b0ff630))
- **conformance:** Rename the harness lab e2e/ -> conformance/ and collapse fixtures ([3506ef9](https://github.com/uze-sh/uze/commit/3506ef991a87599bb89f7f7daa6fbb282897fad4))
- **plugin:** Rename uze skill to init — /uze:init ([8d89831](https://github.com/uze-sh/uze/commit/8d898315b1f4667d4bd2c37b70779eae18a77cfe))
- **integrations:** Single registry composition root, vendor-neutral application/CLI ([bfa54d1](https://github.com/uze-sh/uze/commit/bfa54d10d423908e400c3d0c6262e268ceb2b436))
- **marketplace:** Restore marketplace manifest name [**breaking**] ([f5a5cf7](https://github.com/uze-sh/uze/commit/f5a5cf782e8cfbe430adecb19e77b97ee80d597f))
- **store:** Namespace plugins by marketplace [**breaking**] ([16ffe16](https://github.com/uze-sh/uze/commit/16ffe161cb9bf66ed7ea5e640e3bbe11387baf14))
- **web:** Simplify architecture documentation ([f764284](https://github.com/uze-sh/uze/commit/f764284dfc7fe8de338b158568e2b6f4120ee0c2))
- **tui:** Extract built-in extensions into a uze-extensions crate ([38d71fb](https://github.com/uze-sh/uze/commit/38d71fb8e4482fa5070822bddf7767f87f33e9ac))
- **overview:** Remove project context details ([1bbcf9e](https://github.com/uze-sh/uze/commit/1bbcf9e8282f5d1b40660098fa9f75643b2317eb))
- **profiles:** Consolidate profile layout ([2d50668](https://github.com/uze-sh/uze/commit/2d506685924916f89d431e5dd3192bcc0c6a35e9))
- **tui:** Refine workspace and management layout ([16ceb4b](https://github.com/uze-sh/uze/commit/16ceb4ba66e3537b5dba01670ee5e515df4ef1d3))
- **tui:** Polish management navigation and detail layouts ([dce3bae](https://github.com/uze-sh/uze/commit/dce3baeef58dc7133e402378e17100cd5dd7cdb4))
- **context:** Resolve project context once, per agent ([4928faf](https://github.com/uze-sh/uze/commit/4928faf952c733fb3b4fbb94b7c5856c2c4b4daf))
- **application:** Extract read models and tests out of application.rs ([e2ef393](https://github.com/uze-sh/uze/commit/e2ef39306b825f1683ed2c0bb2dd06b6267a7e18))
- **tui:** Split the workspace orchestrator into render, input and tests ([d36fb3f](https://github.com/uze-sh/uze/commit/d36fb3fa79100961ac961e93bf090a7d0d2a04b2))
- **git:** Give speaking to Git one owner ([ce32ca0](https://github.com/uze-sh/uze/commit/ce32ca019cac1aafe204158a2790cb43c5478925))
- **extensions:** An extension describes, the host draws [**breaking**] ([d75fe1d](https://github.com/uze-sh/uze/commit/d75fe1df1668c7e482e9fddb540fae2ddae95688))
- **extensions:** Drop ratatui, now that nothing draws here ([e2a602b](https://github.com/uze-sh/uze/commit/e2a602ba629240974a621a06e485ed56a779fcd7))
- **core:** Group 36 flat modules into the five concerns they already are ([4d9352a](https://github.com/uze-sh/uze/commit/4d9352a63868870afe61b4b52016034026ab1561))
- **application:** Scope the first capability off the god handle ([aa04680](https://github.com/uze-sh/uze/commit/aa046801b0f088f1197f1a08a2750efaa048765c))
- **application:** Scope profiles behind their own handle ([d86f24b](https://github.com/uze-sh/uze/commit/d86f24b9b228e40829fa37d3f93df02b55f2a64a))
- **application:** Scope the marketplace behind its own handle ([47ad3a7](https://github.com/uze-sh/uze/commit/47ad3a723dad22f924535168c42f37a4d30e4ec5))
- **application:** Scope health checks behind their own handle ([65a2429](https://github.com/uze-sh/uze/commit/65a242906bea22c9dc0bd5e7d207d53642ba2a4f))
- **application:** Split project environment from instruction context ([7b424dc](https://github.com/uze-sh/uze/commit/7b424dcb97d1fb9a5cea3769cd4df7026bfbde9c))
- **application:** Finish scoping the facade into seven services [**breaking**] ([885fc56](https://github.com/uze-sh/uze/commit/885fc564b7c9083e818571b9721b8697cf114c2a))
- **tui:** Consume the application instead of reaching past it ([419b3ac](https://github.com/uze-sh/uze/commit/419b3ac3a79bc03bfaf9b93d6274bceab5a9ebfc))
- Delete the compatibility facade that hid the layer from its guard [**breaking**] ([daf8dda](https://github.com/uze-sh/uze/commit/daf8ddaa7de84e4607680c526aacb6a3b13c02d6))
- **cli:** The last 55 reaches past the application, and the last operation ([2527ac2](https://github.com/uze-sh/uze/commit/2527ac295ac1a8df0047dac08d7d85ddddcb25ae))
- **integrations:** Give preference translation one procedure ([58405c8](https://github.com/uze-sh/uze/commit/58405c862533613bc12df403097649b6ba8d89d4))
- **extensions:** An extension reaches nothing it was not handed [**breaking**] ([eeadf82](https://github.com/uze-sh/uze/commit/eeadf82950c7607058f120a56390e9eb20f269e2))
- **tui:** The workspace client reads Git from a thread, never from the frame ([19b2992](https://github.com/uze-sh/uze/commit/19b2992484f59dfc7216e004cb79927594a020e6))

### Documentation

- Define standards-first UZE architecture ([2b7c041](https://github.com/uze-sh/uze/commit/2b7c04119d517e476912dac12a9abae90445e726))
- Characterize the MCP headless approval gap precisely ([39c5cbf](https://github.com/uze-sh/uze/commit/39c5cbf434a2961a37aec67e20e157c0bb429caa))
- Map harness ecosystem for local conformance ([bf74c51](https://github.com/uze-sh/uze/commit/bf74c5107ea589e9e8459d2afa01c64870972445))
- Pin conformance inference image digest ([cb90e82](https://github.com/uze-sh/uze/commit/cb90e8241cfa513b90843ade4151a1630eb017cb))
- Explain how tests are organized and where a new one goes ([0e7b907](https://github.com/uze-sh/uze/commit/0e7b90722544ecaa725220b07e9136f33ee87370))
- Define official harness provisioning boundary ([fba7d0d](https://github.com/uze-sh/uze/commit/fba7d0de3af3ef477f2b851013811549583f78e1))
- **capabilities:** Research the M3 capability landscape ([7aecee6](https://github.com/uze-sh/uze/commit/7aecee6866a01c82ca71ef06ca6d336612b90690))
- Rewrite README as a technical landing page ([9d83b5b](https://github.com/uze-sh/uze/commit/9d83b5bd620c3131c15460e1393729c294105d3b))
- **integrations:** Add evidence-graded per-harness compatibility READMEs ([9008c61](https://github.com/uze-sh/uze/commit/9008c6156d48562fdc47fb1f4e1f1c6fc6fead9a))
- Remove superseded implementation status pointer ([a74a881](https://github.com/uze-sh/uze/commit/a74a8816e227f986fedc1dade15e9477ca8b451b))
- Rewrite AGENTS.md as the portable agent baseline ([3a1f572](https://github.com/uze-sh/uze/commit/3a1f572edb1fb5fbe8d1730c15c27dc4a4d02c79))
- **README:** Deterministic harness x feature matrix + lean top-level readme ([4666ae0](https://github.com/uze-sh/uze/commit/4666ae0055a3c4c9b562414567c1f11f9a80377d))
- Regenerate harness matrix for portable hooks ([21819ff](https://github.com/uze-sh/uze/commit/21819ffefcf7972d6fe58390daa180faf12607fb))
- **versioning:** Document the one-click release workflow ([f12dd90](https://github.com/uze-sh/uze/commit/f12dd9074bd5807665498976a71660aa7fff9d5f))
- **adr:** Adopt GitHub Releases as the Linux distribution channel ([7608dfe](https://github.com/uze-sh/uze/commit/7608dfe9bda61bf38c85bfd0b973899abf2056e1))
- Move the harness matrix and detail content into the docs site ([3c8a220](https://github.com/uze-sh/uze/commit/3c8a22082d13403635c7954a49a5361f8b44b900))
- **web:** Sync harness matrix ([a483dfe](https://github.com/uze-sh/uze/commit/a483dfea74dca14b2e3eec50a78108553cc26139))
- **conformance:** Add conformance-debug skill and point AGENTS.md at it ([d2a93b0](https://github.com/uze-sh/uze/commit/d2a93b0830e4a9304098eddb69d7e8fceea5ee66))
- **adr:** Consolidate 39 records into 25 ([2a37d20](https://github.com/uze-sh/uze/commit/2a37d20bbd80da867b0067567a2bd028546c11c8))
- **openspec:** Propose enforcing the architecture seams ([27003df](https://github.com/uze-sh/uze/commit/27003dfdba61dc3058bbe64bb61307acbebf86dc))
- **architecture:** State the seams as enforced facts ([7aab887](https://github.com/uze-sh/uze/commit/7aab8872fa29d8f8159cc4cb23cadee8cb41d7eb))
- **git:** Say why the transport is a crate, and drop a glyph that never shipped ([fd63b62](https://github.com/uze-sh/uze/commit/fd63b624cd88c1635615d386a9ab983b340cd405))
- **architecture:** Record the registry-driven CLI as not taken, and why ([af918a9](https://github.com/uze-sh/uze/commit/af918a9f6e54734710d4f5c71ad4c95f166e958d))
- **openspec:** Record the boundary work that happened outside a change ([1ed096b](https://github.com/uze-sh/uze/commit/1ed096bd31389c2dfd67c7c007624c79cc068849))
- **adr:** Record why the Codex envelope carries bytes instead of symlinks ([d029b61](https://github.com/uze-sh/uze/commit/d029b616504040fd8c0cc7b6edcd0ce22bce3949))
- **conformance:** Record why the Claude and Antigravity hook phases now fail ([6efbf25](https://github.com/uze-sh/uze/commit/6efbf25412175855ad2033deb5432f9055dea1ea))
- **architecture:** State what the capability contract holds ([458a17b](https://github.com/uze-sh/uze/commit/458a17b5de3a6fc4212ee6300ec0ebddc653fafe))
- **openspec:** Close out the capability contract's tasks ([ad20173](https://github.com/uze-sh/uze/commit/ad2017324e3d8da2a86645df4b3746d66f76330b))
- **conformance:** Teach the debug skill to check the vendor before the code ([38a0fa1](https://github.com/uze-sh/uze/commit/38a0fa1de0ba4f32216caa116dbe74496a191039))
- **openspec:** Propose native-first hooks ([9287cac](https://github.com/uze-sh/uze/commit/9287caceb04f7e8f6abf6150e0dd4d88f806cc59))
- **openspec:** Propose plugin requirements ([c078231](https://github.com/uze-sh/uze/commit/c0782313bf40220277fc872bab14f0360c3f77d3))
- **openspec:** Plugin requirements — UZE explains, the person installs ([3fd46ce](https://github.com/uze-sh/uze/commit/3fd46ce751f7d8c9a3b225f6c0b1b7af775f8b3f))
- **openspec:** Propose the Antigravity signed-in Lab ([ea1c2b3](https://github.com/uze-sh/uze/commit/ea1c2b38d9bcd897aaba64ededca34d50f13e967))
- **hooks:** Write down the contract a delivered hook actually speaks ([c2fa2d5](https://github.com/uze-sh/uze/commit/c2fa2d5f3f616f13a22ab9a76b46d86f1b8e71ad))
- **conformance:** Record what the Lab now exercises and why ([fff9ff1](https://github.com/uze-sh/uze/commit/fff9ff1801e5b59d0533c6fe907249410902e772))
- **architecture:** Record what the new hook delivery guarantees ([d59bb31](https://github.com/uze-sh/uze/commit/d59bb31c3300026de6e3a6a1e52394d24d9935e4))
- **conformance:** Name what actually holds Antigravity's hook gate shut ([e8b38de](https://github.com/uze-sh/uze/commit/e8b38de44c9a9e7ac6fa5c5349cb853b9f1ba8ac))
- **conformance:** Cite the vendor bug behind Antigravity's closed hook gate ([1579499](https://github.com/uze-sh/uze/commit/15794991ca2272aa0fab963db9e7cf189cb47ef0))
- **conformance:** State the two gates a delivered Antigravity hook must pass ([8bb3e75](https://github.com/uze-sh/uze/commit/8bb3e75d1419a872e0ad9e7fa6510c7841277bc9))
- **hooks:** Record Antigravity's delivery route and its denial exit code ([06265ea](https://github.com/uze-sh/uze/commit/06265eaed61eadbfb40e85ea4438269b65ad1acf))
- **web:** Regenerate the harness matrix for the compiled hook delivery ([dde9313](https://github.com/uze-sh/uze/commit/dde9313d41f4c4941ffdd4120687d77ce3b7dbc8))
- **openspec:** Evolve the worktree policy change to the slot model ([efe9488](https://github.com/uze-sh/uze/commit/efe94884c7b873989eec77ac1103acdeb662abfd))
- **openspec:** Archive five completed changes and record ADRs 041-043 ([0ebf3b8](https://github.com/uze-sh/uze/commit/0ebf3b80c2f7b499b4e626128dd9b08836feed21))
- Add CONTRIBUTING.md with the rules a change has to follow ([990c117](https://github.com/uze-sh/uze/commit/990c117e0ac9702f9d39e23e5d1dfc4938f62b40))
- Describe what uze does today, and stop the matrix understating it ([71d6d84](https://github.com/uze-sh/uze/commit/71d6d84a6d62414be418c31b8f8899a0581aabdf))
- **demo:** Describe the README video as a spec ([29dc400](https://github.com/uze-sh/uze/commit/29dc400127e86a56e63207c836342d56a65bb9b0))
- Add NOTICE, security policy and trademark notice ([#11](https://github.com/uze-sh/uze/pull/11)) ([1860288](https://github.com/uze-sh/uze/commit/186028824b16d9587bde9a4e0232f1e17d1a1c85))

### Tests

- Add real harness skill conformance playground ([3b37149](https://github.com/uze-sh/uze/commit/3b371494ec3e212e5b7ff79bce31e9b4d2e0fdc9))
- Consolidate fixtures by test boundary ([f78b472](https://github.com/uze-sh/uze/commit/f78b47232e35ee054e9702818b33152d689d4620))
- Run harness conformance with economical models ([f8ca94a](https://github.com/uze-sh/uze/commit/f8ca94a29c1069d0930c609b156828536409fa8c))
- Add isolated harness lab spike ([c456f32](https://github.com/uze-sh/uze/commit/c456f32cb3d4e437148723210e1f115bb7a2373f))
- Add minimal local inference compose contract ([5c9d43a](https://github.com/uze-sh/uze/commit/5c9d43a2433912dc99a77184b0309ac65d2831a4))
- Add dynamic conformance proof evidence ([02f8786](https://github.com/uze-sh/uze/commit/02f878611d633cfa5bbfdb0368fb256338f8d5b1))
- Route conformance through isolated LiteLLM gateway ([a1afe16](https://github.com/uze-sh/uze/commit/a1afe167d67c690bf041038c58ded2b6d987270e))
- Classify blocked Groq conformance smoke ([7a99ee2](https://github.com/uze-sh/uze/commit/7a99ee290c7b1a3062369440683684df8c2286b5))
- Relocate harness conformance lab to e2e/ and add OpenCode E2E driver ([959b1ad](https://github.com/uze-sh/uze/commit/959b1adbca09e0aee3db6c8842a8def5eaf17ec9))
- **e2e:** Separate conformance evidence by determinism ([f7f0dff](https://github.com/uze-sh/uze/commit/f7f0dff2795a7983043bfd9b7407603895832390))
- **tui:** Isolate PATH in the install-dispatch test ([6795406](https://github.com/uze-sh/uze/commit/6795406f0a9c6915e2ff483d0f69a62a82932ecd))
- **architecture:** Domain-organized suite, isolated environments, acceptance coverage ([1e8850c](https://github.com/uze-sh/uze/commit/1e8850c8da791e1dea46b9c717f208e55da9ac24))
- **conformance:** Rework the harness lab onto the unified L2/L4 evidence model ([09d7c28](https://github.com/uze-sh/uze/commit/09d7c28b1735e4405948be6b7329e8662f4aeb4f))
- **projection:** Expect qualified shared skill wrappers ([7167188](https://github.com/uze-sh/uze/commit/7167188106924d2f719d2f4faa86af95c7a6595f))
- **antigravity:** Align package policy coverage ([decd1a8](https://github.com/uze-sh/uze/commit/decd1a8a08e4c301a131b8e1509f97df1de85de5))
- **install:** Add offline fixture suite for the installer ([d1a281a](https://github.com/uze-sh/uze/commit/d1a281a0a66a33f385d13afd7c65d3bce499bf28))
- **conformance:** Record AGY adaptation evidence ([4c83e4c](https://github.com/uze-sh/uze/commit/4c83e4cb840ef6d1742cf7fa0a0541f7bdd0db4e))
- Keep the deterministic suite off the real host ([4641a56](https://github.com/uze-sh/uze/commit/4641a56bb2cb515e0ce4eb5e916de52eb2ced2e6))
- **testkit:** Route every scratch directory through uze-testkit ([3df0515](https://github.com/uze-sh/uze/commit/3df05152a9fc32ae692b56df4f57548c08a5f5d0))
- **architecture:** Enforce the layering the docs already claim ([d84c7f3](https://github.com/uze-sh/uze/commit/d84c7f309dd12d6f01bc66f7110c126e106c93bc))
- **testkit:** Give Git-driving tests a repository with no ambient config ([06e5134](https://github.com/uze-sh/uze/commit/06e5134443cd63755f9d145327fefc92797bdf79))
- **application:** Put the seat tests on the shared Git fixture ([f98b615](https://github.com/uze-sh/uze/commit/f98b615e2d3d5f59423aad5f663bef88c6782778))
- **extensions:** Repair the scoping test the cherry-pick damaged ([34a30fc](https://github.com/uze-sh/uze/commit/34a30fc0b8366a5a9d19626c158bc2fc8b0422a9))
- **architecture:** Name the second Git spawn instead of claiming there is one ([849fbbd](https://github.com/uze-sh/uze/commit/849fbbdf52630ffbaabbd1289b45aba45e5d6cea))
- **conformance:** Read Codex policy evidence where Codex reads it ([21a7427](https://github.com/uze-sh/uze/commit/21a742751e6ffafee6255d7a3d1d47d5fff0305f))
- **conformance:** Require the relayed denial before asserting absence ([f6399a7](https://github.com/uze-sh/uze/commit/f6399a7fd988c3c98617f53ca1753f166b5a0510))
- **conformance:** Record the green Codex run on codex-cli 0.152.1 ([f79f437](https://github.com/uze-sh/uze/commit/f79f437b00d1933436b9d9f3ad5e0a636e315581))
- **conformance:** Assert one Skill contract across harnesses ([a63d107](https://github.com/uze-sh/uze/commit/a63d107565eac083ff9ab4c98c1be4cb4c5535ce))
- **conformance:** Bindings for OpenCode and Antigravity ([5d6681a](https://github.com/uze-sh/uze/commit/5d6681aedc621597add42c2989e2a53b39622584))
- **conformance:** Record that two harnesses cannot enforce user: false ([5d66adc](https://github.com/uze-sh/uze/commit/5d66adcbb6cc4008000f353ded4abee9ce669391))
- **conformance:** Bindings for Claude, and the finding they produced ([cacc77a](https://github.com/uze-sh/uze/commit/cacc77a21b44f51f8cac9f2cfc97ea9c8681f6e0))
- **conformance:** Assert one MCP contract across harnesses ([2de5888](https://github.com/uze-sh/uze/commit/2de58882a154d528f8f05bd6b9132a279b49874c))
- **conformance:** Delete from the verticals what the contract now proves ([573b893](https://github.com/uze-sh/uze/commit/573b893e05b6dc52919058378bd438b299f0b27d))
- **conformance:** Give UZE's own client a vertical ([87c7821](https://github.com/uze-sh/uze/commit/87c7821cabfa7ab9f109a0354bfe1f29e3d8ec9e))
- **conformance:** Colour the verdict labels and drop the bracket padding ([aeb2e8e](https://github.com/uze-sh/uze/commit/aeb2e8e2255ea35e50647c28c71a1dafd060587d))
- **conformance:** Let Claude's hooks run, and keep a denial once the model saw it ([12fde30](https://github.com/uze-sh/uze/commit/12fde301b4cf9e048f500f44c4cb5cacf98ad645))
- **conformance:** Make --discovery capture what the harness sent ([aefa0d9](https://github.com/uze-sh/uze/commit/aefa0d9461492f48268d645d6370431435f8d6ea))
- **conformance:** Measure Antigravity's hook gate; assert Claude's model-only Skill ([8150dc7](https://github.com/uze-sh/uze/commit/8150dc7670a26b340d57efa9aad96547aca10f95))
- **conformance:** Assert the vocabulary row the handler was handed ([e4ffd9b](https://github.com/uze-sh/uze/commit/e4ffd9bad36bbdae7c862131b1c8853c73c62f63))
- **conformance:** Five verticals green on the compiled hook delivery ([54f65de](https://github.com/uze-sh/uze/commit/54f65dea3d9cc46bf4bf820759170990a8bfaf8d))
- **conformance:** Run Antigravity's vertical signed in, and measure both gates ([3d669cd](https://github.com/uze-sh/uze/commit/3d669cdc6efb332434bda24819c4b85c0e27e005))
- **conformance:** Assert UZE's hooks on Antigravity, and retire the declarations ([de0b492](https://github.com/uze-sh/uze/commit/de0b4922a1b8805af77ac57e0504b2ecfc6b6722))
- **cli:** The headless check no longer inherits UZE_PANE ([175b700](https://github.com/uze-sh/uze/commit/175b700271e21ec5333e872bfd6016c705048583))
- **tui:** Read the agent's row by the agent's own name ([5846a18](https://github.com/uze-sh/uze/commit/5846a188efbbc4ff7f836c0837fee9b5a7f41f63))
- **playground:** Drive the TUI's checkout-recovery flow in a container ([241e989](https://github.com/uze-sh/uze/commit/241e989ab88b19106c3cfbd450c6d898b4f0b77e))

### CI

- Add GitHub Actions quality pipeline and hide target in VS Code ([c15bb25](https://github.com/uze-sh/uze/commit/c15bb251f23282626d6d27ca3562bdb80d7be4ef))
- Add audit job for RustSec vulnerability check ([abfd304](https://github.com/uze-sh/uze/commit/abfd304254910e7f42f30baf24126a9af78327c2))
- Fix audit-check token and allow Node 20 ([30480fc](https://github.com/uze-sh/uze/commit/30480fcc192ffbfed4adc0af3bd76edafc26ceba))
- **conformance:** Run all harness verticals ([d7f0b25](https://github.com/uze-sh/uze/commit/d7f0b25c598c56e8c5b7bd55b2945e0248563c13))
- **release:** Add one-click release workflow ([97015f9](https://github.com/uze-sh/uze/commit/97015f98f7268a612e25a757aecb56f865ace884))
- Lint and exercise the installer in CI ([be04707](https://github.com/uze-sh/uze/commit/be04707cbfb190fa415ec25c0f3fe492afc86f8b))
- Optimize coverage pipeline speed and add local coverage target ([969a343](https://github.com/uze-sh/uze/commit/969a343c33374b36e2b8cccc615e010301682c41))
- **conformance:** Run UZE's own vertical beside the four harnesses ([530ce91](https://github.com/uze-sh/uze/commit/530ce91cb9725480facfb7e6a26a590ff2d3f9ab))
- **python:** Run the conformance unit tests ([b3c7b3f](https://github.com/uze-sh/uze/commit/b3c7b3f2168687bb651f8d4dcc5c3515c16ad568))
- **test:** Run the whole workspace, not the root crate ([21f560a](https://github.com/uze-sh/uze/commit/21f560a1566d90a7980216b3ab0599211aed64ac))
- Install cargo-audit as a prebuilt binary instead of building it per run ([95bf3b6](https://github.com/uze-sh/uze/commit/95bf3b67c318c61299f787e8ea4bbb16cff4b7c0))
- Scan every commit for secrets ([#10](https://github.com/uze-sh/uze/pull/10)) ([b5ee527](https://github.com/uze-sh/uze/commit/b5ee52738b1ba0dbc9637fd10161a647ca231553))
- Audit dependency licences, generate the attribution, credit the marks ([#12](https://github.com/uze-sh/uze/pull/12)) ([84bada6](https://github.com/uze-sh/uze/commit/84bada62e9d16b2eb91268b009a1b5d274eb1107))
- Version the repository rules, and close the four audit gaps ([#14](https://github.com/uze-sh/uze/pull/14)) ([ef6a1e3](https://github.com/uze-sh/uze/commit/ef6a1e3d368eeb6ef78fa2789e6b22c6ffa83b02))

### Dependencies

- **deps:** Update rmcp/schemars/ratatui/crossterm, fix CI, add Dependabot ([5cc2f56](https://github.com/uze-sh/uze/commit/5cc2f563f6917133d3a3023c86ec58db968fbe16))
- **deps:** Bump actions/upload-artifact from 4 to 7 ([cf82bab](https://github.com/uze-sh/uze/commit/cf82bab3193b89f6d0b8c8be4fda60db3315f1b2))
- **deps:** Bump actions/checkout from 4 to 7 ([5cc933b](https://github.com/uze-sh/uze/commit/5cc933b831958cb902e09c43b47dd9f3b8567c99))
- **deps:** Bump actions/download-artifact from 7 to 8 ([d50dada](https://github.com/uze-sh/uze/commit/d50dada857cb69e9312926a6c6bfed9326a6c1b8))
- **deps:** Bump the cargo-dependencies group with 2 updates ([4c00c6e](https://github.com/uze-sh/uze/commit/4c00c6eac0c2e17aa51cb22018c4ace3bb0d2b84))

### Chore

- Exclude conformance build artifacts ([a9b6725](https://github.com/uze-sh/uze/commit/a9b6725c7ca6eba88f8dd4706a7d10488eec3f46))
- Add local development make targets ([9cf8f1e](https://github.com/uze-sh/uze/commit/9cf8f1ef8deba8616385cdbd22665f4ebb086014))
- **dev:** Add cross-distro WSL install helper ([90f1623](https://github.com/uze-sh/uze/commit/90f1623f52bffdf364feb818cce843e9bbb08e21))
- **openspec:** Archive four completed changes ([25e909b](https://github.com/uze-sh/uze/commit/25e909bde9c3d824b72432533ccdb2a0c1a46735))
- Add lefthook for local pre-commit/pre-push checks ([3564514](https://github.com/uze-sh/uze/commit/35645140506db759c4721b06b1d63e4ee8806faf))
- Add cargo-release/git-cliff release tooling ([74e4013](https://github.com/uze-sh/uze/commit/74e4013a08d6e268c26c6fdda3f4531f7c1eeb5d))
- Remove stale native package tracer report ([72a44a4](https://github.com/uze-sh/uze/commit/72a44a45fc6d235fe0d003d7b930a5f2b122a606))
- Bump version to 0.0.0-alpha.9 for local install ([2dccaa9](https://github.com/uze-sh/uze/commit/2dccaa911f938c2a03bee57c4d6e04da1ea009ab))
- Track this repo's own agents.lock ([8089699](https://github.com/uze-sh/uze/commit/80896990277e9ad696b7b071e759ea051983fa6c))
- Bump version to 0.0.0-alpha.10 for local install ([a656f05](https://github.com/uze-sh/uze/commit/a656f0520d5a8940ceeb9601d70e6023ad607186))
- Bump version to 0.0.0-alpha.12 for local install ([7388717](https://github.com/uze-sh/uze/commit/7388717e50614ed679c7d6e7f6bfaecea4c426b9))
- Bump version to 0.0.0-alpha.13 for local install ([376d45b](https://github.com/uze-sh/uze/commit/376d45b9af1c61f1b2aecd0d4e749c03e541cd28))
- Bump version to 0.0.0-alpha.14 for local install ([2aa7b8a](https://github.com/uze-sh/uze/commit/2aa7b8aafa8eb6373156bf3d18f4b13c7e32b1f0))
- Clarify that make install is a force-rebuild without version bump ([96ad5a5](https://github.com/uze-sh/uze/commit/96ad5a538079b9171fadf54daa8067154895b8f3))
- **fixtures:** Prefix fixture directories with underscore so they sort to the top ([62a5e7b](https://github.com/uze-sh/uze/commit/62a5e7bd7f043228d76bce3f8213a545e2e33da5))
- **agents:** Migrate openspec operator skills to the shared .agents layout ([fc14bd3](https://github.com/uze-sh/uze/commit/fc14bd36af657eda5dc515fafc639f89fe854bfd))
- **conformance:** Remove lab-watch live follower ([9716ca2](https://github.com/uze-sh/uze/commit/9716ca2856549aa399c5a3a2f4a5cd96fd7ebf43))
- **openspec:** Archive completed changes ([4526fcc](https://github.com/uze-sh/uze/commit/4526fcc02ea94c46cb95573bfee7ebbf5f9aea2f))
- **make:** Add fmt, lint and check aggregate targets ([cd92842](https://github.com/uze-sh/uze/commit/cd9284265a5268343118f6c185b2115b19a6808d))
- **lefthook:** Lint and format Python with ruff ([ef65ef2](https://github.com/uze-sh/uze/commit/ef65ef2c0c94c263762ee8abd0894f4e5588ec3c))
- Exclude build artifacts from VS Code explorer and search ([e228d21](https://github.com/uze-sh/uze/commit/e228d21b9de9e8083a6137f2c6c29d6c3a6fa95b))
- **project:** Switch worktree completion to merge ([7f39858](https://github.com/uze-sh/uze/commit/7f39858ad0bc3ced5972cba682a994709c7e7711))
- Scaffold the contributor licence agreement ([#13](https://github.com/uze-sh/uze/pull/13)) ([09e9407](https://github.com/uze-sh/uze/commit/09e94074ffdc6ca12f0bdacf375f47130afdb595))

### Style

- Apply cargo fmt ([84f781d](https://github.com/uze-sh/uze/commit/84f781dd1148e671dae5dfaac5b90834aab7aa6d))
- Run cargo fmt ([119dbb0](https://github.com/uze-sh/uze/commit/119dbb09a68e97749bed92d53aa7cb8df0ba5ca2))

### Other

- Honest conformance for Codex, and honest failure for the rest ([897fe9f](https://github.com/uze-sh/uze/commit/897fe9f592e8fe1b551354b8dea0987c277ff278))

