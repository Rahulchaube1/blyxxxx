import snapshot from "./nest-frameworks.json";
import { nestRegistry } from "./site";

type FrameworkRelease = {
    version: string;
    commit: string;
    repository: string;
    module: string;
    sourceDir?: string;
    installCheck?: string;
    batchExample?: { source: string; expected: string };
    windowExample?: { source: string; expected: string };
};

export const frameworkReleases: Record<string, FrameworkRelease> = snapshot;
export const flightdeckPackageId = (slug: string) => "fd_" + slug.replaceAll("-", "_");

export function flightdeckRelease(name: string) {
    const id = flightdeckPackageId(name);
    const release = frameworkReleases[id];
    if (!release) throw new Error("Missing Nest release for " + id);
    return release;
}

export function frameworkSource(release: FrameworkRelease) {
    return release.repository + "/tree/" + release.commit + (release.sourceDir ? "/" + release.sourceDir : "");
}

export function nestArchive(slug: string, version: string) {
    return nestRegistry + "/files/" + slug + "/" + version + ".zip";
}
