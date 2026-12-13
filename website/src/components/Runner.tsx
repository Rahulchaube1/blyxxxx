"use client";
import { useHydrated } from "@/lib/useHydrated";
import { programLink, sharedProgram } from "@/lib/shared-program";
import { PlaygroundUsage, reportPlaygroundRun, type ReportStatus } from "./PlaygroundUsage";
import { useCallback, useEffect, useId, useRef, useState } from "react";
import "../app/play/play.css";
type Result = {
    status: number;
    output: string;
    diagnostics: { line?: number; column?: number; message: string }[];
};
export default function Runner({
    code,
    filename,
    practiceOutput,
    exampleOutput,
    checkOnly = false,
    playground,
}: {
    code: string;
    filename: string;
    practiceOutput?: string;
    exampleOutput?: string;
    checkOnly?: boolean;
    playground?: string;
}) {
    const ready = useHydrated();
    const id = useId();
    const [source, setSource] = useState(code),
        [live, setLive] = useState(true),
        [state, setState] = useState("Ready"),
        [output, setOutput] = useState("");
    const [linkReady, setLinkReady] = useState(!playground);
    const [linked, setLinked] = useState(false);
    const [shareStatus, setShareStatus] = useState("");
    const [copyLink, setCopyLink] = useState("");
    const [report, setReport] = useState<ReportStatus>("idle");
    const reportId = useRef(0);
    const worker = useRef<Worker | null>(null),
        deadline = useRef<ReturnType<typeof setTimeout> | undefined>(undefined),
        debounce = useRef<ReturnType<typeof setTimeout> | undefined>(undefined);
    const cancel = useCallback(() => {
        clearTimeout(debounce.current);
        clearTimeout(deadline.current);
        worker.current?.terminate();
        worker.current = null;
    }, []);
    useEffect(() => {
        if (!playground) return;
        function loadLink() {
            cancel();
            setCopyLink("");
            setShareStatus("");
            setOutput("");
            setLinked(window.location.hash.startsWith("#code="));
            try {
                const shared = sharedProgram(window.location.hash);
                setSource(shared ?? code);
                setLive(shared === undefined);
                setState(shared === undefined ? "Ready" : "Shared program · press Run");
            } catch (error) {
                setSource(code);
                setLive(false);
                setState("Ready");
                setShareStatus(error instanceof Error ? error.message : "Unable to open this program link.");
            }
            setLinkReady(true);
        }
        loadLink();
        window.addEventListener("hashchange", loadLink);
        return () => window.removeEventListener("hashchange", loadLink);
    }, [cancel, code, playground]);
    async function share() {
        if (!playground) return;
        setCopyLink("");
        try {
            const link = programLink(window.location.origin, playground, source, code);
            try {
                await navigator.clipboard.writeText(link);
                setShareStatus("Program link copied.");
            } catch {
                setCopyLink(link);
                setShareStatus("Select and copy your program link below.");
            }
        } catch (error) {
            setShareStatus(error instanceof Error ? error.message : "Unable to create the link.");
        }
    }
    const run = useCallback((manual = false) => {
        cancel();
        if (playground && manual) {
            reportId.current++;
            setReport("idle");
        }
        setState("Running");
        setOutput("");
        let job: Worker;
        try {
            job = new Worker("/runtime/worker.mjs", { type: "module" });
        } catch {
            setState("Error");
            setOutput("Unable to start the Blyx worker.");
            return;
        }
        worker.current = job;
        function finish(label: string, text: string) {
            if (worker.current !== job) return;
            cancel();
            setState(label);
            setOutput(text);
        }
        job.onmessage = ({ data }: MessageEvent<Result>) => {
            if (worker.current !== job) return;
            if (playground && manual && !checkOnly && data.status === 0) {
                const id = reportId.current;
                void reportPlaygroundRun(source === code ? "example" : "edited", (status) => {
                    if (id === reportId.current) setReport(status);
                });
            }
            const issues = data.diagnostics.map(
                (d) =>
                    (d.line ? d.line + ":" + d.column + "  " : "") + d.message,
            );
            finish(
                data.status === 0 ? "Finished" : "Error",
                [
                    checkOnly && data.status === 0 ? "Syntax OK" : data.output,
                    ...issues,
                ]
                    .filter(Boolean)
                    .join("\n"),
            );
        };
        job.onerror = (e) =>
            finish("Error", e.message || "Unable to load the Blyx runtime.");
        deadline.current = setTimeout(
            () => finish("Stopped", "Execution exceeded eight seconds."),
            8000,
        );
        job.postMessage({ source, run: !checkOnly });
    }, [source, code, cancel, checkOnly, playground]);
    useEffect(() => {
        if (live && linkReady) debounce.current = setTimeout(run, 300);
        return cancel;
    }, [live, linkReady, run, cancel]);
    return (
        <div className="runner">
            <div className="run-toolbar">
                <label>
                    <input
                        disabled={!ready}
                        type="checkbox"
                        checked={live}
                        onChange={(e) => {
                            cancel();
                            setLive(e.target.checked);
                            setState("Ready");
                        }}
                    />{" "}
                    {checkOnly ? "Check on edit" : "Run on edit"}
                </label>
                <button
                    className="button secondary"
                    disabled={!ready || (source === code && !linked)}
                    onClick={() => {
                        cancel();
                        setSource(code);
                        setOutput("");
                        setState("Ready");
                        setCopyLink("");
                        setShareStatus("");
                        if (linked) {
                            window.history.replaceState(window.history.state, "", window.location.pathname + window.location.search);
                            setLinked(false);
                        }
                    }}
                >
                    Reset example
                </button>
                {playground && <button className="button secondary" disabled={!ready || !linkReady} onClick={share}>Share program</button>}
                {state === "Running" ? (
                    <button
                        className="primary"
                        onClick={() => {
                            cancel();
                            setState("Stopped");
                        }}
                    >
                        Stop
                    </button>
                ) : (
                    <button className="primary" onClick={() => run(true)} disabled={!ready}>
                        {checkOnly ? "Check syntax" : "Run program"}
                    </button>
                )}
            </div>
            {playground && <div className="run-sharing" aria-live="polite">
                {shareStatus && <p>{shareStatus}</p>}
                {copyLink && <input aria-label="Program link" readOnly value={copyLink} onFocus={e => e.target.select()} />}
            </div>}
            {playground && <PlaygroundUsage status={report} reset={() => { reportId.current++; setReport("idle"); }} />}
            <div className="run-panes">
                <div>
                    <label className="pane-title" htmlFor={id}>
                        {filename.split("/").pop()}
                    </label>
                    <textarea
                        disabled={!ready}
                        id={id}
                        aria-label="Blyx source"
                        spellCheck={false}
                        value={source}
                        onChange={(e) => {
                            cancel();
                            setSource(e.target.value);
                            setState("Edited");
                            setOutput("");
                            setCopyLink("");
                            setShareStatus("");
                        }}
                    />
                </div>
                <div>
                    <div className="pane-title">
                        Output <span role="status">{state}</span>
                    </div>
                    <pre aria-label="Program output">{output}</pre>
                </div>
            </div>
            {exampleOutput !== undefined && state === "Finished" && <details className="lesson-disclosure">
                <summary>Compare with the published example output</summary>
                <p>{output === exampleOutput ? "Your program produced the published output." : "Your output differs from the published example. Compare it with the reference below."}</p>
                <pre aria-label="Published example output">{exampleOutput}</pre>
            </details>}
            {practiceOutput !== undefined && state === "Finished" && (
                <details className="lesson-disclosure">
                    <summary>Check my practice output</summary>
                    {output === practiceOutput ? (
                        <p>This run prints the expected practice output.</p>
                    ) : (
                        <>
                            <p>
                                Compare your output above with the target below.
                                Check the values, spaces and line breaks.
                            </p>
                            <pre aria-label="Practice target">
                                {practiceOutput.trimEnd()}
                            </pre>
                        </>
                    )}
                </details>
            )}
        </div>
    );
}
