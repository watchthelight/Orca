// <wtl> project: orca | file: web/components/design/catalog-arrow.tsx | author: watchthelight </wtl>
// Adapted from RE Universe. See vendor/re-universe/LICENSE-EXCEPTION.md.
"use client";
import { useEffect, useId, useRef, useState } from "react";

function swimPath(nose: DOMRect, target: DOMRect, root: DOMRect, subtitle: DOMRect) {
    const x = nose.left - root.left - 10;
    const y = nose.top - root.top + 9;
    const endX = Math.min(x * 0.29, target.width * 0.53) + target.left - root.left;
    const endY = target.top - root.top - 10;
    const width = x - endX;
    const drop = endY - y;
    if (width < 55 || drop < 6) return "";

    // Sweep from the nose to the crest in one cubic. Both curves meet
    // horizontally at the crest, then the second turns toward Download.
    const depth = Math.min(43, target.top - subtitle.bottom - 26, width * 0.18);
    const controlY = endY + Math.min((drop + depth) * 0.46, width * 0.11);
    const riseX = endX + width * 0.26;
    const riseY = endY - depth;
    const finish = Math.min(width * 0.11, depth * 0.73);
    return [
        `M${x} ${y}`,
        `C${x - width * 0.26} ${controlY} ${riseX + width * 0.24} ${riseY} ${riseX} ${riseY}`,
        `C${endX + width * 0.13} ${riseY} ${endX + finish * 0.6} ${endY - finish} ${endX} ${endY}`,
    ].join(" ");
}

export function CatalogArrow() {
    const svg = useRef<SVGSVGElement>(null);
    const marker = useId().replace(/[^a-z0-9]/gi, "");
    const [curve, setCurve] = useState("");
    useEffect(() => {
        const host = svg.current!.parentElement!;
        const nose = host.querySelector(".design-snout")!;
        const button = host.querySelector(".design-actions .is-primary")!;
        const subtitle = host.querySelector(".design-lede")!;
        let queued = 0;
        function measure() {
            queued = 0;
            setCurve(
                swimPath(
                    nose.getBoundingClientRect(),
                    button.getBoundingClientRect(),
                    host.getBoundingClientRect(),
                    subtitle.getBoundingClientRect(),
                ),
            );
        }
        function queue() {
            if (!queued) queued = requestAnimationFrame(measure);
        }
        const observer = new ResizeObserver(queue);
        for (const element of [host, nose.parentElement!, button, button.parentElement!, subtitle])
            observer.observe(element);
        window.addEventListener("resize", queue);
        return () => {
            observer.disconnect();
            window.removeEventListener("resize", queue);
            cancelAnimationFrame(queued);
        };
    }, []);
    return (
        <svg ref={svg} className="design-catalog-arrow" aria-hidden="true">
            <defs>
                <marker
                    id={marker}
                    markerUnits="userSpaceOnUse"
                    markerWidth="16"
                    markerHeight="20"
                    refX="13"
                    refY="10"
                    orient="auto"
                >
                    <path d="M6 10 H13 M2 3 L13 10 L2 17" />
                </marker>
            </defs>
            <path d={curve} strokeDasharray="1 7" markerEnd={`url(#${marker})`} />
        </svg>
    );
}
