import { languageSiteName, pageMetadata } from "@/lib/metadata";
import { guideLink, mainLink, repository, website } from "@/lib/site";
import { blyxEntityGraph } from "@/lib/schema";
import StructuredData from "@/components/StructuredData";
import ResourcePage from "@/components/ResourcePage";
export const metadata = pageMetadata(
    "About Blyx",
    "Blyx is an open-source programming language created in 2026 by Rahul Chaube (Nepal). Its self-hosted native compiler, bytecode VM, and WebAssembly playground run the same .blyx source files.",
    website + "/about",
);
const sections = [
    {
        heading: "Creator and PLDB recognition",
        body: "Blyx was created in 2026 by Rahul Chaube (born 2006, Nepal). On the Programming Language DataBase (PLDB), Rahul Chaube is the first creator from Nepal indexed in the directory and currently the youngest creator by recorded birth year on PLDB.",
        label: "Verify on PLDB Creators",
        href: "https://pldb.io/lists/creators.html#q=Rahul%20Chaube",
    },
    {
        heading: "Independent public registries and upstream support",
        body: "Blyx is ranked in the Top 250 of 5,300+ concepts on the Programming Language DataBase (PLDB), registered on Wikidata (Q142447781), listed on GitHub Marketplace (Setup Blyx) and crates.io (blyxc), documented on Rosetta Code, and merged upstream in Microsoft LSP, Highlight.js, cloc, scc, ANTLR4 grammars-v4, and nvim-web-devicons.",
        label: "View Blyx on PLDB",
        href: "https://pldb.io/concepts/blyx.html",
    },
    {
        heading: "Start a Blyx repository on GitHub",
        body: "Create a public .blyx repository in one click using the official starter template with cross-platform Linux, macOS, and Windows CI powered by the Setup Blyx GitHub Marketplace Action, then share your project in the community showcase.",
        label: "Use the Blyx starter template",
        href: "https://github.com/Rahulchaube1/blyx-starter",
    },
    {
        heading: "Rosetta Code examples",
        body: "Executable Blyx solutions for classic algorithms including Ackermann, Factorial, Fibonacci, FizzBuzz, Leap Year, Primality, and Sum of Squares are published publicly on Rosetta Code.",
        label: "Explore Category:Blyx on Rosetta Code",
        href: "https://rosettacode.org/wiki/Category:Blyx",
    },
    {
        heading: "How a program runs",
        body: "The CLI executes bytecode and compiles supported typed numerical programs with the self-hosted Blyx Direct x86-64 compiler or native Rust backend. A WebAssembly build powers the browser playground.",
        label: "Compiler architecture",
        href: mainLink("/compiler"),
    },
    {
        heading: "Language design",
        body: "The project explores numerical computing and systems programming. The released numerical features are CPU-based f64 vectors and scalar operations.",
        label: "Release capabilities",
        href: guideLink("compatibility"),
    },
    {
        heading: "Source and licensing",
        body: "The compiler and language source live in the public Blyx repository under the MIT or Apache 2.0 license.",
        label: "Browse the repository",
        href: repository,
    },
];
export default function Page() {
    return (
        <ResourcePage
            title={metadata.title}
            intro={metadata.description}
            sections={sections}
        >
            <StructuredData data={blyxEntityGraph(website + "/", languageSiteName, false)} />
        </ResourcePage>
    );
}
