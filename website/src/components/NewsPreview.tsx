import news from "@/lib/news.json";
import type { PldbReading } from "@/lib/pldb-ranking";
import PldbNotice from "./PldbNotice";
import styles from "./NewsPreview.module.css";

const items = news.flatMap(group => group.items);
const registries = new Map([
    ["npm", "npm"], ["pypi", "PyPI"], ["rust-parser", "crates.io"], ["parser-release", "GitHub"],
]);
const featured = items.filter(item => registries.has(item.id));
const related = items.filter(item => ["parser-directory", "vscode", "open-vsx", "rosetta"].includes(item.id));

export default function NewsPreview({ ranking }: { ranking: PldbReading | null }) {
    return (
        <section className="block" id="news" aria-labelledby="news-title">
            <div className={"section-head " + styles.heading}>
                <h2 id="news-title">Blyx news</h2>
                <a href="/news">All updates →</a>
            </div>
            <div className={styles.feature}>
                <article className={styles.lead}>
                    <time dateTime="2026-12-14">14 December 2026</time>
                    <h3>Parse Blyx in JavaScript, Python and Rust</h3>
                    <p>Tree-sitter for Blyx 0.2.1 turns source code into a syntax tree. Use it to find functions, highlight code or flag incomplete expressions as you type.</p>
                    <div className={styles.links}>
                        {featured.map(item => <a key={item.id} href={item.href}>{registries.get(item.id)} ↗</a>)}
                    </div>
                </article>
                <PldbNotice initial={ranking} />
                <div className={styles.more}>
                    {related.map(item => <a key={item.id} href={item.href}>{item.title}</a>)}
                    <a href="https://pldb.io/lists/creators.html#q=Rahul%20Chaube">Rahul Chaube on PLDB</a>
                </div>
            </div>
        </section>
    );
}
