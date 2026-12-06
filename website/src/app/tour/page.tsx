import { notFound } from "next/navigation";
import Runner from "@/components/Runner";
import { pageMetadata } from "@/lib/metadata";
import { guideLink, website } from "@/lib/site";
import lessons from "@/lib/tour.json";

export const metadata = pageMetadata("A 15-minute tour of Blyx", "Edit three real Blyx programs in your browser. Learn bindings, repair a boundary condition and use vectors to combine measurements.", website + "/tour");

export default async function Tour({ searchParams }: { searchParams: Promise<{step?: string}> }) {
    const step = (await searchParams).step ?? lessons[0].slug;
    const index = lessons.findIndex(lesson => lesson.slug === step);
    if (index < 0) notFound();
    const lesson = lessons[index], next = lessons[index + 1];
    return <main className="wrap"><header className="page-head">
        <h1>A 15-minute tour of Blyx</h1><p>Edit the code and run it in your browser. Each exercise has a target output you can check.</p>
        <nav className="tour-steps" aria-label="Tour steps">{lessons.map((item, i) => <a key={item.slug} href={"/tour?step=" + item.slug} aria-current={i === index ? "step" : undefined}>{i+1}. {item.title}</a>)}</nav>
    </header>
        <section aria-labelledby="tour-task"><p className="subtle">Step {index+1} of {lessons.length} · {lesson.minutes} minutes</p>
            <h2 id="tour-task">{lesson.title}</h2><p>{lesson.explanation}</p><p><strong>Try it.</strong> {lesson.task}</p>
            <Runner key={step} code={lesson.code} filename={lesson.slug + ".blyx"} exampleOutput={lesson.expected} practiceOutput={lesson.target} />
            <details className="lesson-disclosure"><summary>Show the edit and target output</summary>
                <p>Change <code>{lesson.find}</code> to <code>{lesson.replace}</code>. Run the program and compare each line.</p><pre>{lesson.target}</pre>
            </details>
        </section><div className="actions block">
            {next ? <a className="button" href={"/tour?step=" + next.slug}>Next · {next.title}</a> : <a className="button" href={guideLink("sensor-report")}>Build a sensor report</a>}
            <a href={guideLink()}>Open the handbook</a>
        </div></main>;
}
