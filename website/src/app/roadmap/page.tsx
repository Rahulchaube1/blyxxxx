import { pageMetadata } from "@/lib/metadata";
import { cliVersion, directVersion, release, repository, website } from "@/lib/site";
import ResourcePage from "@/components/ResourcePage";
export const metadata = pageMetadata(
    "Blyx roadmap",
    "Track what ships in the current release and what is still being explored.",
    website + "/roadmap",
);
const sections = [
    {
        heading: "Available in Blyx Direct " + directVersion,
        body: "Build native Windows x64 or Linux x64 executables from Blyx. The self-hosted compiler buffers named output files, emits compact arithmetic and comparison instructions, and preserves the order of inherited output streams.",
        label: "Read the compiler study",
        href: "/articles/execution-paths",
    },
    {
        heading: "Available in the hosted CLI " + cliVersion,
        body: "Run numerical projects with local imports, use the source debugger on a single-file bytecode program or embed the VM through its C and Python interfaces. On Windows and Linux x64 the bundled self-hosted compiler builds supported vector programs.",
        label: "Read the release",
        href: release,
    },
    {
        heading: "Compiler development",
        body: "The public roadmap describes the work on analysis, diagnostics, optimizer infrastructure and backends. Proposals and experiments can change as implementation progresses.",
        label: "Read the engineering roadmap",
        href: repository + "/blob/blyx-main/ROADMAP.md",
    },
    {
        heading: "Language proposals",
        body: "Actors, GPU execution, general-purpose modules and richer tensor support remain development topics. Follow individual proposals in the project’s RFC directory.",
        label: "Browse RFCs",
        href: repository + "/tree/blyx-main/RFC",
    },
];
export default function Page() {
    return (
        <ResourcePage
            title={metadata.title}
            intro={metadata.description}
            sections={sections}
        />
    );
}
