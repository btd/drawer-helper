# Paint Helper Constitution

## Core Principles

### I. Show, Don't Ask to Imagine

The user chooses by recognising finished visual options, never by picturing a result mentally.

- Colour choices MUST be presented as ready-made variants in context: a recoloured photo of the
  actual model, an A/B grid (2x3 or 3x3), or a volume preview on a sphere or cylinder.
- The UI MUST NOT offer manual colour sliders (HSL, RGB or similar) as a way to choose a colour.
- Scheme previews MUST show zones in their approximate area proportions (for example 60/30/10),
  never as equal-sized squares, and MUST include a greyscale copy for checking contrast.
- Photo recolouring MUST preserve the lightness of the source photo for zone colours, so folds,
  highlights and shadows stay visible. Planned highlights and effects MAY change it.

**Rationale**: the user cannot visualise colour or composition mentally. A feature that depends on
imagining the outcome is unusable, however accurate it is.

### II. The Real Shelf Is the Boundary

- Recipes MUST use only paints marked as owned.
- When the shelf cannot reach a target well, the tool MUST say when buying a paint makes more sense
  than mixing, and MUST name the specific paint. It MUST NOT suggest a purchase when a good mix exists,
  unless the user asks.
- Unowned paints MUST be labelled as not owned wherever they appear.
- Every paint MUST have a product type, such as matte, satin, metallic, wash, primer or varnish.
- Only matte and satin paints MAY enter ordinary pigment mixing recipes. Every other product type is
  excluded.

**Rationale**: a recipe that needs a missing pot or an incompatible product cannot be painted.
Mixing past the point where a new pot is the better answer wastes paint and time.

### III. Whole-Drop Recipes

- Proportions MUST be whole drops, with at most 6 drops and at most 3 paints in total.
- Ratios MUST be reduced to lowest terms (1:1, not 2:2).
- All paints of a recipe MUST be of one series, which is a maker and its range.
- A 3-paint recipe MUST be offered only when it beats the best option using fewer paints by a
  clearly visible delta E00 margin. That margin MUST be one named value, set from tests with real
  paint and recorded in the feature plan.

**Rationale**: the recipe is mixed by hand on a palette. Fractional or needlessly complex mixes
cannot be repeated reliably.

### IV. One Core, Thin Clients

- All domain logic (data models, validation, mixing, solving, calibration, purchase checks, photo
  compositing, preview image rendering, reference analysis, print card generation) MUST live in
  a core library that MUST NOT depend on GUI or MCP code.
- The MCP server and the desktop app MUST call the core and MUST NOT reimplement its logic. The
  desktop app owns only windows, input handling and drawing core results on screen.
- The product MUST ship as one executable with two modes: desktop, and headless for MCP. Headless mode
  MUST NOT initialise the GUI or require a display.
- A build without GUI dependencies MAY be offered from the same source. It MUST expose the same MCP
  tools, resources and prompts as the full build.

**Rationale**: the agent and the desktop app must give the same answer to the same question.
One executable keeps both on the same version.

### V. Local Files Are the Source of Truth

- Application data MUST be stored in local, human-readable JSON, YAML or Markdown files.
- Both clients MUST read and write the same files through the core.
- The application MUST NOT require a cloud backend, a database or a Node/npm runtime.
- A client MUST NOT silently overwrite changes made by another. It MUST detect them and reload or
  report a conflict.
- Invalid data MUST produce an error naming the file and the problem. It MUST NOT be silently
  dropped or replaced.

**Rationale**: the data stays inspectable, editable by hand and usable offline.

### VI. Honest Predictions

- Every recipe MUST report its predicted colour and its delta E00 from the target through MCP. The desktop app MUST
  show the predicted colour. It MAY leave out the number, but MUST say in words when the difference matters.
- When the shelf cannot reach a target, the result MUST say so explicitly, and the desktop app MUST
  show the target next to the best available mix.
- Chart colour and calibrated colour MUST be stored separately. Calibration MUST NOT overwrite the
  chart value.
- Calibration MUST use dry swatches corrected against a neutral grey reference.
- The tool MUST present its output as a way to narrow choices. The final decision is a dry physical
  swatch checked under the working light.

**Rationale**: the mixing model is an approximation of real acrylic paint. Hiding its error wastes
paint and time.

### VII. The App and the Agent Can Do the Same

- Everything a user can accomplish in the desktop app, an agent MUST be able to accomplish through
  MCP, without the desktop app running. Parity covers outcomes, not gestures: a mask painted with a
  brush in the app may be supplied as a file or shape through MCP.
- Everything an agent can accomplish through MCP, a user MUST be able to accomplish in the desktop app,
  without an agent. Where the agent relies on understanding a picture or a sentence, the app MUST offer
  another way to the same outcome, such as pointing at an area.
- What is missing on one side MUST be listed in the feature's spec, with the feature that adds it.
- A feature MUST NOT ship in the desktop app before its MCP access is available. It MAY ship in MCP
  first.
- Visual results (recoloured photos, A/B grids, previews, greyscale copies) MUST be available
  through MCP as images, not only as colour codes or text.
- Work saved by one client MUST be readable and editable by the other.
- Purely presentational actions, such as resizing a window or scrolling, are exempt.

**Rationale**: both are equal ways to use the tool. A feature that only one of them has splits the
workflow and leaves the user or the agent unable to finish the job.

### VIII. Every Feature Has Designed UX

- Every feature spec MUST describe its UX before implementation: the user's situation and goal, the
  shortest path to the result, what is shown at each step, and the empty, loading and error states.
- This applies to both interfaces. For MCP, the spec MUST cover tool names and descriptions, inputs,
  defaults, the form of the result, and errors that tell the agent how to correct the call.
- Features MUST offer sensible defaults and MUST NOT ask for information the tool already has.
- Desktop interactions MUST NOT depend on fine pointer precision, and edits MUST be undoable.
- A feature whose UX has not been described and checked against its spec is not done.

**Rationale**: the tool is used at a painting desk, with attention and hands on the model. Correct
calculations have no value if getting to them is awkward.

## Technical Constraints

- **Language**: application code MUST be Rust on stable, in one Cargo workspace. OpenSCAD is
  allowed only for the separate 3D-printing track.
- **Pigment mixing**: the engine MUST sit behind the `PigmentMixer` trait so it can be replaced.
  `mixbox` MUST NOT be used, because its CC BY-NC 4.0 licence restricts use to non-commercial.
- **MCP transport**: the server MUST support `stdio`. In this mode stdout carries only JSON-RPC, and
  all logs MUST go to stderr.
- **MCP errors**: business errors (for example an unknown paint code) MUST be returned as tool
  results marked as errors, so the agent can correct its call. Protocol errors are reserved for
  requests the server cannot route or process.
- **MCP features**: the deprecated `roots`, `sampling` and protocol `logging` MUST NOT be used.

Other technology choices, including the GUI framework, crate layout, print format and dependency
versions, belong in feature plans, not in this document.

## Development Workflow and Quality Gates

- Work MUST be delivered in increments that are usable on their own.
- Every feature spec MUST list each user action with the MCP tool, resource or prompt that achieves
  the same outcome, and each outcome of an MCP tool with the way to it in the desktop app. A missing
  entry blocks the feature.
- Workspace structure, data schemas and MCP contracts MUST be confirmed by the project owner before
  code that depends on them is written.
- Core rules in Principles II and III MUST be covered by automated tests, including product type
  filtering, the drop limit and the 3-paint margin.
- MCP tools MUST have integration tests that run the server in process through an MCP client. These
  tests MUST cover every outcome in the feature's parity list.
- Before a feature is considered done, its main flow MUST be walked through in the desktop app (when
  it has a desktop part) and through an agent, and compared with the UX described in the spec.
- GUI logic MUST be tested without opening a window where the framework supports it.
- Formatting, lints and all tests MUST pass before a change is considered done.
- The 3D-printing track MUST NOT block or be blocked by the software work.

## Governance

- **Authority**: this constitution takes precedence over specs, plans and tasks. When they conflict,
  the lower document is changed or this one is amended first.
- **Amendments**: the project owner approves every amendment. Each one MUST update the version and
  the amendment date, and MUST state its effect on existing specs, data files and code.
- **Versioning**: MAJOR for removing or redefining a principle incompatibly, MINOR for adding a
  principle or section or materially expanding one, PATCH for clarifications.
- **Compliance**: every feature plan MUST check itself against these principles before design and
  again before implementation. Any exception MUST be recorded in the plan with its reason and the
  simpler alternative that was rejected.

**Version**: 1.7.0 | **Ratified**: 2026-12-29 | **Last Amended**: 2027-01-01
