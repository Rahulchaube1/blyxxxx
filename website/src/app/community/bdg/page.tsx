import Link from "next/link";
import { pageMetadata } from "@/lib/metadata";
import { website, repository } from "@/lib/site";
import { findChapter } from "./chapters";
import Directory from "./directory";
import "./groups.css";

type Props = { searchParams: Promise<{ group?: string; view?: string }> };
export async function generateMetadata({ searchParams }: Props) {
    const chapter = findChapter((await searchParams).group);
    const canonical = website + "/community/bdg";
    return pageMetadata(
        chapter ? "BDG " + chapter.name + " · Blyx Developer Groups" : "Blyx Developer Groups · Community",
        chapter?.description ?? "Find a local or online Blyx Developer Group, request an invitation and learn to build small programs with other developers.",
        chapter ? canonical + "?group=" + chapter.slug : canonical,
        { url: website + "/bdg/" + (chapter?.slug ?? "bdg") + ".webp", alt: chapter ? "BDG " + chapter.name : "Blyx Developer Groups" },
    );
}

export default async function Groups({ searchParams }: Props) {
    const { group, view } = await searchParams;
    const selected = findChapter(group)?.slug ?? "online";
    return <main className="wrap bdg">
        <nav aria-label="Breadcrumb" className="bdg-crumb"><Link href="/community">Community</Link> <span aria-hidden="true">/</span> Developer groups</nav>
        <header className="bdg-heading">
            <img src="/bdg/bdg.webp" width="111" height="111" alt="" />
            <div><h1>Blyx Developer Groups</h1>
                <p>Learn Blyx together. Find a local chapter or join online, wherever you live.</p>
            </div>
            <a className="button" href="#groups">Find a group ↓</a>
        </header>
        <Directory initial={selected} live={view === "live"} />
        <section className="bdg-about" aria-labelledby="bdg-about">
            <div><h2 id="bdg-about">How to get involved</h2>
                <p>BDG is a volunteer community for people learning, building and teaching with Blyx. Joining is free. Beginners are welcome.</p>
                <a href="/learn">Start learning Blyx →</a>
            </div>
            <div>
                <details open><summary>What happens after I join?</summary><p>Your request goes to the BDG organizer. Groups are forming, and the organizer will email you when there’s a session to join. You can also <a href="https://discord.gg/ZPNWqNsvC">join the shared Discord</a>.</p></details>
                <details><summary>Can I host or suggest a new chapter?</summary><p>Choose the nearest chapter or BDG Online. Select “Help organize” and tell us your city and workshop idea in the note. Local meetings start once hosts and a venue are confirmed.</p></details>
                <details><summary>How do I invite a friend?</summary><p>Choose Invite on a group to copy its direct link. Your friend can open it and request their own invitation. Please follow our <a href={repository + "/blob/blyx-main/CODE_OF_CONDUCT.md"}>code of conduct</a>.</p></details>
            </div>
        </section>
    </main>;
}
