export const appName = 'uze';
// The name as text beside other words: a tab or an unfurl title. The
// lowercase form is the wordmark, drawn where it stands alone; set in a
// sentence-cased title it reads as a typo.
export const appTitle = 'UZE';
// The site's title and its unfurl. The motto leads, the way the home page
// does: the pain uze answers is being tied to one agent, and the noun of one
// part ("package manager", "terminal workspace") hid the other two. The
// description says literally what it is, and names all three. A browser tab reading just "uze"
// says nothing to someone with twenty tabs open.
export const appMotto = 'Agents come and go. Your work stays.';
export const appTagline = appMotto;
export const appDescription =
  'The toolchain for coding agents: packages, a terminal workspace and extensions, across Claude Code, Codex, OpenCode and Antigravity.';
// The production deployment sets NEXT_PUBLIC_SITE_URL; the fallback is the
// same canonical domain, so a build without it never points unfurls and the
// sitemap at an address that no longer answers.
export const siteUrl = process.env.NEXT_PUBLIC_SITE_URL ?? 'https://uze.sh';
export const docsRoute = '/docs';
export const docsImageRoute = '/og/docs';
export const docsContentRoute = '/llms.mdx/docs';

export const gitConfig = {
  user: 'uze-sh',
  repo: 'uze',
  branch: 'main',
};