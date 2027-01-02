import { existsSync, mkdirSync, readdirSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { join } from 'node:path';
import { afterAll, beforeAll, describe, expect, onTestFailed, test } from 'vitest';
import { clean, newPc, onGithub, open, prepare, processesOf, workplace } from './lacrax.mjs';

let place;
let before;
let app;

// In order, and all in the same window: each one leaves nothing waiting for the next
const walk = (name, steps) =>
  test(name, async () => {
    onTestFailed(async () => {
      const image = await app.screenshot().catch(() => null);
      if (!image) return;
      const folder = new URL('./failures/', import.meta.url);
      mkdirSync(folder, { recursive: true });
      const file = expect.getState().currentTestName.replace(/\W+/g, '-');
      writeFileSync(new URL(`${file}.png`, folder), image);
    });
    // What the one before left in the folder of the person is not of this one
    place.own('reset', '-q', '--hard');
    place.own('clean', '-qfd');
    await steps();
    await app.settled();
  });

// The first word tells the fake Claude what to do: src-tauri/tests/support/fake_claude.rs
async function create(text, ai, from = 'New chat') {
  const [project] = (await app.ask('load_state')).projects;
  await app.press(from);
  if (ai) {
    await app.press('Who does it: ');
    await app.press(ai);
  }
  await app.press('Where: ');
  await app.press(`${project.name} ${project.path}`);
  await app.write('Your message', text);
  await app.press('Create task');
}
// Narrow, the sidebar has no room for the tasks: from the page of the project they are always there
async function goTo(title) {
  await app.press('shop');
  await app.press(title);
  await app.opened(title);
}
// Next to the chat there is first where it works, what it changed and what runs
async function openChanges() {
  await app.press('Details');
  await app.see('Where it works');
  await app.press('See its files');
  await app.press('Changes');
}
// How an agent is. Where it would cover the conversation, it waits to be asked for
async function openSheet() {
  await app.see('You are changing how');
  if (!(await app.shows('What it does its tasks with'))) await app.press('How it is');
  await app.see('What it does its tasks with');
}
const ran = (task) => {
  const file = join(task.folder, 'executed.txt');
  return existsSync(file) ? readFileSync(file, 'utf8') : null;
};

const ended = (title) => app.task(title, 'idle');

// Narrow, the sidebar is only its icons, and a panel goes over the page
describe.for([
  ['wide', { width: 1360, height: 860 }],
  ['narrow', { width: 900, height: 640 }],
])('in a %s window', ([, size]) => {
  beforeAll(async () => {
    place = workplace();
    before = place.picture();
    app = await open(place, size);
    await prepare(app);
  });
  afterAll(async () => {
    await app?.quit().catch(() => {});
    await clean(place);
  });

  walk('it opens ready to write, and a chat needs no project', async () => {
    await app.write('Your message', 'hello there');
    await app.press('Send');
    await app.see('Got: hello there');
    // Its AI gave it a title, and with its answer it waits for nobody
    await app.see('About hello there');
    await app.see('Wrote new.txt');
    expect(await app.shows('Need you')).toBe(false);
    // The dialog that chooses the folder is of Windows, and cannot be pressed from here
    await app.ask('add_project', { path: place.repo });
    await app.reload();
    await app.see('What can I help you with?');
  });

  walk('allowing runs the command in the folder of the person', async () => {
    await create('permission npm test');
    await app.see('wants to run the tests');
    expect(place.picture()).toEqual(before);
    await app.decide('Allow');
    const { folder } = await ended('permission npm test');
    expect(ran({ folder })).toBe('npm test');
    expect(readFileSync(join(place.repo, 'executed.txt'), 'utf8')).toBe('npm test');
  });

  walk('denying runs nothing, and the conversation tells it', async () => {
    await create('permission rm all');
    await app.see('wants to run a command');
    await app.write('Your message', 'leave it as it is');
    await app.see('On sending it you deny this permission');
    await app.decide('Deny and send');
    expect(ran(await ended('permission rm all'))).toBeNull();
    // What it did is in one line, that opens
    await app.press('Asked rm all');
    await app.see('You denied');
    await app.see('leave it as it is');
    expect(place.picture()).toEqual(before);
  });

  walk('"Always allow" leaves the task alone, and what leaves the PC still asks', async () => {
    await create('several npm test ; npm run lint ; git push');
    await app.see('wants to run the tests');
    await app.decide('Always allow');
    await app.see('It leaves your PC, and Lacrax cannot undo it.');
    expect(await app.shows('Always allow')).toBe(false);
    const waits = await app.task('several npm test ; npm run lint ; git push', 'permission');
    expect([waits.permissions, ran(waits)]).toEqual(['auto', 'npm run lint']);
    await app.decide('Deny');
    await ended('several npm test ; npm run lint ; git push');
  });

  walk('after a decision nobody is taken away, and the next one is one press away', async () => {
    await create('permission one');
    // In the window too: what waits for the person goes under the box of the start, and moves it
    await app.see('wants to run a command');
    await app.press('New chat');
    await app.press('Where: ');
    await app.press('No project');
    await app.write('Your message', 'permission two');
    await app.press('Send');
    await app.task('permission two', 'permission');
    await goTo('permission one');
    await app.decide('Allow', 2);
    await ended('permission one');
    await app.opened('permission one');
    // The second click of a hurry answered nothing
    expect(ran(await app.task('permission two', 'permission'))).toBeNull();
    await app.press('Also waiting for you: permission two');
    await app.opened('permission two');
    await app.decide('Allow');
    expect(ran(await ended('permission two'))).toBe('two');
  });

  walk('two work in the same folder at once, and what is asked of git waits', async () => {
    const wrote = (file) => {
      const path = join(place.repo, file);
      return existsSync(path) ? readFileSync(path, 'utf8') : null;
    };
    await create('permission first');
    await app.see('wants to run a command');
    // The first one still waits for its yes, and what the second did is in the folder already
    await create('write second.txt two');
    await ended('write second.txt two');
    expect(wrote('second.txt')).toBe('two');
    await create('write third.txt commit');
    await app.see('It starts when “permission first” ends');
    expect(wrote('third.txt')).toBeNull();
    await goTo('permission first');
    await app.decide('Allow');
    await ended('write third.txt commit');
    expect(wrote('third.txt')).toBe('commit');
    // What ended is news until somebody opens it
    await goTo('write second.txt two');
    await goTo('write third.txt commit');
  });

  walk('what is of the person stays theirs, also when they go back', async () => {
    const notes = join(place.repo, 'notes.md');
    writeFileSync(notes, 'of mine');
    await create('write cart.txt one');
    // Only what its agent did is told as its work, and nobody made a commit
    expect((await ended('write cart.txt one')).files).toBe(1);
    await app.see('See the changes');
    const [status, ...rest] = place.picture();
    expect([status, rest]).toEqual(['?? cart.txt\n?? notes.md', before.slice(1)]);
    writeFileSync(notes, 'of mine, and more');
    await app.press('Go back to before this message');
    await app.see('1 file goes back to how it was');
    await app.press('Go back');
    await expect
      .poll(() => existsSync(join(place.repo, 'cart.txt')), { timeout: 20000 })
      .toBe(false);
    expect(readFileSync(notes, 'utf8')).toBe('of mine, and more');
    await app.see('You went back.');
  });

  walk('a command as long as it wants leaves its buttons at hand', async () => {
    const long = `permission ${'echo one more && '.repeat(90)}echo done`;
    await create(long);
    await app.see('wants to run a command');
    await app.decide('Allow');
    const wanted = long.replace('permission ', '');
    await expect.poll(() => ran({ folder: place.repo }), { timeout: 20000 }).toBe(wanted);
  });

  walk('a long answer scrolls inside, with its end and its buttons in sight', async () => {
    await create(`tell ${'one more line, '.repeat(40)}\n${'- and another\n'.repeat(60)}`);
    await app.see('See the changes');
    await expect.poll(app.fits, { timeout: 5000 }).toBe(true);
  });

  walk('a question is answered, and the agent goes on with it', async () => {
    await create('question color');
    await app.see('Blue or green?');
    await app.decide('Green');
    await app.see('Got: Green');
    await ended('question color');
  });

  walk('a conversation is compacted from its ring, and its task stays as it was', async () => {
    await create('write ring.txt round');
    await app.see('Written');
    await app.press('Context: 15% full');
    // Its AI is asked for it only now
    await app.see('What was said');
    await app.press('Compact now');
    await app.see('sums up what was said, and may forget details.');
    await app.decide('Compact');
    await app.see('Claude compacted the conversation');
    // Once it ends, only the chat is left
    await expect.poll(() => app.shows('What was said'), { timeout: 5000 }).toBe(false);
    // The ring has no words: it is found by its name, and pressed again it closes
    await app.press('Context: 7% full');
    await app.see('7% full');
    await app.press('Context: 7% full');
    await expect.poll(() => app.shows('7% full'), { timeout: 5000 }).toBe(false);
    await ended('write ring.txt round');
  });

  walk('what is sent parts from its box, and nothing is left over its chat', async () => {
    await create('write parted.txt in two');
    await app.see('Written');
    await expect.poll(app.flies, { timeout: 5000 }).toBe(false);
    await app.write('Your message', 'and one more thing');
    await app.press('Send');
    await app.see('and one more thing');
    await ended('write parted.txt in two');
  });

  walk('a file is named with an @, and in what was said it leads to it', async () => {
    await app.press('shop');
    await app.write('Your message', 'write named.txt as in @read');
    await app.floats();
    await app.key('Enter');
    // Neither Enter nor the mouse takes the keyboard out of the box
    await app.insert('says');
    await app.press('Create task');
    await app.see('write named.txt as in @README.md says');
    await app.see('Written');
    // The same button that opens what is next to the chat closes it
    await app.press('@README.md');
    await app.see('Read only');
    await app.see('# Shop');
    await app.press('Details');
    await app.write('Your message', 'hello @nam');
    await app.floats();
    await app.press('named.txt');
    await app.insert('again');
    await app.key('Enter');
    await app.see('Got: hello @named.txt again');
    await app.press('@named.txt');
    await app.press('Details');
    await app.see('Got: hello @named.txt again');
  });

  walk(
    'a task that leaves a server running ends, and the server is stopped from its details',
    async () => {
      await create('serves');
      await app.see('They are up');
      const { id } = await ended('serves');
      await app.press('Details');
      await app.see('What is running');
      await app.see('localhost:5173');
      // Something else is asked for, and the server goes on
      await app.write('Your message', 'write again.txt two');
      await app.decide('Send');
      await app.see('Written');
      await ended('serves');
      await app.press('Stop npm run dev 0');
      await app.gone('What is running');
      const left = (await app.ask('load_state')).tasks.find((task) => task.id === id);
      expect(left.running).toEqual([]);
      await app.press('Details');
    },
  );

  walk('another AI goes on in the middle of a conversation, and reads what was said', async () => {
    await create('hello from Claude');
    await app.see('Got: hello from Claude');
    await app.press('Who answers: Claude');
    await app.floats();
    await app.press('Codex');
    await app.see('Codex will answer. First it reads the whole conversation.');
    await app.write('Your message', 'and now you');
    await app.press('Send');
    await app.see('From here on Codex answers. It read the whole conversation.');
    await app.see('Got: and now you');
    const { ai } = await ended('About hello from Claude');
    expect(ai).toBe('codex');
  });

  walk('a second account is added, goes on with a chat, and leaves with its folder', async () => {
    await create('hello from the first one');
    await app.see('Got: hello from the first one');
    await app.press('Who answers: Claude');
    await app.floats();
    await app.press('Add account');
    await app.see('Of which AI?');
    await app.press('Claude');
    await app.press('Open its window');
    // The window where the person signs in closes by itself, and then it is known whose it is
    await app.see('You have 2 accounts of Claude');
    await app.see('work@example.com');
    await app.press('Done');
    const folder = join(place.home, 'accounts', 'claude-2');
    expect(existsSync(folder)).toBe(true);
    await goTo('About hello from the first one');
    await app.press('Who answers: Claude, Example');
    await app.floats();
    await app.press('Claude work');
    await app.see('Claude, work will answer. First it reads the whole conversation.');
    await app.write('Your message', 'hello from the second one');
    await app.press('Send');
    await app.see('From here on Claude, work answers. It read the whole conversation.');
    expect((await ended('About hello from the first one')).ai).toBe('claude-2');
    await app.press('Claude');
    await app.floats();
    await app.press('See your AIs');
    await app.press('Remove Claude, work');
    await app.see('Its session is closed on this PC.');
    await app.press('Remove');
    await app.gone('work@example.com');
    expect(existsSync(folder)).toBe(false);
    // What it kept of the chat went with it, and the first one goes on
    await goTo('About hello from the first one');
    await app.see('Claude will answer. First it reads the whole conversation.');
    await app.write('Your message', 'hello once more');
    await app.press('Send');
    await app.see('Got: hello once more');
    expect((await ended('About hello from the first one')).ai).toBe('claude');
  });

  walk('a line of the changes is commented, and its agent is told which one', async () => {
    await create('fix it');
    await app.see('Got: fix it');
    await openChanges();
    await app.press('Comment on line 2');
    await app.write('Comment for Claude', 'Better three');
    await app.press('Save');
    await app.see('Not sent');
    await app.press('Send');
    // The same button that opened them closes them: in a narrow window they are over the chat
    await app.press('Details');
    await app.see('1 comment on the changes');
    await app.see('new.txt, line 2: two Better three');
    await ended('fix it');
  });

  walk('work with a list is told by its parts, and goes on where it was left', async () => {
    await create('listed');
    await app.see('Go on?');
    await app.press('1 of 3 tasks');
    await app.see('Second part');
    await app.write('Your message', 'listed again');
    await app.decide('Send');
    await app.see('2 tasks done');
    await ended('listed');
  });

  walk('an agent is written to while it works, and reads it between two steps', async () => {
    await create('steps');
    const { folder } = await app.task('steps', 'running');
    await app.opened('steps');
    await app.see('README.md');
    await app.write('Your message', 'In blue');
    await app.press('Send');
    await app.see('It reads it when this step ends');
    writeFileSync(join(folder, 'go'), '');
    await app.see('Heard: In blue');
    await ended('steps');
    await app.press('Read README.md');
    await app.see('It read your message');
  });

  walk('the review shows what changed, line by line', async () => {
    await create('change the title');
    await app.see('Got: change the title');
    await openChanges();
    await app.see('# Shop');
    await app.see('# Changed');
    // In the place of the chat there is room for the list of its files
    await app.press('Make it bigger');
    await app.press('new.txt +2');
    await app.see('two');
    await app.press('Files');
    await app.press('README.md');
    await app.see('# Changed');
    // What it asks for next is in the chat, and from the code it is one press away
    await app.write('Your message', 'permission npm run again');
    await app.decide('Send');
    await app.press('An answer waits for you');
    await app.see('wants to run a command');
    await app.decide('Allow');
    expect(ran(await ended('change the title'))).toBe('npm run again');
  });

  walk('GitHub is connected from here, and each project says where it is', async () => {
    const github = onGithub(place);
    await app.ctrl(',');
    await app.press('Connections');
    await app.see('without a session');
    // Not with its button, which also opens a page of GitHub in the browser
    await app.ask('sign_in_github');
    await expect
      .poll(async () => (await app.ask('github_info')).state, { timeout: 20000 })
      .toBe('ready');
    await app.press('Check now');
    await app.see('Connected as ana, with GitHub CLI.');
    await app.see('ana/shop');
    await app.press('Close settings');
    github.leave();
  });

  walk('closing the window leaves Lacrax and its agents there, and it comes back', async () => {
    await create('permission npm run build');
    await app.see('wants to run a command');
    const { id } = (await app.task('permission npm run build', 'permission')).decision;
    const left = await app.move({ x: 140, y: 90, width: 1010, height: 690 });
    await app.hide();
    // It stops drawing and asking what nobody sees
    expect(await app.hiddenPage()).toBe(true);
    // Somebody is still there to see what the agents ask for
    expect((await app.task('permission npm run build', 'permission')).decision.id).toBe(id);
    await app.openAgain();
    expect(await app.hiddenPage()).toBe(false);
    expect(await app.place()).toEqual(left);
    await app.opened('permission npm run build');
  });

  walk('with its window closed, the menu next to the clock brings what is asked for', async () => {
    const { waiting, plans } = await app.ask('tray_words');
    expect(waiting).toBe('1 waiting');
    expect(plans.map((plan) => plan.name)).toContain('Claude');
    await app.hide();
    await app.ask('press_tray', { line: 'ais' });
    await app.see('The accounts your agents work with');
    expect(await app.isOpen()).toBe(true);
    await app.ask('press_tray', { line: 'open' });
    await app.opened('permission npm run build');
  });

  walk('if Lacrax dies, its agents go on, and their requests wait for you', async () => {
    const left = await app.place();
    const { id } = (await app.task('permission npm run build', 'permission')).decision;
    await app.crash();
    expect(processesOf(place.folder).join()).toContain('fake-claude');
    app = await open(place, size);
    // The window comes back where it was closed, and what waits is there at the start
    expect(await app.place()).toEqual(left);
    await app.press('permission npm run build');
    await app.opened('permission npm run build');
    const after = (await app.task('permission npm run build', 'permission')).decision;
    expect(after.id).toBe(id);
    await app.decide('Allow');
    expect(ran(await ended('permission npm run build'))).toBe('npm run build');
  });

  walk('Codex works next to Claude, and it too goes on if Lacrax dies', async () => {
    await create('permission npm run lint', 'Codex');
    await app.see('wants to run a command');
    const { decision, folder } = await app.task('permission npm run lint', 'permission');
    await app.crash();
    // The program that stays with it is a copy: Lacrax itself is closed
    expect(processesOf(place.folder).join()).toContain('permission-');
    app = await open(place, size);
    await app.press('permission npm run lint');
    await app.opened('permission npm run lint');
    const after = (await app.task('permission npm run lint', 'permission')).decision;
    expect(after.id).toBe(decision.id);
    expect(ran({ folder })).toBeNull();
    await app.write('Your message', 'only this folder');
    await app.decide('Deny and send');
    await app.see('I did not allow that action. Do this instead: only this folder');
    expect(ran({ folder })).toBeNull();
    await app.write('Your message', 'edit notes.txt');
    await app.decide('Send');
    await app.see('wants to write a file');
    await app.see('+ two');
    await app.decide('Allow');
    await ended('permission npm run lint');
    expect(readFileSync(join(folder, 'notes.txt'), 'utf8')).toBe('one\ntwo\n');
  });

  walk('an agent is built by talking, and does its tasks once the person says yes', async () => {
    await app.press('Search tasks or actions');
    await app.write('Search tasks or actions', 'Create an agent');
    await app.key('Enter');
    await app.see('What takes up your time?');
    await app.write('What you want it for', 'Writes for the shop');
    await app.press('Build the agent');
    await app.see('Do we create Mara?');
    // What would run on its own is there to read, and nothing is on disk until it is approved
    await app.see('npx cspell .');
    expect(existsSync(join(place.home, 'agents'))).toBe(false);
    await app.decide('Create Mara');
    // Created, it is there to ask it for something. How it is, is one step away
    await app.see('What do you ask of Mara?');
    expect(readdirSync(join(place.home, 'agents'))).toHaveLength(1);
    await app.press('Configure');
    await openSheet();
    await app.press('See its files');
    await app.see('Follows the guide');
    await app.press('Back to the chat');
    // From its page, it is already the one who does it
    await create('permission npm run post', '', 'Mara');
    await app.see('Mara wants to run a command');
    await app.decide('Allow');
    expect((await ended('permission npm run post')).agent).not.toBe('');
  });

  walk('its name and its face are changed from its page', async () => {
    await app.press('Mara');
    await app.press('Configure');
    await openSheet();
    await app.press('Change its face');
    await app.press('Face 4');
    await app.press('Beard: the next one');
    await app.see('1 of 2');
    await app.press('Save');
    await app.see('What it does its tasks with');
    await app.press('Name', 3);
    await app.write('Name', 'Vera');
    await app.key('Enter');
    // One right after the other, and neither takes away what the other left
    const look = async () => {
      const [{ name, face }] = (await app.ask('load_state')).agents;
      return `${name} ${face}`;
    };
    await expect.poll(look, { timeout: 20000 }).toMatch(/Vera \S+-3 hair=\d+ glasses=\d beard=1$/);
  });

  walk('a copy of an agent does its tasks at once, and goes without taking the first', async () => {
    const [{ name }] = (await app.ask('load_state')).agents;
    const copy = `${name} 2`;
    await app.menu(name);
    await app.press('Duplicate');
    await app.see(`You are changing how ${copy} is.`);
    expect(readdirSync(join(place.home, 'agents'))).toHaveLength(2);
    // What runs on its own was approved in the first one, and it is the same
    await app.menu(copy);
    await app.press('Ask it for something');
    await app.see(`What do you ask of ${copy}?`);
    await create('permission npm run copy', '', copy);
    await app.see(`${copy} wants to run a command`);
    await app.decide('Allow');
    await ended('permission npm run copy');
    await app.menu(copy);
    await app.press('Delete the agent…');
    await app.press('Delete');
    await expect
      .poll(() => readdirSync(join(place.home, 'agents')), { timeout: 20000 })
      .toHaveLength(1);
  });

  walk(
    'what is dropped on the window goes with the message, and a folder is only read',
    async () => {
      const [brand, notes] = [join(place.folder, 'brand'), join(place.folder, 'notes.txt')];
      mkdirSync(brand);
      writeFileSync(notes, 'of mine');
      await app.press('New chat');
      const payload = { paths: [brand, notes], position: { x: 0, y: 0 } };
      await app.ask('plugin:event|emit', { event: 'tauri://drag-drop', payload });
      await app.see('read only');
      await app.see('notes.txt');
      await app.write('Your message', 'given');
      await app.press('Send');
      // What it was told: it reads there without asking, and to change something it asks
      await app.see('"allow":["Read(//');
      await app.see('"ask":["Edit(//');
      expect(readFileSync(notes, 'utf8')).toBe('of mine');
    },
  );

  walk('without plan left it waits for it, and stops waiting when asked', async () => {
    const inAnHour = Math.round(Date.now() / 1000) + 3600;
    await create(`limit ${inAnHour}`, 'Codex');
    await app.see('Codex reached its 30-day limit');
    await app.decide('Wait until');
    await app.see('Codex has no plan left until');
    await app.decide('Stop waiting');
    await app.see('You stopped it.');
    // The other one goes on as if nothing had happened
    await create('something for Claude', 'Claude');
    await app.see('Got: something for Claude');
  });

  walk('quitting asks first, stops the agents, and they go on another day', async () => {
    const stayOpen = async (stay_open) => {
      const { settings } = await app.ask('load_state');
      await app.ask('save_settings', { settings: { ...settings, stay_open } });
      await app.reload();
    };
    await stayOpen(false);
    await create('permission npm run deploy');
    await app.see('wants to run a command');
    app.pressX();
    await app.see('1 agent is still active');
    expect(processesOf(place.folder).join()).toContain('fake-claude');
    await app.press('Stop and quit');
    await app.ended();
    expect(processesOf(place.folder)).toEqual([]);

    app = await open(place, size);
    await app.press('permission npm run deploy');
    await app.opened('permission npm run deploy');
    await app.see('You stopped it.');
    await app.write('Your message', 'permission npm run again');
    await app.decide('Resume');
    await app.see('wants to run a command');
    await app.decide('Allow');
    expect(ran(await ended('permission npm run deploy'))).toBe('npm run again');
    // With nobody at work there is nothing to ask
    app.pressX();
    await app.ended();
    app = await open(place, size);
    await stayOpen(true);
  });

  walk('stopping an agent leaves nothing running', async () => {
    await create('slow work');
    await app.see('Half wa');
    await app.decide('Stop');
    await app.see('You stopped it.');
    await app.see('Half wa');
    expect(processesOf(place.folder)).toEqual([]);
  });

  walk('when Claude cannot start, it says why', async () => {
    await create('silent failure');
    await app.see('The task stopped');
    await app.see('Invalid API key');
    await app.press('shop');
    await app.see('Stopped in shop');
  });

  walk('what ended is in its project, also after opening it again', async () => {
    await app.quit();
    app = await open(place, size);
    await app.press('shop');
    await app.see('permission rm all');
    await app.press('Search tasks or actions');
    await app.write('Search tasks or actions', 'permission npm test');
    await app.key('Enter');
    await app.press('Ran the tests');
    await app.see('You allowed');
  });

  walk('a project goes only with nobody at work in it, and comes back as it was', async () => {
    const shop = async () => (await app.ask('load_state')).projects[0];
    const { id } = await shop();
    await app.menu('shop');
    await app.press('Change its name');
    await app.insert('My shop');
    await app.key('Enter');
    await expect.poll(async () => (await shop()).name, { timeout: 20000 }).toBe('My shop');
    expect(existsSync(place.repo)).toBe(true);
    await create('permission npm run last');
    await app.see('wants to run a command');
    await app.menu('My shop');
    await app.press('Remove from Lacrax…');
    await app.see('My shop cannot be removed yet');
    await app.press('See its tasks');
    await app.press('permission npm run last');
    await app.decide('Allow');
    await ended('permission npm run last');
    const left = place.picture();
    const { tasks } = await app.ask('load_state');
    await app.menu('My shop');
    await app.press('Remove from Lacrax…');
    await app.see('Your folder stays as it is.');
    await app.press('Remove');
    await app.see('What can I help you with?');
    expect((await app.ask('load_state')).projects).toEqual([]);
    expect(place.picture()).toEqual(left);
    // The same folder brings the same project, with its name and all its tasks
    await app.ask('add_project', { path: place.repo });
    expect(await shop()).toMatchObject({ id, name: 'My shop' });
    expect((await app.ask('load_state')).tasks).toHaveLength(tasks.length);
    await app.ask('rename_project', { project: id, name: 'shop' });
    await app.reload();
    await app.see('What can I help you with?');
  });

  walk('it changes to Spanish without closing', async () => {
    await app.ctrl(',');
    await app.choose('Language', 'es');
    await app.see('Configuración');
    await app.press('Cerrar configuración');
    await app.press('shop');
    await app.see('¿Qué hacemos en shop?');
  });

  walk('no page complained on its own', () => {
    expect(place.complaints).toEqual([]);
  });
});

describe('on a PC without any AI', () => {
  beforeAll(async () => {
    place = newPc(workplace());
    app = await open(place, { width: 1360, height: 860 });
    const { settings } = await app.ask('load_state');
    // The Codex that this machine may have is not looked for
    const change = { language: 'en', check_updates: false, codex: 'C:/nowhere/codex.exe' };
    await app.ask('save_settings', { settings: { ...settings, ...change } });
    await app.reload();
  });
  afterAll(async () => {
    await app?.quit().catch(() => {});
    await clean(place);
  });

  walk('what could not be installed says why, and stays there to try again', async () => {
    const offline = join(place.env.LOCALAPPDATA, 'offline');
    writeFileSync(offline, '');
    await app.see('Which AI do you work with?');
    await app.press('Install Claude Code');
    await app.see('winget install Anthropic.ClaudeCode');
    await app.see('It could not be installed. No connection');
    rmSync(offline);
  });

  walk(
    'one press installs it, opens its window to sign in, and it is ready to answer',
    async () => {
      await app.press('Install Claude Code');
      await app.see('Installing Claude Code');
      await app.see('Sign in, in its window');
      // That window has closed, and nobody touched this one
      await app.see('To begin');
      expect(await app.shows('Sign in')).toBe(false);
      await app.press('Ask something');
      await app.insert('hello');
      await app.press('Send');
      await app.see('Got: Explain this error to me, and how it is fixed: hello');
    },
  );

  walk('without Git a folder is worked in, and with it, gone back to', async () => {
    const letters = join(place.folder, 'letters');
    const read = (name) => readFileSync(join(letters, name), 'utf8');
    mkdirSync(letters);
    writeFileSync(join(letters, 'notes.txt'), 'of mine');
    await app.ask('add_project', { path: letters });
    await prepare(app);
    await create('write first.txt one');
    await app.see('Written');
    await app.see('Git is not on this PC');
    expect(read('first.txt')).toBe('one');
    await app.press('Install Git');
    await app.see('Installing Git');
    await expect.poll(() => app.shows('Installing Git'), { timeout: 20000 }).toBe(false);
    expect(await app.shows('Git is not on this PC')).toBe(false);
    await app.write('Your message', 'write notes.txt other');
    await app.press('Send');
    // Now what it does is told, and the folder has nothing of Lacrax
    await app.see('See the changes');
    expect(read('notes.txt')).toBe('other');
    // The first message was before there was Git, and it says so
    await app.press('Go back to before this message');
    await app.see('Lacrax did not keep how the files were');
    await app.press('Close');
    const { id } = await ended('write first.txt one');
    const asked = await app.ask('conversation', { task: id });
    const { turn } = asked.findLast((x) => x.kind === 'user');
    await app.ask('rewind_task', { task: id, turn });
    expect(read('notes.txt')).toBe('of mine');
    expect(readdirSync(letters).sort()).toEqual(['first.txt', 'notes.txt']);
  });

  walk('nothing of it complained on its own', () => {
    expect(place.complaints).toEqual([]);
  });
});
