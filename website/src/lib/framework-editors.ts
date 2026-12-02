import releases from "../../public/downloads/framework-editors-2026.12.json";

export type StoreListing = { url: string | null; version: string | null; verified: boolean };
export type FrameworkEditor = {
    id: string;
    version: string;
    packageVersion: string;
    vsix: string;
    sha256: string;
    marketplace: StoreListing;
    openVsx: StoreListing;
};

export const frameworkEditors: Record<string, FrameworkEditor> = releases;
