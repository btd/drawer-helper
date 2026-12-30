# Feature Specification: Native App

**Created**: 2026-12-30

**Status**: Draft

**Input**: "I am more curious how to make app a bit more native to OS main focus win and mac for now." "Yes, start with the real app setup and file
drop." "I would merge 3 first part also, it looks nicer" (the title bar). "In general we can look on lib and see what other useful features worth to enable."
"Yes, A and B" (paste a picture, show the project folder). "C we can look after, but if it is small we can include" (right-click menus).

## User Scenarios & Testing *(mandatory)*

### User Story 1 - Start it like any other app (Priority: P1)

The user wants to paint. They open Paint Helper from the Start menu on Windows, or from Applications on a Mac, and recognise it by its icon. Today it is a
program file without an icon, and on Windows a black console window shows up first.

**Why this priority**: It is the first thing the user meets each time, and the user works mainly on Windows.

**Independent Test**: Install it on one Windows PC and one Mac, start it from the system, and look for the icon and for any other window.

**Acceptance Scenarios**:

1. **Given** the Windows package, **When** the user runs its installer once, **Then** "Paint Helper" is in the Start menu with its icon, without administrator rights.
2. **Given** an up-to-date Windows 11 (24H2 or later), **When** the user starts the app, **Then** only its own window appears.
3. **Given** the Mac app in Applications, **When** the user starts it, **Then** it has its icon and name in the Dock and in the app switcher.
4. **Given** a newer build, **When** the user installs it again, **Then** it replaces the old one, and paints and projects stay.
5. **Given** an agent that uses the same program, **When** the app is installed or updated, **Then** the agent's access works as before.

---

### User Story 2 - Drop files onto the window (Priority: P1)

The user has a folder with a miniature's renders and STL files open. They drag a render or the folder onto the window, instead of finding it again in a file dialog.

**Why this priority**: Every project starts with files, and the user already has them on screen.

**Independent Test**: At each place of the app, drag a picture and a model folder over the window, read what it offers, and drop them.

**Acceptance Scenarios**:

1. **Given** files dragged over the window, **When** they have not been dropped yet, **Then** the window says what will happen with them at this place.
2. **Given** the list of projects, **When** pictures are dropped, **Then** a new project is started with them and asks for a name.
3. **Given** the list of projects, **When** a model folder or STL files are dropped, **Then** a new project named after the model is started and shows the model.
4. **Given** an open project, **When** pictures or a model are dropped, **Then** the pictures are added to it, or the model is shown to take pictures of.
5. **Given** the shelf, **When** a photo is dropped, **Then** it is opened to measure its colours. **Given** "Mix a colour", **Then** it is opened to choose a colour in it.
6. **Given** a place where files have no use, or measurements that are not saved, **When** files are dragged over it, **Then** the window says so, and dropping changes nothing.
7. **Given** a file that is not a picture or cannot be read, **When** it is dropped, **Then** the same message appears as after choosing it in the dialog.

---

### User Story 3 - One bar instead of two (Priority: P2)

The user sees one bar at the top. It has the name of the place, the app's buttons, and the window buttons where the system usually has them.

**Why this priority**: It gives more room to the picture and looks like a modern app, but nothing depends on it.

**Independent Test**: Move, minimise, maximise, restore and close the window using only the bar, on both systems and at the smallest width.

**Acceptance Scenarios**:

1. **Given** a Mac, **When** the window is shown, **Then** the three round buttons are at the left end of the bar and cover nothing. In full screen their room is used.
2. **Given** Windows, **When** the window is shown, **Then** minimise, maximise or restore, and close are at the right end, and close is red under the mouse.
3. **Given** either system, **When** the user drags the name in the bar, **Then** the window moves. A double-click does what the system does with a title bar.
4. **Given** measurements that are not saved, **When** the user closes the window with any of these buttons, **Then** the app asks first, as it does today.
5. **Given** the smallest window, **When** the bar needs two rows, **Then** the window buttons stay in the corner and no control is covered.

---

### User Story 4 - Go straight to a project (Priority: P2)

The user goes on with the miniature from yesterday. They right-click the icon in the taskbar or the Dock and choose the project.

**Why this priority**: It saves two steps each time. The app already opens the last project, so it helps mostly with several projects.

**Independent Test**: With three projects, choose each one from the icon, and on a Mac also from the menu bar.

**Acceptance Scenarios**:

1. **Given** saved projects, **When** the user right-clicks the icon, **Then** up to 8 projects are offered by name, and choosing one opens it.
2. **Given** a Mac, **When** the app is in front, **Then** the menu bar has File, Edit, View and Window, in the language of the app, with the usual keys.
3. **Given** the cursor in a text field, **When** the user chooses Undo in the menu, **Then** the text changes back, not the project.
4. **Given** the agent has changed the order of projects since the app was closed, **When** the user chooses a name, **Then** the project with that name opens.

---

### User Story 5 - Paste a picture (Priority: P2)

The user finds a render in the browser or in a chat, copies it, and pastes it into the app. Today they save it to a file first and then find that file.

**Why this priority**: It removes a detour, but dropping and choosing files work without it.

**Independent Test**: Copy a picture in a browser, paste it in the list of projects and in an open project.

**Acceptance Scenarios**:

1. **Given** a copied picture, **When** the user pastes it, **Then** the app does the same as if a file with it was dropped at this place.
2. **Given** picture or model files copied in the system's file window, **When** the user pastes them, **Then** the same happens as if they were dropped.
3. **Given** the cursor in a text field, **When** the user pastes text, **Then** the text goes into the field. **When** only a picture was copied, **Then** the picture is used.
4. **Given** the same picture was pasted before, **When** it is pasted again, **Then** the app says that it is there already.
5. **Given** nothing usable was copied, or pictures have no use at this place, **When** the user pastes, **Then** nothing changes.

---

### User Story 6 - Get to the files of a project (Priority: P3)

The user wants a picture of a project outside of the app, for example to send it to an agent. They open the project's folder from the app.

**Why this priority**: Small and rarely needed, but the folder is hard to find otherwise.

**Independent Test**: Press "Show in folder" while editing a project, on both systems.

**Acceptance Scenarios**:

1. **Given** the page to edit a project, **When** the user presses "Show in folder", **Then** the system's file window shows the folder with its pictures.

---

### User Story 7 - Right-click (Priority: P3)

The user right-clicks a project or an area and finds there what they can do with it. Removing an area stays inside the area, where the user sees what is removed.

**Why this priority**: Every action is there without it. It is built last, and left out if it turns out not to be small.

**Independent Test**: Right-click a project in the list and an area in the list of an open project.

**Acceptance Scenarios**:

1. **Given** the list of projects, **When** the user right-clicks one, **Then** the system's own menu offers "Open" and "Show in folder".
2. **Given** the list of areas, **When** the user right-clicks one, **Then** the menu offers "Change colour or shape", with the same result as the button.

### Edge Cases

- A project offered at the icon was deleted: the app opens and says that it is gone, as it does for the last project.
- The app is open on Windows and a project is chosen at the icon: a second window opens. Both use the same data, as the app and the agent do now.
- Pictures and a model are dropped together: the model is opened, because it is the rarer and larger choice.
- The model's folder is only called "STL": the project takes the name of the folder above it. If that name is used, it gets a number.
- A copied picture has a text with it, such as its address: outside of a text field the picture is used, inside it the text.
- A pasted picture has no file name: it is called "Pasted picture", with a number if needed.
- The files are dragged out again without dropping: nothing changes, and the message disappears.
- "Quit" in the Dock's menu of a Mac, or logging out: the system closes the app without a question, as today. Measurements that are not saved are lost.
- Windows before 11 24H2: a console window can still show for a moment.
- Linux keeps the system's own title bar. Dropping files works there where the system supports it.

## UX

- While files are dragged, a frame and one sentence with an icon cover the window. The sentence names the result, such as "Drop to open the 3D model".
- While a pasted picture is read, the same waiting message is shown as for a chosen file. If it cannot be read, the same message appears as for a damaged file.
- The Windows installer says in one line that the app is installed and where, or what went wrong and what to do. It is in English only, because it runs before a language is chosen.
- The icon is a drop of paint in shadow, base and highlight, on the dark ground of the app.
- Colours, sizes and buttons inside the window stay as they are. Window buttons are at least 36 points in both directions.
- New texts in the app are in English and Russian.

### Parity

| In the app | For the agent |
|------------|---------------|
| Drop pictures into a new or open project | `project_save`, `project_update` with files (there already) |
| Drop a model | `project_picture` of a model (there already) |
| Drop a photo to measure | `swatch_measure` (there already) |
| Drop a picture to choose a colour | `recipe_find`, `reference_plan` (there already) |
| Paste a picture | The same tools, with the file of the picture (there already) |
| Show the folder of a project | `project_open` names the files (there already) |
| Right-click menus | Repeat actions that are there already |
| Open a recent project | `project_list`, `project_open` (there already) |
| Icon, menus, title bar, window | Only about the window, so there is no counterpart |

## Requirements *(mandatory)*

### Functional Requirements

- **FR-001**: The app MUST have its own icon wherever the system shows it: file, window, taskbar, Start menu, Dock and app switcher.
- **FR-002**: There MUST be a Windows package whose installer adds the app to the Start menu for the current user, and a Mac app that can be moved to Applications.
- **FR-003**: Starting the app from the system MUST NOT show a console window on Windows 11 24H2 or later.
- **FR-004**: The installed program MUST still serve an agent, from Windows and from WSL. There MUST be one program for both.
- **FR-005**: Installing or updating MUST NOT change paints, projects or measurements.
- **FR-006**: Every place that takes files through a dialog MUST also take them by dropping, with the same result and the same messages.
- **FR-007**: While files are over the window, it MUST say what dropping them does at this place, or that they cannot be used.
- **FR-008**: Dropping MUST NOT discard anything that is not saved.
- **FR-009**: The original files MUST only be read.
- **FR-010**: On Windows and Mac, the top bar MUST take the place of the title bar, with the system's usual window buttons and behaviour.
- **FR-011**: Closing with the window buttons, the app's menu or its keys MUST keep today's question about measurements that are not saved.
- **FR-012**: The system's menu at the icon MUST offer up to 8 projects, unfinished ones first and then the newest change first. The name shown MUST be the project that opens. On Windows, which keeps the list while the app is closed, a start with another data folder MUST NOT change it.
- **FR-013**: On a Mac, the menu bar MUST offer the app's main actions and the usual text actions, and follow a change of language.
- **FR-014**: Everything MUST stay reachable with the keyboard.
- **FR-015**: Pasting a picture or files MUST do the same as dropping them at this place. In a text field, text MUST go first.
- **FR-016**: A pasted picture MUST be kept with the project like any other. If it is not used, nothing of it MUST stay after the app is closed. After a crash it can stay in the system's temporary folder.
- **FR-017**: The app MUST show the folder of a project in the system's file window.
- **FR-018**: Right-click menus MUST only repeat actions that are also buttons.

## Success Criteria *(mandatory)*

### Measurable Outcomes

- **SC-001**: After installing, the user starts the app from the system in at most 2 clicks or by typing its name.
- **SC-002**: From a folder that is open on screen, a new project with a render needs one drag, a name and one press.
- **SC-003**: Another project is opened from the icon with 2 clicks.
- **SC-004**: At all places of the app, what the window says before a drop is what happens after it.
- **SC-005**: The top of the window takes one bar of 60 points when it is wide enough, where it took two bars before.
- **SC-006**: A picture in the browser is in an open project after copying and pasting, without saving a file.
- **SC-007**: All existing checks of the app and of the agent's access still pass.

## Assumptions

- The main systems are Windows and Mac. Linux only must not get worse.
- There is no paid certificate. Windows can warn the first time, and the Mac app is meant for the Mac it was built on.
- The owner tries the Windows app, because no Windows computer is available while it is built.
- After an update the program is rebuilt everywhere, as the README says already: older ones cannot read the new list of recent projects.
- Not part of this: automatic updates, opening projects by double-clicking files, a see-through window, system notifications, dragging pictures out of the app, and native controls inside the window.
