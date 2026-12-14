import { cliVersion, docs, nestRegistry, repository, website } from "./site";

export const creatorId = website + "/#creator";
export const languageId = website + "/#language";
export const compilerId = website + "/#compiler";

export const creatorSameAs = [
    "https://github.com/Rahulchaube1",
    "https://www.rahulchaube1.com/",
    "https://pldb.io/lists/creators.html#q=Rahul%20Chaube",
    "https://fossunited.org/grants/directory/rahul_chaube",
];

export const languageSameAs = [
    "https://www.wikidata.org/wiki/Q142447781",
    "https://pldb.io/concepts/blyx.html",
    "https://rosettacode.org/wiki/Category:Blyx",
    repository,
    nestRegistry,
    "https://github.com/Blyx-Programming-Language/tree-sitter-blyx",
    "https://github.com/Rahulchaube1/codemirror-lang-blyx",
    "https://github.com/Rahulchaube1/highlightjs-blyx",
    "https://github.com/Rahulchaube1/homebrew-tap",
    "https://github.com/Rahulchaube1/scoop-blyx",
    "https://github.com/AlDanial/cloc/pull/1009",
    "https://fossunited.org/grants/directory/rahul_chaube",
];

export function blyxEntityGraph(home: string, siteName: string, isDocs: boolean) {
    return {
        "@context": "https://schema.org",
        "@graph": [
            {
                "@type": "WebSite",
                "@id": home + "#website",
                url: home,
                name: siteName,
                alternateName: isDocs
                    ? ["Blyx Handbook", "Blyx Documentation"]
                    : ["Blyx Language", "Blyx Programming Language"],
                publisher: { "@id": creatorId },
                about: { "@id": languageId },
            },
            {
                "@type": "Person",
                "@id": creatorId,
                name: "Rahul Chaube",
                birthDate: "2006",
                nationality: {
                    "@type": "Country",
                    name: "Nepal",
                },
                url: "https://www.rahulchaube1.com/",
                sameAs: creatorSameAs,
                jobTitle: "Creator and Lead Maintainer of Blyx",
                knowsAbout: [
                    "Blyx Programming Language",
                    "Programming Language Design",
                    "Compilers",
                    "Numerical Computing",
                ],
            },
            {
                "@type": "ComputerLanguage",
                "@id": languageId,
                name: "Blyx",
                alternateName: ["Blyx Programming Language", "Blyx Language"],
                url: website + "/",
                description:
                    "Blyx is an open-source programming language created in 2026 by Rahul Chaube (Nepal) with a numerical bytecode interpreter, a WebAssembly browser playground, and a self-hosted x86-64 native compiler.",
                creator: { "@id": creatorId },
                sameAs: languageSameAs,
            },
            {
                "@type": "SoftwareApplication",
                "@id": compilerId,
                name: "Blyx",
                applicationCategory: "DeveloperApplication",
                operatingSystem: "Linux, Windows, macOS, WebAssembly",
                softwareVersion: cliVersion,
                isAccessibleForFree: true,
                license: "https://opensource.org/licenses/MIT",
                url: website + "/",
                downloadUrl: website + "/download",
                softwareHelp: docs + "/",
                codeRepository: repository,
                author: { "@id": creatorId },
                creator: { "@id": creatorId },
                sameAs: languageSameAs,
            },
        ],
    };
}
