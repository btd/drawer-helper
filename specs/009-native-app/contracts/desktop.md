# Contract: Desktop App, Native

Adds to the contracts of features [006](../../006-projects-in-the-app/contracts/desktop.md) and [007](../../007-pictures-from-models/contracts/desktop.md).

## How the program starts

There is one program. The word after its name decides what it does:

| Started as | By | Result |
| :---- | :---- | :---- |
| `paint-helper` | the icon in the Start menu, the Dock or Applications; a terminal | The window opens. No agent is served |
| `paint-helper mcp` | an agent, as set in its configuration (`plugin/.mcp.json`) | No window. The tools are served over stdin and stdout until the agent closes them. Needs no screen |
| `paint-helper --dock-action <n>` | Windows, for a project chosen at the taskbar icon | The window opens with that project. Not in the help |

- The two do not start, need or stop each other. Each is a process of its own, and an agent starts its own one.
- Both can run at the same time. They share the files in the data folder, so each sees what the other saved.
- `--data-dir <folder>` works with all of them and must be the same for both.
- On Windows, the app leaves the projects at the icon as they are when it runs with `--data-dir`, because the icon always starts with the usual folder. A Mac shows those of the open folder, in the Dock and the menu bar, only while the app runs.
- Packages and icons change only the first and the third way. `paint-helper mcp` stays as it is.

## Dropped or pasted files

A model is a folder or `.stl` files. If there is one among the files, the rest is ignored.

| Place | Pictures | Model |
| :---- | :---- | :---- |
| Projects | New project with them | New project named after it, then Model |
| New project | Added | Named after it if there is no name yet, then Model |
| Project, painting, step, edit project | Added to the project | Model |
| Model | Back, then added | Replaces the shown one |
| Shelf | The first one: measure its colours | No use |
| Refine colours | The first one, if nothing is unsaved | No use |
| Mix a colour | The first one: choose a colour in it | No use |
| Mixing, shopping list | No use | No use |
| While a project is created or a picture of a model is taken | No use | No use |

Message while dragging:

| Use | Text |
| :---- | :---- |
| Measure | Drop the photo to measure its colours |
| Choose a colour | Drop the picture to choose a colour in it |
| Add | Drop to add the picture / Drop to add 3 pictures |
| New project | Drop to start a new project |
| Model | Drop to open the 3D model |
| None | Files cannot be used here |

Pasting shows no message where there is no use.

## Bar

| | Mac | Windows | Linux |
| :---- | :---- | :---- | :---- |
| Window buttons | the system's, left, 84 points of room; none in full screen | ours, right, 46 × 60 points | the system's bar |
| Moves the window | every free place | the name of the place | the system's bar |
| Closing | asks about unsaved measurements, except "Quit" in the Dock's menu | asks | asks |
| Double-click | as set in the system | maximise, restore | the system's bar |

The window buttons on Windows have names for screen readers. As usual there, Tab does not stop at them.

## Keys

| Action | Mac | Windows, Linux |
| :---- | :---- | :---- |
| New project | Cmd+N | Ctrl+N |
| Paste | Cmd+V | Ctrl+V |
| Close, minimise, full screen, hide | Cmd+W, Cmd+M, Ctrl+Cmd+F, Cmd+H | the system's |
| Find, undo, quit | unchanged | unchanged |

## Menu bar (Mac)

| Menu | Entries |
| :---- | :---- |
| Paint Helper | Services, Hide, Hide others, Quit |
| File | New project, Open recent project (up to 8), Close window |
| Edit | Undo, Cut, Copy, Paste, Select all, Find a paint |
| View | Projects, Shelf, Shopping list, Full screen |
| Window | Minimise, Maximise |

Undo and Paste go to the text field if the cursor is in one, as their keys do. An entry that leaves "Refine colours" asks about unsaved measurements first.

## Right-click

| On | Entries |
| :---- | :---- |
| Project in the list | Open, Show in folder |
| Area in the list | Change colour or shape |
