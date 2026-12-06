import templates from "./guides.json" with { type: "json" };
import releases from "./releases.json" with { type: "json" };

// The web handbook and its Markdown exports must resolve the same release names.
export default JSON.parse(JSON.stringify(templates), (_, value) =>
    typeof value === "string"
        ? value.replace(/\{\{(cli|condaCli|containerCli|containerDigest|direct|editor|nest|nightlyTag|nightlyVersion)\}\}/g, (_, key) => releases[key])
        : value);
