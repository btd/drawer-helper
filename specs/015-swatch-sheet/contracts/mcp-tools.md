# Contract: MCP Tools

25 tools, one is new. What is not named here stays.

## New: `swatch_sheet`

"Make an A4 sheet to print, with a box for each paint to swatch, its name and code, and places for a grey primer. Without paints, it has those that are worth a swatch for the projects. Show the image and say where the file is."

| Input | Meaning |
| :---- | :---- |
| `paints`, optional | Owned paints, each `{ "vendor", "code" }` or a name, as everywhere |
| `primer`, optional | An owned grey paint |
| `note`, optional | The text at the top, in the language of the user. English without it |

**Result**: `file`, `pages`, `paints`, `primer`, and a picture of each page.

**Errors**: a paint that is not owned, not found or given twice, with its name. No paint given and none worth a swatch: "name the paints". No grey primer: which kind is needed, and the owned primers with the reason why each does not fit.

## Changed

| Tool | Change |
| :---- | :---- |
| `swatch_measure` | `references` and `tiles` are optional. Without tiles, the photo is searched for a printed sheet, and its boxes are measured. With references, those are used instead of the primer places |
| | New input `leave_out` and `painted`, lists of paints, only for a sheet: boxes to skip, and boxes that look empty or count as empty but are painted |
| | The result has `sheet: { "primer", "empty": [paints], "is_painted": [paints] }`, and `input`: the references and tiles with their areas, in the form `swatch_save` takes. `is_painted` are those to ask the user about |
| `swatch_save` | The same inputs in the same way. Saves all measured boxes. With `tiles` and `references` from `input`, the paint of a box can be changed |

**Errors of both**, each with what to do: no sheet found ("give the tiles and references"), a corner missing, several sheets, a sheet that cannot be read ("take a closer photo in focus"), made by a newer version, no primer place painted ("give something neutral as a reference").

## Instructions of the agent

In the server and in the skill `measure-swatches`:

- If the photo shows a printed sheet with boxes, call `swatch_measure` with only the photo. Do not read codes or areas yourself.
- Ask about each paint in `is_painted`. Save only after the user confirmed.
- If the photo was saved before, start from its saved input in `swatch_list`, as for any correction. Measuring the sheet again would undo corrections.
- Make a sheet only when the user asks for one. Say that the primer places are needed.

## Parity

| Outcome | App | Tool | Test |
| :---- | :---- | :---- | :---- |
| A sheet with the paints worth a swatch | "Swatch sheet", "Save as PDF" | `swatch_sheet` | Same page, pixel by pixel |
| Other paints, another primer | Press them | `paints`, `primer` | Same page |
| See it before printing | On the right | Picture in the result | Same page |
| Measure a photo of a sheet | Open or drop it | `swatch_measure` | Same colours and boxes |
| Leave out a box, bring it back, say that it is painted | In the list, press it in the photo | `leave_out`, `painted` | Same readings |
| Change the paint of a box | Press it in the photo | `swatch_save` with `tiles` | Same readings |
| Save | "Save" | `swatch_save` | Same file |
