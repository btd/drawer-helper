# Implementation Plan: Several Ways to a Colour, and Replacing a Paint You Can't Get

**Branch**: `main` | **Date**: 2027-01-01 | **Spec**: [spec.md](./spec.md)

## Summary

The search for recipes learns what a series is and never combines two. Further recipes are chosen so that their main paints differ. Warpaints Fanatic becomes a second catalogue file. The shelf remembers kinds of paint that are not used and paints that cannot be got. For such a paint the core works out three ways; taking one changes the open steps that need it. Two new tools give the agent the same.

## Technical Context

**Language/Version**: Rust 1.101.0 (edition 2024)

**Primary Dependencies**: no new ones

**Storage**: two optional fields in `shelf.json`, one in `project.json`, one new catalogue file ([data-model.md](./data-model.md))

**Testing**: `cargo test`: core, MCP client in process, app state without a window, screenshots

**Target Platform**: Windows 10 and 11, macOS, Linux as before

**Project Type**: core library, MCP server and desktop app in one workspace

**Performance Goals**: replacements within 0.5 s

**Constraints**: offline; the shelf of the owner is kept

**Scale/Scope**: 1 new file in the core, 1 new page part, 2 new and 11 changed tools, 3 skills. 1,630 known paints instead of 1,414

No unknowns remain that change what is built; see [research.md](./research.md).

## Constitution Check

*Checked before research and again after design.*

| Principle | Before | After | How |
| :---- | :---: | :---: | :---- |
| I. Show, Don't Ask to Imagine | ✅ | ✅ | Each way stands beside the wanted colour |
| II. The Real Shelf Is the Boundary | ✅ | ✅ | Own mix first. A paint to buy is never a recipe; the step waits for it |
| III. Whole-Drop Recipes | ✅ | ✅ | Same limits. One new sentence, see below |
| IV. One Core, Thin Clients | ✅ | ✅ | Series, ways, kinds and taking are in the core |
| V. Local Files Are the Source of Truth | ✅ | ✅ | Readable fields. Changes by others are noticed |
| VI. Honest Predictions | ✅ | ✅ | The difference in words, and the number for the agent |
| VII. The App and the Agent Can Do the Same | ✅ | ✅ | [Parity](./contracts/mcp-tools.md#parity), MCP first |
| VIII. Every Feature Has Designed UX | ✅ | ✅ | Spec and [contract](./contracts/desktop.md) |

### Proposed amendment 1.7.0, to be confirmed by the owner

New sentence in principle III: "**All paints of a recipe MUST be of one series, which is a maker and its range.**" Effect: recipes of saved projects stay. All of the owner's matte paints are Game Color, so none of their recipes changes.

## Project Structure

```text
crates/core/
├── examples/import_catalogue.rs   # both makers, types of airbrush ranges
├── src/
│   ├── solver.rs                  # series in the search, different recipes
│   ├── catalogue.rs               # second file, speedpaint, lookup and search by kind
│   ├── shelf.rs                   # kinds that are off, unavailable
│   ├── advice.rs                  # which series to buy
│   ├── replacements.rs            # new: the three ways, for steps and for a paint alone
│   ├── project.rs, replan.rs, edit.rs, projects.rs   # waiting for a chosen paint, taking a way
│   ├── plan.rs, mix.rs, replan/effects.rs, render.rs
└── tests/replacements.rs, series.rs                  # new
crates/paint-helper/src/mcp.rs, mcp/projects.rs, text.rs
crates/desktop/
├── src/state/replace.rs, src/views/replace.rs        # new: tiles, used in three places
├── src/views/shopping.rs, step.rs, paint.rs, shelf.rs, mixing.rs, choose.rs
├── texts/en.ftl, ru.ftl
└── tests/
data/catalogue/army-painter.json                      # new
plugin/skills/plan-miniature/, paint-project/, add-paints/
```

**Structure Decision**: no new crate. The ways get their own file, because both the shelf and projects use them.

## Delivery Steps

Each leaves a working program.

1. **Series and kinds in the core (US3, US5)**: first, because Warpaints on the shelf without them could be mixed with Game Color.
2. **Warpaints Fanatic (US4)**: catalogue, import, search.
3. **Different recipes (US2)**.
4. **Replacements in the core (US1)**: ways, marking, taking, undo.
5. **Agent (US6)**: tools, texts, skills.
6. **App**: recipes of a step, shelf, own mix, then "Can't get it" in its three places.
7. README, screenshots in both languages, release build, walk through both clients.

## Risks

| Risk | Effect | Response |
| :---- | :---- | :---- |
| Chart colours of Warpaints are off | A "close" paint is not close | Said as for all chart colours. A swatch corrects it |
| 37 codes of Warpaints follow from the order only | A code could be wrong | Names are right in any case. Corrected when a pot shows otherwise |
| Similar recipes disappear from the choice | The user misses one | By hand in the page for own mixes. To be seen in use |
| Names exist at both makers (for example Aquamarine) | More questions from the agent | Owned and used kinds first |
| Two kinds of changes in one press, shelf and projects | One could fail | The mark is saved first. If a project fails, it is named, and the others stay changed |
