import releases from "../../public/downloads/framework-editors-2026.12.json";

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

const collectionDownloads = "https://github.com/Rahulchaube1/blyxxxx/releases/download/framework-editors-2026.12/";
export const flightdeckEditor = collectionDownloads + "blyx-flightdeck-0.1.2.vsix";
export const workbenchEditor = collectionDownloads + "blyx-workbench-0.1.1.vsix";
export const collectionChecksums = collectionDownloads + "SHA256SUMS";
