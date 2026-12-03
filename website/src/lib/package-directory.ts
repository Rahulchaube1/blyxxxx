import flightdeck from "./flightdeck.json";
import workbench from "./workbench.json";
import catalog from "./packages.json";
import registryLibraries from "./registry-libraries.json";
import { nestRegistry } from "./site";
import type { PackageCategory } from "./package-categories";
import { flightdeckPackageId, flightdeckRelease, frameworkReleases } from "./framework-release";

export function packageDirectory(category?: PackageCategory) {
    const packages = catalog.packages
        .filter((item) => !category || item.category === category)
        .map((p) => ({
            slug: p.slug,
            title: p.title,
            kind: p.kind,
            category: p.category,
            version: frameworkReleases[p.slug]?.version ?? p.version,
            description: p.description,
            group: p.group,
            logo: p.logo,
            documentation: "/packages/" + p.slug,
            flightdeck: false, workbench: false, repository: "", downloadVersion: "",
            guide: p.guide,
            example: p.example,
            search: [...new Set(
                [p.title, p.category, p.kind, p.group, p.description, p.contract, ...p.api.flat()]
                    .join(" ").toLowerCase().split(/\s+/),
            )].join(" "),
        }));
    const additions = workbench.filter((p) => !category || p.kind === category).map((p) => ({
        ...p, version: frameworkReleases[p.slug]?.version ?? p.version,
        category: p.kind, logo: "/workbench/" + p.slug + ".png?v=" + (p.art ?? p.version),
        documentation: "https://nest.blyx-lang.space/packages/" + p.slug + ".html",
        flightdeck: false, workbench: true, guide: "", example: "",
        search: [p.slug, p.title, p.kind, p.group, p.description, p.bird ?? "", "workbench"].join(" ").toLowerCase(),
    }));
    const libraries = category === "framework" ? [] : registryLibraries.map(p => ({
        ...p, kind: "Library", category: "library", group: "Nest libraries", logo: nestRegistry + "/blyx.png",
        documentation: nestRegistry + "/packages/" + p.slug + ".html",
        flightdeck:false, workbench:false, guide:"", example:"", downloadVersion:"",
        search:[p.slug, p.title, p.description].join(" ").toLowerCase(),
    }));
    if (category === "library") return [...packages, ...additions, ...libraries];
    const workflows = flightdeck.map((tool) => ({
        slug: flightdeckPackageId(tool.slug),
        title: tool.slug, category: "framework", kind: "Flightdeck workflow",
        version: flightdeckRelease(tool.slug).version, group: tool.group, description: tool.description,
        logo: "/flightdeck/" + tool.slug + ".png?v=" + tool.art,
        documentation: "/frameworks/flightdeck#" + tool.slug,
        flightdeck: true, workbench: false, repository: "", downloadVersion: "", guide: "", example: "",
        search: [tool.slug, "fd_" + tool.slug.replaceAll("-", "_"), tool.description, tool.group, ...tool.inputs, ...tool.outputs, "Flightdeck GPU Vulkan CPU"].join(" ").toLowerCase(),
    }));
    return [...packages, ...workflows, ...additions, ...libraries];
}

export type DirectoryEntry = ReturnType<typeof packageDirectory>[number];
