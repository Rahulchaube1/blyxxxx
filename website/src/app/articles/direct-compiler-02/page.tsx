import { readFileSync } from "node:fs";
import { join } from "node:path";
import { pageMetadata } from "@/lib/metadata";
import { website } from "@/lib/site";
import styles from "../articles.module.css";

export const dynamic = "force-static";
export const metadata = pageMetadata(
    "How a Blyx compiler builds its successor",
    "Rebuild Blyx Direct from Blyx, type-check a two-file program and reproduce three native compiler benchmarks.",
    website + "/articles/direct-compiler-02",
);

export default function Article() {
    // The release's Blyx report program generates this checked-in HTML at build time.
    const body = readFileSync(join(process.cwd(), "public/articles/direct-compiler-02/body.html"), "utf8");
    return <main className={styles.body}><article dangerouslySetInnerHTML={{ __html: body }} /></main>;
}
