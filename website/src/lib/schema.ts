import { cliVersion, docs, nestRegistry, repository, website } from "./site";

export const creatorId = website + "/#creator";
export const languageId = website + "/#language";
export const compilerId = website + "/#compiler";

export const creatorSameAs = [
    "https://github.com/Rahulchaube1",
    "https://www.rahulchaube1.com/",
    "https://www.linkedin.com/in/rahulchaube1/",
    "https://www.youtube.com/@Rahulchaube1",
    "https://pldb.io/lists/creators.html#q=Rahul%20Chaube",
    "https://fossunited.org/grants/directory/rahul_chaube",
];

export const languageSameAs = [
    "https://www.wikidata.org/wiki/Q142447781",
    "https://pldb.io/concepts/blyx.html",
    "https://rosettacode.org/wiki/Category:Blyx",
    repository,
    nestRegistry,
    "https://github.com/topics/blyx",
    "https://github.com/marketplace/actions/setup-blyx",
    "https://github.com/Rahulchaube1/setup-blyx",
    "https://github.com/Rahulchaube1/blyx-starter",
    "https://github.com/Blyx-Programming-Language/tree-sitter-blyx",
    "https://github.com/Rahulchaube1/zed-blyx",
    "https://github.com/Rahulchaube1/codemirror-lang-blyx",
    "https://github.com/Rahulchaube1/highlightjs-blyx",
    "https://github.com/Rahulchaube1/homebrew-tap",
    "https://github.com/Rahulchaube1/scoop-blyx",
    "https://crates.io/crates/blyxc",
    "https://marketplace.visualstudio.com/items?itemName=RahulChaube.blyx-language",
    "https://open-vsx.org/extension/RahulChaube/blyx-language",
    "https://github.com/AlDanial/cloc/pull/1009",
    "https://github.com/boyter/scc/pull/849",
    "https://github.com/antlr/grammars-v4/pull/5282",
    "https://github.com/nvim-tree/nvim-web-devicons/pull/663",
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
                image: website + "/blyx.png",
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
                offers: {
                    "@type": "Offer",
                    price: "0",
                    priceCurrency: "USD",
                },
                image: website + "/blyx.png",
                license: "https://opensource.org/licenses/MIT",
                url: website + "/",
                downloadUrl: website + "/download",
                softwareHelp: docs + "/",
                codeRepository: repository,
                author: { "@id": creatorId },
                creator: { "@id": creatorId },
                sameAs: languageSameAs,
            },
            {
                "@type": "SoftwareSourceCode",
                "@id": website + "/#source",
                name: "Blyx Compiler and Toolchain",
                codeRepository: repository,
                programmingLanguage: { "@id": languageId },
                runtimePlatform: "Linux x86-64, Linux ARM64, Windows x86-64, macOS, WebAssembly",
                license: "https://opensource.org/licenses/MIT",
                author: { "@id": creatorId },
                creator: { "@id": creatorId },
                sameAs: [repository, "https://github.com/Rahulchaube1/setup-blyx", "https://github.com/Rahulchaube1/blyx-starter"],
            },
        ],
    };
}
