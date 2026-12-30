# Review instructions

What a review of this repository looks for. [AGENTS.md](AGENTS.md) holds the rules every change keeps; this file says which mistakes matter most, and which are already known.

## Important

A finding is Important when someone using Lacrax would lose work, control or trust:

- Something runs without the permission that its mode asks for, a mode does more than it says, a permission grants itself, or a failure ends in "allowed".
- A task is lost, starts without its instruction or shows a status that is not the real one.
- A file of the person that no agent changed is written, put back or deleted, a branch moves, or something is committed or uploaded that nobody asked for.
- Lacrax reads or stores a credential, or sends something off the machine.
- A text, path or command that comes from an agent is interpreted instead of shown.
- The person approves something other than what they saw.

Everything else is a Nit, style and naming included. Report five Nits at most.

## Ask of every change

- **What if Lacrax closes right there?** And when it opens again?
- **And with two tasks at once?** Same project, same title, same second.
- **What if the file is half written, or the process is already dead?**
- **Does the test fail without the fix?** And does it clean up the processes and folders it created?

## Evidence

A claim about behavior names the file, the line, and an input that shows it.

## Skip

What CI already checks (types, lint, format, clippy, comments), `Cargo.lock`, `pnpm-lock.yaml`, and changelog entries already published.

## Known and accepted

- What a person saves while an agent runs a command is told as its work: nobody can tell them apart. Going back says which files it moves, and what it puts aside comes back.
- If Lacrax is killed in the instant between opening an agent and writing down its process, it does not know of that agent when it opens again.
- Clicking a Windows notification opens its task only while it is on screen, not later from the notification center.
- Every turn of a very long conversation is in the page, although only what is in sight is laid out.
- What summing up a conversation spends is not in the usage of its task: Claude Code does not say it.
- Enter sends what is written while the list of files that an @ brings has not come yet: it chooses only from a list that is in sight.
- The installer is not signed: Windows warns about an unknown publisher.
