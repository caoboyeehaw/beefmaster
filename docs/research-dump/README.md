# Research dump

Every research report lives here, and the app shows them in the Lab tab under **Research dump**.
They used to be GitHub issues; issues #3, #5, #7, #9, #11 and #13 were copied here whole,
with their tables and charts.

- `index.json` lists the reports in reading order, oldest round first.
- Each report is one markdown file named by its id, for example `round-22.md`.
- Every chart is a local copy in `img/`, named by its content hash, because the app loads no
  images from the network.

To file a new report, write it as markdown (charts may point at files in this repo, such as
`docs/lab/report/equity.svg`, or at raw.githubusercontent.com links to them) and run:

```
cargo run -p bm-app --bin bm-lab -- dump add --id round-27 --title "Round 27, <topic>" --rounds 27 --body report.md
```

That copies the charts into `img/`, rewrites their links and adds the entry to `index.json`.
`bm-lab dump check` and `cargo test -p bm-lab` check that every entry has its file and every
chart is present. Rebuild the app to see a new report.
