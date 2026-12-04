const docs = "https://doc.blyx-lang.space";
const site = "https://www.blyx-lang.space";

function block(body, language = "") {
    return ["```" + language, body.trimEnd(), "```"].join("\n");
}

export function handbookText(guides, samples, full) {
    const parts = [
        "# The Blyx handbook",
        "Blyx language 0.4.0 · Blyx Language editor 1.7.0 · Direct compiler 0.6.0",
        "Run a single file with blyxc run FILE or use the playground. The hosted CLI supports numerical vectors and native project builds on Windows x64, Linux x64 and Apple Silicon macOS. For supported scalar programs on Linux x86-64, select --backend direct to produce an ELF executable. The separate Blyx Direct compiler rebuilds itself from Blyx on Windows x64 or Linux x64. See the [native build guide](https://doc.blyx-lang.space/guide/native-builds).",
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
