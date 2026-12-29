// What the backend answers in the screenshots, which are in English like the README
const MINUTE = 60000;
const now = Date.now();

const DOING = {
  d: { verb: 'edit', text: 'src/covers/compress.ts' },
  e: { verb: 'run', text: 'npm test export' },
};

// Who does each task, when it is not an AI as it comes
const CREW = { a: 'bruno', c: 'noa' };

const agent = (id, name, job, about, look) => ({
  id,
  name,
  job,
  about,
  face: `${id} ${look}`,
  ai: 'claude',
  model: 'opus',
  effort: '',
  permissions: 'default',
  is_draft: false,
  is_gone: false,
  is_waiting: false,
  is_pinned: false,
  builder: null,
});

const task = (id, project, title, status, branch, model, minutes, counts, decision = null) => ({
  id,
  project,
  title,
  is_named: true,
  status,
  branch: branch && `lacrax/${branch}`,
  ai: model.startsWith('gpt') ? 'codex' : 'claude',
  agent: CREW[id] ?? '',
  model: model.startsWith('gpt') ? model : model.split('-')[1],
  actual_model: model,
  files: counts[0] ? 2 : 0,
  added: counts[0],
  removed: counts[1],
  tokens: counts[2],
  decision,
  effort: '',
  permissions: 'default',
  folder: '',
  created_at: now - (minutes + 75) * MINUTE,
  since: now - minutes * MINUTE,
  // Of those that ended, only the one of today is news
  is_seen: minutes > 90,
  is_pinned: false,
  starts_at: 0,
  started_from: 'develop',
  merged_into: '',
  discarded: false,
  pull_request: '',
  compact_at: 0,
  compacts_next: false,
  is_compacting: false,
  doing: DOING[id] ?? null,
});
const OPUS = 'claude-opus-5-6';
const SONNET = 'claude-sonnet-5-6';
const HAIKU = 'claude-haiku-5-5';
const LUNA = 'gpt-6-luna';

const permission = {
  id: 's',
  kind: 'command',
  code: 'npm run migrate -- --env local',
  subject: 'npm run migrate -- --env local',
  detail: 'Applies migration 014 to the local database',
  command: 'npm run migrate -- --env local',
};
const question = {
  question: 'Does the buy button go to the cart or straight to checkout?',
  options: ['To the cart', 'Straight to checkout'],
};
const review = {
  summary: 'The filter now remembers the dates when you change pages. I added a test.',
  changed: 'The dates of the filter stay when you change pages.',
};
const check = (name, command, when, paths, why) => ({ name, command, when, paths, why });
const CHECKS = [
  check('Get the copy ready', 'npm ci', 'once', [], 'A new copy does not bring node_modules.'),
  check('Types and style', 'npm run lint', 'always', [], 'It is the first thing your CI runs.'),
  check('Tests', 'npm test', 'paths', ['src/'], 'Your tests are next to each file.'),
  check('From start to end', 'npm run e2e', 'asked', [], 'It opens a browser, and it is slow.'),
];
const checked = (i, state, seconds, more = {}) => ({
  check: CHECKS[i],
  is_due: i === 1 || i === 2,
  state,
  started_at: now - seconds * 1000,
  seconds,
  by_agent: false,
  said: '',
  gone: '',
  touched: '',
  ...more,
});

const change = (path, added, own = {}) => ({
  path,
  added,
  removed: 0,
  state: 'changed',
  is_binary: false,
  version: path,
  ...own,
});

const message = (kind, text, verb = null, more = {}) => ({
  kind,
  text,
  verb,
  result: '',
  left_out: 0,
  is_cut: false,
  took: null,
  lines: null,
  images: 0,
  kept_in: null,
  attached: [],
  comments: [],
  denied: null,
  allowed: false,
  waiting: null,
  goes_next: false,
  error: false,
  live: false,
  unfinished: false,
  // Only one of the person begins a turn, that they can go back to before.
  asked_at: kind === 'user' ? now - 1500000 : 0,
  turn: kind === 'user' ? 'a-turn' : null,
  aside: null,
  todos: [],
  todo: null,
  between_turns: false,
  ...more,
});
const lines = (added, removed = 0) => ({ lines: { added, removed } });

const models = (...all) =>
  all.map(([id, name]) => ({
    id,
    name,
    note: '',
    efforts: ['low', 'medium', 'high', 'xhigh', 'max'],
    default_effort: 'medium',
  }));

export const sampleAnswers = {
  load_state: {
    projects: [
      { id: 'l', name: 'landing', path: '', is_pinned: false },
      { id: 'p', name: 'customer-panel', path: '', is_pinned: false },
      { id: 't', name: 'store-api', path: '', is_pinned: false },
    ],
    tasks: [
      task(
        'a',
        't',
        'Save the shipping status of each order',
        'permission',
        'shipping-status',
        OPUS,
        22,
        [9, 0, 0],
        permission,
      ),
      task(
        'b',
        'l',
        'Rework the pricing section',
        'question',
        'new-pricing',
        SONNET,
        9,
        [41, 27, 96000],
        question,
      ),
      task(
        'c',
        'p',
        'The date filter clears when changing pages',
        'review',
        'date-filter',
        SONNET,
        4,
        [89, 12, 121000],
        review,
      ),
      task('d', 'l', 'Compress the cover photos', 'running', 'cover-photos', LUNA, 12, [0, 0, 0]),
      task('e', 'p', 'Export customers to Excel', 'running', 'export-to-excel', OPUS, 3, [0, 0, 0]),
      task('f', '', 'What an index does in SQL', 'idle', '', HAIKU, 95, [0, 0, 0]),
      task('g', '', 'A note to ask for an invoice', 'idle', '', LUNA, 1500, [0, 0, 0]),
    ],
    agents: [
      agent(
        'bruno',
        'Bruno',
        'Backend',
        'Works on the server, and never on real data.',
        'hair=2 glasses=0 beard=1',
      ),
      agent(
        'noa',
        'Noa',
        'Tests',
        'Fixes nothing without a test that fails first.',
        'hair=14 glasses=0 beard=0',
      ),
    ],
    saved: [],
    settings: {
      theme: 'dark',
      language: 'en',
      density: 'comfortable',
      ai: 'claude',
      model: 'opus',
      effort: '',
      compact_at: 0,
      permissions: 'auto',
      permission_hours: 24,
      editor: 'code',
      claude: '',
      codex: '',
      gh: '',
      notify_decision: true,
      notify_done: true,
      notify_error: true,
      check_updates: true,
      stay_open: true,
      sidebar_width: 236,
      panel_width: 324,
      review_width: 500,
      two_columns: false,
      folded: [],
      seen: [],
    },
    allowed: [],
    news: null,
    reopen: null,
    version: '0.1.0',
    accounts: [
      {
        ai: 'claude',
        account: {
          signed_in: true,
          email: 'someone@example.com',
          plan: 'Max',
          models: models(
            ['opus', 'Opus 5.6'],
            ['sonnet', 'Sonnet 5.6'],
            ['fable', 'Fable 5.2'],
            ['haiku', 'Haiku 5.5'],
          ),
        },
        limits: [
          { kind: 'session', scope: '', used: 34, resets_at: now + 7200000, days: 0 },
          { kind: 'weekly_all', scope: '', used: 21, resets_at: now + 260000000, days: 0 },
        ],
      },
      {
        ai: 'codex',
        account: {
          signed_in: true,
          email: 'someone@example.com',
          plan: 'plus',
          models: models([LUNA, 'GPT-6-Luna'], ['gpt-5.6-luna', 'GPT-5.6-Luna']),
        },
        limits: [{ kind: 'session', scope: '', used: 82, resets_at: now + 5400000, days: 0 }],
      },
    ],
  },
  program_info: { path: '', version: '2.1.355', days: 0, error: null, installs: null },
  model_records: [
    { model: OPUS, tasks: 13, first_try: 11 },
    { model: HAIKU, tasks: 9, first_try: 6 },
    { model: LUNA, tasks: 4, first_try: 3 },
  ],
  discard_loss: { files: 2, added: 89, kept_in: '', aside: 0 },
  check_merge: { fit: 'ready', into: 'develop', files: [] },
  pull_offer: { repo: 'acme/customer-panel', is_behind: false },
  check_pull: {
    target: {
      login: 'someone',
      repo: 'acme/customer-panel',
      is_public: false,
      base: 'develop',
      url: '',
    },
    own_commits: 0,
    skips_hook: false,
  },
  propose_words: {
    title: 'Remember the dates of the order filter',
    text: 'The dates were lost when the page changed.\n\n- They stay in the address of the page.\n\nTypes and style, and tests: passed.',
    avoid: [
      { did: 'instale idb-keyval', without: 'sin instalar idb-keyval' },
      { did: 'haga esperar a la tabla', without: 'sin hacer esperar a la tabla' },
      { did: 'ejecute la migración', without: 'sin ejecutar la migración' },
    ],
  },
  agent_page: {
    name: 'Bruno',
    job: 'Database',
    about: '',
    pieces: [
      {
        kind: 'instructions',
        name: '',
        file: 'instructions.md',
        when: '',
        tools: '',
        text: '- Every change of the schema is a new migration, with its test.\n- Say what happens if it has to go back.',
        docs: [],
        hook: '',
        is_on: true,
      },
    ],
    suggestion: null,
    problem: null,
    is_changed: false,
    to_approve: [],
    seen: '',
    talk: [],
  },
  project_page: { pieces: [], branch: 'develop' },
  project_files: [],
  project_checks: {
    list: [
      { check: CHECKS[0], last: 'passed', seconds: 9, gone: '' },
      { check: CHECKS[1], last: 'passed', seconds: 12, gone: '' },
      { check: CHECKS[2], last: 'passed', seconds: 41, gone: '' },
      { check: CHECKS[3], last: null, seconds: 0, gone: '' },
    ],
    is_alone: false,
    proposal: null,
    problem: null,
    looking: null,
  },
  task_checks: {
    is_set: true,
    rows: [
      checked(0, 'passed', 9),
      checked(1, 'passed', 12),
      checked(2, 'passed', 41),
      checked(3, null, 0),
    ],
    moved: [],
  },
  pull_state: 'open',
  github_info: { state: 'ready', login: 'someone' },
  project_repos: [
    { project: 'l', repo: '' },
    { project: 'p', repo: 'acme/customer-panel' },
    { project: 't', repo: 'acme/store-api' },
  ],
  conversation: [
    message('user', 'I need to save whether an order is pending, shipped or delivered.'),
    message('action', 'db/schema.sql', 'read'),
    message('action', 'db/migrations/014_shipping_status.sql', 'write', lines(6)),
    message('action', 'src/orders/model.ts', 'edit', lines(3, 1)),
    message('action', 'npm test', 'run', { result: 'Tests  24 passed (24)', took: 8200 }),
    message('action', 'npm run migrate -- --env local', 'run', { live: true }),
  ],
  pictures: [],
  list_changes: [
    change('db/migrations/014_shipping_status.sql', 6, { state: 'new' }),
    change('src/orders/model.ts', 3, { removed: 1 }),
  ],
  check_rewind: {
    gone: ['db/migrations/014_shipping_status.sql'],
    back: ['src/orders/model.ts'],
    own: [],
  },
  file_diff: [],
  task_review: { seen: [], comments: [] },
  list_files: [],
  read_file: '',
};
