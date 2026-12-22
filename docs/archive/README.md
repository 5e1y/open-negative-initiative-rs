# History

Nothing here binds a change, and nothing here is kept up to date: paths, names and numbers are those of the day a
file was written. `.ignore` at the root leaves this folder out of ripgrep's searches; name the folder to search it
(`rg <words> docs/archive`). Older commits and log entries cite these files by the paths they had under `docs/`.

- `tasks-done.json`: the finished entries of `docs/tasks.json`, word for word, by the id their commit cites.
  `scripts/task show <id>` and `scripts/task find <words>` read both files; never open this one, it holds 3 MB.
- [parity/](parity/README.md): every function and hidden rule of the Swift app the port started from, each with its
  status and its test, as the port left it.
- [ui-spec.md](ui-spec.md): the Swift interface item by item and the Slint construct of each.
- [pipeline-map.md](pipeline-map.md): the whole pipeline drawn at commit `8cf90530`, sidecar format 37, before the
  virtual films, the papers as they are and the studio.
- [parameter-map.md](parameter-map.md): every value a person could set on 2026-12-08, sidecar format 95, with its
  sidecar path, its control in the Slint app and what was wrong with it. `oni-params` declares them today.
- `research/`: notes whose question is closed.
  - [decoder-apple-vs-libraw.md](research/decoder-apple-vs-libraw.md) and
    [decoder-per-camera.md](research/decoder-per-camera.md): `CIRAWFilter` against LibRaw, then camera by camera.
  - [sensor-colours.md](research/sensor-colours.md): negatives read in the sensor's own colours, a prototype never
    adopted; the owner's calls of 2026-12-08 read every film's RAW that way since.
  - [optimisation-plan.md](research/optimisation-plan.md) and [texture-speed.md](research/texture-speed.md): the plans
    of autumn 2026 for the render graph and Texture, carried out.
  - [multi-edit-and-contact-sheet.md](research/multi-edit-and-contact-sheet.md): the specification of Edit Together
    and of the contact sheet as a proof.
  - [reviews.md](research/reviews.md): what 27 reviewers found in the Slint app.
  - [i18n-dev-builds.md](research/i18n-dev-builds.md): translated texts in Slint's dev builds.
  - `gpu-settle.diff`: a render thread waiting on the GPU, as first written for `oni-app` (#2271).
