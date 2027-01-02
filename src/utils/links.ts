import type { AiKind } from '@lacrax/lib/api';

const REPO = 'https://github.com/Lacraxx/lacrax';

// The official program of GitHub, and how to install it.
export const GITHUB_CLI = 'https://cli.github.com';

// How to install each AI, in its own words.
export const INSTALL_AI: Record<AiKind, string> = {
  claude: 'https://code.claude.com/docs/en/setup',
  codex: 'https://developers.openai.com/codex',
};

// How to have Git, in the words of who makes it.
export const INSTALL_GIT = 'https://git-scm.com/downloads';

// Where the code that GitHub CLI gives is pasted.
export const GITHUB_SIGN_IN = 'https://github.com/login/device';

// "ana/shop" is how a project is called there.
export const repoPage = (repo: string) => `https://github.com/${repo}`;

export const RELEASES = `${REPO}/releases`;

export const releasePage = (version: string) => `${RELEASES}/tag/v${version}`;
