import { condaSource, sourceCollectionArchive } from "@/lib/source-channel";
import catalog from "@/lib/packages.json";
import { nestRegistry, website, workflowSourceArchive, workflowVersion } from "@/lib/site";
import { frameworkReleases, frameworkSource, nestArchive } from "@/lib/framework-release";
import { editorManifest, frameworkEditors } from "@/lib/framework-editors";
import { packageDirectory } from "@/lib/package-directory";

export const dynamic = "force-static";

export function GET() {
    return Response.json({
        schemaVersion: catalog.schemaVersion,
        compiler: catalog.compiler,
        license: catalog.license,
        registryIndex: nestRegistry + "/api/v1/index.json",
        directory: packageDirectory().map(p => ({
            slug: p.slug, title: p.title, kind: p.category, version: p.version, description: p.description,
            documentation: new URL(p.documentation, website).href,
            nest: nestRegistry + "/api/v1/packages/" + p.slug + ".json",
        })),
        editorManifest: website + editorManifest,
        frameworkReleases: Object.entries(frameworkReleases).map(([slug, info]) => ({
            slug, ...info, archive: nestArchive(slug, info.version),
            conda: condaSource({ slug, version: info.version, commit: info.commit }),
            record: nestRegistry + "/api/v1/packages/" + slug + ".json",
        })),
        packages: catalog.packages.map((p) => {
            const framework = frameworkReleases[p.slug];
            const edition = frameworkEditors[p.slug];
            const conda = condaSource({ slug: p.slug, version: framework?.version ?? p.version, commit: framework?.commit ?? p.commit });
            return {
                name: p.name ?? "blyx-" + p.slug,
                kind: p.category,
                version: framework?.version ?? p.version,
                commit: framework?.commit ?? p.commit,
                repository: p.repository,
                release: p.release,
                ...(framework && { source: frameworkSource(framework) }),
                module: p.module + ".blyx",
                conda,
                ...(conda && { sourceCollection: { archive: sourceCollectionArchive, directory: "share/blyx/" + p.slug } }),
                description: p.description,
                cli: (p.cli || p.collection?.libraries.length) ? p.slug : null,
                ...(p.collection && {
                    family: p.collection.family,
                    libraries: p.collection.libraries.map((lib) => lib.slug),
                    sourceDownload: nestArchive(p.slug, framework?.version ?? p.version),
                    sourceBundle: workflowSourceArchive,
                    sourceBundleVersion: workflowVersion,
                }),
                logo: website + p.logo,
                ...(p.workflow && {
                    project: { title: p.workflow.title, source: p.workflow.source, tutorial: "https://doc.blyx-lang.space/guide/" + p.guide },
                    downloads: p.workflow.downloads,
                    binaryVersion: p.workflow.binaryVersion,
                    checksums: p.workflow.checksums,
                    ...(p.workflow.fileBatch && { fileBatch: p.workflow.fileBatch }),
                }),
                ...(p.native && { downloads: p.native.downloads, binaryVersion: p.version, checksums: p.native.checksums }),
                ...(p.editor && { editor: { ...p.editor, ...(edition && {
                    version: edition.version, vsix: edition.vsix, sha256: edition.sha256,
                    marketplace: edition.marketplace.url, openVsx: edition.openVsx.url,
                    stores: { marketplace: edition.marketplace, openVsx: edition.openVsx },
                }) } }),
                ...(p.projects && { projects: p.projects.map((project) => ({
                    title: project.title, source: project.source, playground: website + "/play?example=" + project.id,
                })) }),
                documentation: website + "/packages/" + p.slug,
                playground: website + "/play?example=" + p.example,
            };
        }),
    });
}
