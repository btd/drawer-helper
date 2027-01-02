# TODO

Open items from all sessions so far, last checked on 2 January 2027. The numbers in brackets lead to the tasks in `specs/`.

## Try out and judge

These need real paint, a real miniature or a Windows machine.

**Windows and WSL**

- [ ] Install the nightly build with `install.cmd` and go through the app: start, turn a model, open files, agent access (001 T055, 005 T064, 006 T072, 007 T054, 009 T033)
- [ ] Rebuild on WSL

**Swatches and mixes**

- [ ] Photograph the painted trial sheet and have it measured
- [ ] Print a sheet from the app, paint it, and open one photo of it (015 T024)
- [ ] Measure two mixes of the same two paints. "Expected" and "Yours" must be closer at the second one (017 T030)

**Judge by eye**

- [ ] Edges, dry brush and layers on real pictures of a model (011 T022, T036)
- [ ] All effects (012 T022)
- [ ] Ways to replace ten paints that are not owned (013 T035)
- [ ] Five colours that no owned paint is close to (014 T025)
- [ ] Silver, Glorious Gold, Hammered Copper and Tinny Tin beside the pots (016 T025)
- [ ] The look of the app in a real project (010 T033)

**Paint**

- [ ] Plan and paint a miniature with the agent, over at least two sessions (003 T035, 004 T040)
- [ ] Plan and paint one with the app alone (005 T073, 006 T070, T071)
- [ ] Plan one with a side that no supplied render shows (007 T053)

## Faults

- [ ] Closing the app loses unsaved notes, outlines and own mixes without asking
- [ ] Correcting a paint that was the grey reference of a photo shifts the other colours of that photo, and the app does not say so
- [ ] The agent's warnings about a plan are not shown in the app
- [ ] Check again: changing the base colour brought back a step that was left out
- [ ] Check again: an English message in the Russian app when two programs change a project at the same time
- [ ] The keyboard test `a_changed_shelf_and_the_shopping_list` failed once on 2 January 2027 and never again. The cause is not known

## Checks to repeat

- [ ] Suggested highlights for the seven parts of the owner's model, with the lower limit for small parts (011 T026). Before, 5 of 7 were right and 6 are wanted
- [ ] Walk through the packaged Mac app in both languages (009 T031)

## Decide

- [ ] Mac builds in the releases, or only built locally as now
- [ ] When to tag the first stable version, `v0.1.0`

## Tidy up

- [ ] Set the status of finished specs. Most still say "Draft"
- [ ] Remove the old `paint-helper` from `~/.cargo/bin`, so that only one version can start
