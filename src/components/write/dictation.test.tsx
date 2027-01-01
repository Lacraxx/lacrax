import { act, fireEvent, screen, waitFor, within } from '@testing-library/react';
import { beforeEach, expect, test, vi } from 'vitest';
import type { VoiceInfo } from '@lacrax/lib/api';
import * as microphone from '@lacrax/lib/microphone';
import { account, permission, state, task } from '@lacrax/test/backend';
import { stopClock } from '@lacrax/test/clock';
import { box, inMain, open, start } from '@lacrax/test/window';

vi.mock('@lacrax/lib/microphone', async (load) => ({
  ...(await load<typeof microphone>()),
  openMicrophone: vi.fn(),
  microphones: vi.fn(),
}));

// The one that the person speaks to: what it takes goes out when the test says so
const LOUD = new Float32Array(4).fill(0.5);
let speaks: (samples?: Float32Array) => void;
const closes = vi.fn(() => Promise.resolve());
beforeEach(() => {
  closes.mockClear();
  vi.mocked(microphone.openMicrophone).mockImplementation((_, onSound) => {
    speaks = (samples = LOUD) => act(() => onSound(samples));
    return Promise.resolve({ close: closes });
  });
});

const voice = (change: Partial<VoiceInfo> = {}): VoiceInfo => ({
  stage: 'ready',
  error: null,
  ...change,
});
const accounts = [{ ai: 'claude' as const, account: account(), limits: [] }];
// What another test left written in the same box is not of this one
async function openHome(answers: Record<string, unknown> = {}) {
  const opened = await open({ load_state: state([], { accounts }), ...answers }, false);
  await opened.person.clear(box());
  return opened;
}
const one = state([task('idle', { id: 'one' })], { accounts });
const mic = () => inMain().findByRole('button', { name: 'Dictate' });
const stop = () => inMain().getByRole('button', { name: 'Stop dictating' });
const heard = (sure: string, unsure = '') => ({ sure, unsure });

test('what is said comes out as it is spoken, and read again it is ready to be changed', async () => {
  const { rust, person } = await openHome({ stop_listening: 'What does an index do in SQL?' });
  await person.type(box(), 'Tell me:');
  await person.click(await mic());
  await waitFor(() => expect(rust.asked('listen')).toEqual([{ language: 'en', names: ['shop'] }]));
  // Its place is for the wave: what is chosen for the message comes back at the end
  expect(start().queryByRole('button', { name: /^Model/ })).toBeNull();
  expect(start().queryByRole('textbox')).toBeNull();
  speaks();
  await waitFor(() => expect(rust.asked('hear')).toHaveLength(1));

  await rust.tell('heard', heard('What does an index ', 'do in ese cue el'));
  expect(start().getByText('Tell me: What does an index')).toBeTruthy();
  // It can still change, and it looks like it
  expect(start().getByText('do in ese cue el').className).toBe('muted');

  await person.click(stop());
  await waitFor(() => expect(box().value).toBe('Tell me: What does an index do in SQL?'));
  expect(closes).toHaveBeenCalled();
  expect(document.activeElement).toBe(box());
  expect(box().selectionStart).toBe(box().value.length);
  // Nothing is ever sent by itself
  expect(rust.asked('create_task')).toEqual([]);
});

test('Enter sends it while the person speaks, once it is all written down', async () => {
  let ends: (text: string) => void = () => {};
  const { rust, person } = await open({
    load_state: one,
    stop_listening: () => new Promise<string>((done) => (ends = done)),
  });
  await person.click(await mic());
  await rust.tell('heard', heard('Now in', ' blu'));
  await person.keyboard('{Enter}');
  // What was heard stays in sight, with nothing that says that it waits
  await waitFor(() => expect(rust.asked('stop_listening')).toHaveLength(1));
  expect(inMain().getByText('Now in blu', { selector: 'div' })).toBeTruthy();
  expect(inMain().queryByText(/…$/)).toBeNull();
  expect(rust.asked('send_message')).toEqual([]);
  await act(async () => ends('Now in blue'));
  await waitFor(() => expect(rust.asked('send_message')).toHaveLength(1));
  expect(rust.asked('send_message')[0]).toMatchObject({ prompt: { text: 'Now in blue' } });
});

test('Escape leaves the box as it was before speaking', async () => {
  const { rust, person } = await openHome();
  await person.type(box(), 'Hello');
  await person.keyboard('{Control>}m{/Control}');
  await rust.tell('heard', heard('and something else'));
  await person.keyboard('{Escape}');
  expect(box().value).toBe('Hello');
  await waitFor(() => expect(rust.asked('forget_listening')).toHaveLength(1));
  expect(rust.asked('stop_listening')).toEqual([]);
  // What was still on its way is of nobody
  await rust.tell('heard', heard('late'));
  expect(box().value).toBe('Hello');
});

test('the same keys begin and end it', async () => {
  const { rust, person } = await openHome({ stop_listening: 'One thing' });
  await mic();
  await person.keyboard('{Control>}m{/Control}');
  await waitFor(() => expect(rust.asked('listen')).toHaveLength(1));
  await person.keyboard('{Control>}m{/Control}');
  await waitFor(() => expect(box().value).toBe('One thing'));
});

test('with no microphone, or without leave to use it, it says what to do', async () => {
  const none = (name: string) =>
    vi.mocked(microphone.openMicrophone).mockRejectedValueOnce(new DOMException('no', name));
  const { rust, person } = await openHome();
  none('NotFoundError');
  await person.click(await mic());
  expect(await start().findByText('There is no microphone')).toBeTruthy();
  expect(box()).toBeTruthy();
  none('NotAllowedError');
  await person.click(start().getByRole('button', { name: 'Try again' }));
  const blocked = 'Windows does not let Lacrax use the microphone';
  expect(await start().findByText(blocked)).toBeTruthy();
  await person.click(start().getByRole('button', { name: 'Open that page' }));
  expect(rust.asked('open_microphone_settings')).toHaveLength(1);
  await person.click(start().getByRole('button', { name: 'Try again' }));
  expect(await start().findByText('Listening')).toBeTruthy();
});

test('one that does not hear the person says so, and another can be chosen', async () => {
  vi.mocked(microphone.microphones).mockResolvedValue([
    { id: '', name: 'Default' },
    { id: 'usb', name: 'USB microphone' },
  ]);
  const { rust, person } = await openHome();
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await person.click(await mic());
  speaks(new Float32Array(4));
  await act(() => vi.advanceTimersByTimeAsync(4100));
  vi.useRealTimers();
  expect(await start().findByText('I cannot hear you.')).toBeTruthy();
  await person.click(start().getByRole('button', { name: 'Change microphone' }));
  await person.click(await start().findByRole('menuitemradio', { name: /USB microphone/ }));
  expect(rust.asked('save_settings').at(-1)).toMatchObject({ settings: { microphone: 'usb' } });
  // As soon as it hears something, it stops saying it
  await rust.tell('heard', heard('Hello'));
  expect(start().queryByText('I cannot hear you.')).toBeNull();
});

test('pressed before the voice is here, it hears the person all the same', async () => {
  let ends: (text: string) => void = () => {};
  const { rust, person } = await openHome({
    voice_info: voice({ stage: 'coming' }),
    stop_listening: () => new Promise<string>((done) => (ends = done)),
  });
  await person.click(await mic());
  // The wave is there at once, and what is said goes to who keeps it
  expect(start().getByText('Listening')).toBeTruthy();
  await waitFor(() => expect(rust.asked('listen')).toHaveLength(1));
  speaks();
  await waitFor(() => expect(rust.asked('hear')).toHaveLength(1));
  await person.click(stop());
  expect(closes).toHaveBeenCalled();
  // With not a word yet, it says that they are on their way
  expect(await start().findByText('Writing down what you said…')).toBeTruthy();
  await waitFor(() => expect(rust.asked('stop_listening')).toHaveLength(1));
  await act(async () => ends('What time is it?'));
  await waitFor(() => expect(box().value).toBe('What time is it?'));
});

test('whoever does not want to wait for the last words leaves them, and they never come', async () => {
  let ends: (text: string) => void = () => {};
  const { rust, person } = await openHome({
    stop_listening: () => new Promise<string>((done) => (ends = done)),
  });
  await person.type(box(), 'Hello');
  await person.click(await mic());
  await person.click(stop());
  await waitFor(() => expect(rust.asked('stop_listening')).toHaveLength(1));
  await person.keyboard('{Escape}');
  expect(box().value).toBe('Hello');
  expect(rust.asked('forget_listening')).toHaveLength(1);
  await act(async () => ends('late'));
  expect(box().value).toBe('Hello');
});

test('if the voice cannot come, or falls, it is told, and what was heard stays', async () => {
  const { rust, person } = await openHome({ voice_info: voice({ stage: 'missing' }) });
  await person.click(await mic());
  await waitFor(() => expect(rust.asked('listen')).toHaveLength(1));
  const error = { reason: 'voice_not_brought' as const, detail: 'No connection' };
  await rust.tell('voice', voice({ stage: 'missing', error }));
  expect(await start().findByText('You cannot dictate right now')).toBeTruthy();
  expect(start().getByText(/could not be brought.*No connection/)).toBeTruthy();

  await rust.tell('voice', voice());
  await person.click(start().getByRole('button', { name: 'Try again' }));
  await rust.tell('heard', heard('Half of it'));
  await rust.tell('voice', voice({ error: { reason: 'voice_failed', detail: '' } }));
  expect(await start().findByText(/stopped hearing you/)).toBeTruthy();
  expect(box().value).toBe('Half of it');
});

test('where there is no voice, there is no microphone either', async () => {
  await openHome({ voice_info: voice({ stage: 'none' }) });
  expect(box()).toBeTruthy();
  await waitFor(() => expect(screen.queryByRole('button', { name: 'Dictate' })).toBeNull());
});

test('speaking to a task closes its context, and leaving it lets the microphone go', async () => {
  const context = { used: 58_000, limit: 400_000, most: 1_000_000, parts: [] };
  const { rust, person } = await open({ load_state: one, context });
  await person.click(await inMain().findByRole('button', { name: /^Context/ }));
  await person.click(await mic());
  expect(inMain().queryByRole('button', { name: 'Compact now' })).toBeNull();
  await waitFor(() => expect(rust.asked('listen')).toHaveLength(1));
  await person.click(
    within(screen.getByRole('complementary')).getByRole('button', { name: /New chat/ }),
  );
  await waitFor(() => expect(closes).toHaveBeenCalled());
  expect(rust.asked('forget_listening')).toHaveLength(1);
});

test('a microphone that opens when nobody is there any more is let go at once', async () => {
  let opens = () => {};
  vi.mocked(microphone.openMicrophone).mockImplementation(
    () => new Promise((done) => (opens = () => done({ close: closes }))),
  );
  const { rust, person } = await open({ load_state: one });
  await person.click(await mic());
  const side = within(screen.getByRole('complementary'));
  await person.click(side.getByRole('button', { name: /New chat/ }));
  await waitFor(() => expect(rust.asked('forget_listening')).toHaveLength(1));
  await act(async () => opens());
  expect(closes).toHaveBeenCalled();
});

test('closing the window turns the microphone off, and what was said stays', async () => {
  const { rust, person } = await openHome({ stop_listening: 'Up to here' });
  await person.click(await mic());
  await rust.tell('heard', heard('Up to'));
  await rust.tell('hidden');
  await waitFor(() => expect(closes).toHaveBeenCalled());
  await waitFor(() => expect(box().value).toBe('Up to here'));
});

test('a key pressed in a menu or on another button is of that one, also while speaking', async () => {
  vi.mocked(microphone.microphones).mockResolvedValue([{ id: 'usb', name: 'USB microphone' }]);
  const { rust, person } = await open({ load_state: one });
  vi.useFakeTimers({ shouldAdvanceTime: true });
  await person.click(await mic());
  speaks(new Float32Array(4));
  await act(() => vi.advanceTimersByTimeAsync(4100));
  vi.useRealTimers();
  await rust.tell('heard', heard(''));
  await waitFor(() => expect(inMain().queryByText('I cannot hear you.')).toBeNull());
  // Only the bar has its own: with the focus there, Enter sends
  const more = inMain().getByRole('button', { name: /^Attach/ });
  more.focus();
  await person.keyboard('{Enter}');
  expect(rust.asked('stop_listening')).toEqual([]);
  stop().focus();
  await person.keyboard('{Enter}');
  await waitFor(() => expect(rust.asked('stop_listening')).toHaveLength(1));
});

test('the voice opens when the person goes to write, and not when its page opens', async () => {
  const { rust, person } = await open({ load_state: state([], { accounts }) }, false);
  await mic();
  expect(document.activeElement).toBe(box());
  expect(rust.asked('prepare_voice')).toEqual([]);
  const clock = stopClock();
  await person.type(box(), 'Hello');
  // Once, and not with each letter
  expect(rust.asked('prepare_voice')).toHaveLength(1);
  clock.pass(60_000);
  await person.type(box(), ', and what else');
  expect(rust.asked('prepare_voice')).toHaveLength(2);
});

test('while the person speaks to one at work, the button is the one that sends', async () => {
  const at = state([task('running', { id: 'spoken' })], { accounts });
  const { rust, person } = await open({ load_state: at });
  expect(await inMain().findByRole('button', { name: 'Stop' })).toBeTruthy();
  await person.click(await mic());
  expect(inMain().queryByRole('button', { name: 'Stop' })).toBeNull();
  expect(inMain().getByRole<HTMLButtonElement>('button', { name: 'Send' }).disabled).toBe(true);
  await rust.tell('heard', heard('Also the README'));
  expect(inMain().getByRole<HTMLButtonElement>('button', { name: 'Send' }).disabled).toBe(false);
});

test('what is written in another field is of that field, also while speaking', async () => {
  const { rust, person } = await open({ load_state: one });
  await person.click(await mic());
  await rust.tell('heard', heard('Half of it'));
  const comment = document.body.appendChild(document.createElement('textarea'));
  comment.focus();
  await person.keyboard('one{Enter}two{Escape}');
  expect(comment.value).toBe('one\ntwo');
  comment.remove();
  expect(rust.asked('stop_listening')).toEqual([]);
  expect(rust.asked('forget_listening')).toEqual([]);
});

test('a key that is held does it once: what was written is not sent on beginning', async () => {
  const { rust, person } = await open({ load_state: one });
  await person.type(box(), 'Half written');
  await person.click(await mic());
  await waitFor(() => expect(rust.asked('listen')).toHaveLength(1));
  fireEvent.keyDown(stop(), { key: 'Enter', repeat: true });
  expect(inMain().getByText('Listening')).toBeTruthy();
  expect(rust.asked('stop_listening')).toEqual([]);
});

test('a message is not sent if it has come to mean something else meanwhile', async () => {
  let ends: (text: string) => void = () => {};
  const { rust, person } = await open({
    load_state: state([task('running', { id: 'late' })], { accounts }),
    stop_listening: () => new Promise<string>((done) => (ends = done)),
  });
  await person.click(await mic());
  await rust.tell('heard', heard('Also the README'));
  await person.keyboard('{Enter}');
  // Its agent asks for something, and sending would now deny it
  rust.answer('load_state', state([permission({ id: 'late' })], { accounts }));
  await rust.tell('tasks');
  expect(await inMain().findByRole('button', { name: 'Deny and send' })).toBeTruthy();
  await new Promise((done) => setTimeout(done, 800));
  await act(async () => ends('Also the README'));
  await waitFor(() => expect(box().value).toBe('Also the README'));
  expect(rust.asked('')).toEqual([]);
});
