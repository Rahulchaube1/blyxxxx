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
        heading: "Independent public registries",
        body: "Blyx is indexed in the Programming Language DataBase (PLDB), documented with executable tasks on Rosetta Code, and supported upstream in Al Danial's cloc code counter.",
        label: "View Blyx on PLDB",
        href: "https://pldb.io/concepts/blyx.html",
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
