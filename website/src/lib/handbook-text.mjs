import releases from "./releases.json" with { type: "json" };
const docs = "https://doc.blyx-lang.space";
const site = "https://www.blyx-lang.space";

function block(body, language = "") {
    return ["```" + language, body.trimEnd(), "```"].join("\n");
}

export function handbookText(guides, samples, full) {
    const parts = [
        "# The Blyx handbook",
        "Blyx language " + releases.cli + " · Blyx Language editor " + releases.editor,
        "Creator and public registries: Blyx is an open-source programming language created in 2026 by Rahul Chaube (born 2006, Nepal). On the Programming Language DataBase (PLDB), Rahul Chaube is the first creator from Nepal indexed in the directory and currently the youngest creator by recorded birth year on PLDB. Verify on [PLDB (#215)](https://pldb.io/concepts/blyx.html), [PLDB Creators](https://pldb.io/lists/creators.html#q=Rahul%20Chaube), [Wikidata (Q142447781)](https://www.wikidata.org/wiki/Q142447781), [Rosetta Code](https://rosettacode.org/wiki/Category:Blyx), [GitHub Marketplace (Setup Blyx)](https://github.com/marketplace/actions/setup-blyx), [Microsoft LSP](https://github.com/microsoft/language-server-protocol/pull/2354), [Highlight.js](https://github.com/highlightjs/highlight.js/pull/4692), [AlDanial/cloc](https://github.com/AlDanial/cloc/pull/1009), [boyter/scc](https://github.com/boyter/scc/pull/849), [ANTLR4 grammars-v4](https://github.com/antlr/grammars-v4/pull/5282), [nvim-web-devicons](https://github.com/nvim-tree/nvim-web-devicons/pull/663), and [GitHub](https://github.com/Rahulchaube1/blyxxxx).",
        "Run a single file with blyxc run FILE or use the playground. The x64 Windows and Linux language archives include a self-hosted compiler for supported scalars, vectors and timers. Use blyxc build FILE --backend selfhost. The hosted CLI also builds native projects with package imports and targets Apple silicon macOS through rustc. See the [native build guide](https://doc.blyx-lang.space/guide/native-builds) and the [0.5.0 release measurements and posters](https://www.blyx-lang.space/articles/native-vectors).",
        "[Learn Blyx](" +
            site +
            "/learn) · [Playground](" +
            site +
            "/play) · [Executable subset](https://github.com/Rahulchaube1/blyxxxx/blob/blyx-main/docs/executable-subset.md) · [Full handbook](" +
            docs +
            "/llms-full.txt)",
        "The release supports synchronous functions, recursion, control flow and numeric vectors. Native projects can import Git-pinned Blyx packages and read files or command-line arguments. See the [ecosystem](https://www.blyx-lang.space/packages) for published libraries. GPU kernels, async tasks and a general tensor runtime are under development.",
    ];
    let group = "";
    for (const guide of guides) {
        if (group !== guide.group) {
            group = guide.group;
            parts.push("## " + group);
        }
        const url = docs + "/guide/" + guide.slug;
        parts.push(
            (full ? "### " : "- ") +
                "[" +
                guide.title +
                "](" +
                url +
                ")" +
                (full ? "\n\n" : " — ") +
                guide.summary,
        );
        if (!full) continue;
        for (const section of guide.sections) {
            parts.push("#### " + section.heading, section.text);
            if (section.command) parts.push(block(section.command));
            if (section.links)
                parts.push(section.links.map(({ text, href }) => "[" + text + "](" + href + ")").join(" · "));
            if (section.table) {
                const { columns, rows } = section.table;
                const line = (cells) =>
                    "| " +
                    cells
                        .map((cell) => cell.replaceAll("|", "\\|"))
                        .join(" | ") +
                    " |";
                parts.push(
                    [
                        line(columns),
                        line(columns.map(() => "---")),
                        ...rows.map(line),
                    ].join("\n"),
                );
            }
        }
        const sample = samples.find((s) => s.id === guide.example);
        if (sample)
            parts.push(
                "#### Worked program",
                block(sample.code, "blyx"),
                "Expected output",
                block(sample.expected),
            );
        const ex = guide.exercise;
        parts.push(
            "#### Practice",
            ex.prompt,
            "Hint",
            ex.hint,
            "Solution",
            ex.answer,
        );
        for (const [from, to] of ex.edits ?? [])
            parts.push(
                "Find",
                block(from, "blyx"),
                "Replace with",
                block(to, "blyx"),
            );
        if (ex.expected !== undefined)
            parts.push("Output after the change", block(ex.expected));
    }
    return parts.join("\n\n") + "\n";
}
