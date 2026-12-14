import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import groups from "@/lib/news.json";
import styles from "./news.module.css";

export const metadata = pageMetadata(
    "Blyx news | Releases, integrations and public listings",
    "Get the latest Blyx parser bindings, compiler downloads and editor extensions. Follow links to published packages and merged community contributions.",
    website + "/news",
);

export default function NewsPage() {
    return (
        <main className="wrap">
            <header className={styles.intro}>
                <time dateTime="2026-12-14">Updated 14 December 2026</time>
                <h1>Blyx news</h1>
                <p>Tree-sitter for Blyx 0.2.1 is available for JavaScript, Python and Rust. If you want to run a Blyx program, start with the <a href="#compiler">Blyx 0.6.0 compiler</a>.</p>
                <nav aria-label="News by topic">
                    {groups.map(group => <a key={group.id} href={"#" + group.id}>{group.title}</a>)}
                </nav>
            </header>
            {groups.map(group => (
                <section key={group.id} id={group.id} aria-labelledby={group.id + "-title"} className={styles.group}>
                    <h2 id={group.id + "-title"}>{group.title}</h2>
                    <div className={styles.items}>
                        {group.items.map(item => (
                            <article key={item.id} id={item.id} className={styles.item}>
                                <h3>{item.title}</h3>
                                {"status" in item && <span>{item.status}</span>}
                                <p>{item.summary}</p>
                                <a href={item.href}>{item.label} <span aria-hidden="true">↗</span></a>
                            </article>
                        ))}
                    </div>
                </section>
            ))}
            <div className="actions">
                <a href="/blog">Compiler release notes →</a>
                <a href="https://rahulchaube1.github.io/blyx-packages/news/">14 December edition on GitHub Pages ↗</a>
            </div>
        </main>
    );
}
