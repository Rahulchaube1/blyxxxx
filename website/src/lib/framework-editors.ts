import releases from "../../public/downloads/framework-editors-2026.12.04.json";

export type StoreListing = { url: string | null; version: string | null; verified: boolean };
export type FrameworkEditor = {
    id: string;
    version: string;
    packageVersion: string;
    vsix: string;
    sha256: string;
    bytes: number;
    marketplace: StoreListing;
    openVsx: StoreListing;
};

export const frameworkEditors: Record<string, FrameworkEditor> = releases;

export const editorManifest = "/downloads/framework-editors-2026.12.04.json";
const collectionDownloads = "https://github.com/Rahulchaube1/blyxxxx/releases/download/framework-editors-2026.12.04/";
export const collectionEditorVersion = "0.3.0";
export const flightdeckEditor = collectionDownloads + "blyx-flightdeck-" + collectionEditorVersion + ".vsix";
export const workbenchEditor = collectionDownloads + "blyx-workbench-" + collectionEditorVersion + ".vsix";
export const collectionChecksums = collectionDownloads + "SHA256SUMS";
