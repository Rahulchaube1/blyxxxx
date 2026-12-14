import type { MetadataRoute } from "next";
import guides from "@/lib/guides.json";
import catalog from "@/lib/packages.json";
import { docs, website, bookEdition } from "@/lib/site";
export default function sitemap(): MetadataRoute.Sitemap {
    const urls = bookEdition
        ? [docs + "/", docs + "/guide/print", ...guides.map((g) => docs + "/guide/" + g.slug)]
        : [
              "",
              "learn",
              "tour",
              "status",
              "docs",
              "play",
              "examples",
              "demos",
              "demos/tap-tempo",
              "articles/tap-tempo",
              "download",
              "vscode",
              "benchmarks",
              "packages",
              "frameworks",
              "frameworks/logos",
              "frameworks/editors",
              "frameworks/flightdeck",
              "articles/flightdeck",
              "articles/workbench",
              "articles/vector-distance",
              "articles/blyx-030",
              "articles/direct-compiler-02",
              "articles/packed-readings",
              "articles/matching-status",
              "articles/range-windows",
              "articles/execution-paths",
              "articles/native-vectors",
              "articles/iris-field-study",
              "articles/blyx-060",
              "libraries",
              "libraries/logos",
              ...catalog.packages.map((p) => "packages/" + p.slug),
              "articles",
              "articles/blyx-direct",
              "articles/blyxtorch-portable-training",
              "articles/training-in-factors",
              "blog",
              "news",
              "about",
              "adoption",
              "security",
              "compiler",
              "roadmap",
              "community",
              "community/bdg",
          ].map((s) => website + "/" + s);
    return urls.map((url) => ({ url }));
}
