# AGENTS.md

## Project Context

This project builds a new focus timer app from scratch. The app is based on the
Pomodoro technique. The project name is **Pomotrax**.

## Project Scope

- **Target system: Windows.** If an app or a feature does not work on Windows,
  leave it out.
- **We study both open-source and closed-source apps.** Use open-source apps to
  learn how they are built. Use closed-source apps to learn what users want.
- **The timer must always be there.** The focus timer is the core of our app.
  Extra features are good, but they are a bonus. They are not the core.
- **Compare on three tests:** speed, convenience, and RAM use. For each
  competitor, measure or find:
  - **Speed:** time to start the app, time to start a timer, and how fast the
    buttons respond.
  - **Convenience:** how many clicks or key presses one Pomodoro needs. How
    easy it is to set lengths, see the timer, and pause or skip.
  - **RAM use:** memory used while the app sits idle, and while a timer runs.
    Compare desktop apps with browser tabs.

The project starts with no code. Every decision must be made on purpose.

## Agent Rules

### 1. Do not assume. Research and tell.

- Never guess. If a fact is not in the project files, research it first.
- Use the web or the codebase to check facts. Then tell the user what you found.
- Say where the fact came from.
- If the research is not clear, say so.

### 2. Always ask before you build.

- Do not write or change code until the user confirms the plan.
- Ask clear questions before you start a task.
- List the options and give a short reason for each option.
- If the request is not clear, ask. Do not fill the gaps yourself.

### 3. Think before you write.

- Plan the change before you edit a file.
- Explain the plan in one or two short sentences.
- Use the smallest solution that meets the goal.
- If less code can do the same work, write less code.
- Prefer clear code over clever code.

### 4. Write good and efficient code.

- Follow the conventions already in the project.
- Use a library only if the project already uses it.
- Do not add features that were not asked for.
- Keep the code up to date. Check the current version and API of a library
  before you use it. Do not copy old examples from memory.
- Write code that is easy to read. Use clear names and small functions.
- Add a comment only where the code is not clear by itself (for example a
  timer rule or a Windows workaround). Explain why, not what. Do not add
  comments that repeat the code.
- Check each change with the smallest useful check: one build, one type check,
  or one focused test.
- During edits and fast iteration, use `cargo test` and `cargo build` (dev);
  run `cargo build --release` and check `target\release\pomotrax.exe` at
  milestones, before commits, or when measuring RAM/startup.
- If a check fails, fix the cause. Do not hide the error.

### 5. Report what you did.

- Tell the user what you changed and what you checked.
- If you could not check something, say so.
- Do not say something works if you did not see it work.

## Working Order

Follow these steps in order. Do not skip a step.

1. **Understand the goal.** Ask the user what the app must do, who uses it, and
   which platforms it must run on. Write the goal in the project docs.
2. **Study the competitors.** Research open-source and paid focus timers, such
   as Super Productivity, Pomatez, Pomotroid, Flowkeeper, wnr and YAPA-2.
   List their features, platforms, licenses and weak points. Keep the list in
   the project docs.
3. **Define our scope.** Compare the competitor features with our goal. Pick
   what we build first and what we leave out. Get the user's agreement.
4. **Design the architecture.** Choose the platform, the language and the
   structure. Keep it simple. Write the design in the project docs.
5. **Make the plan.** Break the work into small steps with a clear result for
   each step. Get the user's agreement.
6. **Build.** Only after steps 1 to 5 are agreed. Follow the rules above.

## Docs

Keep these files in the project as the work goes on:

- `docs/decisions.md` — the decisions and their reasons
- `docs/goal.md` — the goal and the users
- `docs/competitors.md` — competitor index; one file per app in
  `docs/competitors/`
- `docs/scope.md` — what we build and what we leave out
- `docs/architecture.md` — the design
- `docs/plan.md` — the steps
