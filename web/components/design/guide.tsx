// <wtl> project: orca | file: web/components/design/guide.tsx | author: watchthelight </wtl>
import { Surface } from "./surface";

// Orca desktop's ProviderMark.svelte (Simple Icons, CC0).
const paths = {
    spotify:
        "M12 0C5.4 0 0 5.4 0 12s5.4 12 12 12 12-5.4 12-12S18.66 0 12 0zm5.521 17.34c-.24 .359-.66 .48-1.021 .24-2.82-1.74-6.36-2.101-10.561-1.141-.418 .122-.779-.179-.899-.539-.12-.421 .18-.78 .54-.9 4.56-1.021 8.52-.6 11.64 1.32 .42 .18 .479 .659 .301 1.02zm1.44-3.3c-.301 .42-.841 .6-1.262 .3-3.239-1.98-8.159-2.58-11.939-1.38-.479 .12-1.02-.12-1.14-.6-.12-.48 .12-1.021 .6-1.141C9.6 9.9 15 10.561 18.72 12.84c.361 .181 .54 .78 .241 1.2zm.12-3.36C15.24 8.4 8.82 8.16 5.16 9.301c-.6 .179-1.2-.181-1.38-.721-.18-.601 .18-1.2 .72-1.381 4.26-1.26 11.28-1.02 15.721 1.621 .539 .3 .719 1.02 .419 1.56-.299 .421-1.02 .599-1.559 .3z",
    tidal: "M12 0a12 12 0 1 0 0 24 12 12 0 0 0 0-24zM12.01 7.52L9.76 9.76 7.52 7.52 5.28 9.76 7.52 12l2.24-2.24L12.01 12l-2.24 2.24 2.24 2.24 2.24-2.24L12.01 12l2.24-2.24-2.24-2.24zM14.26 9.76l2.23-2.23L18.72 9.76l-2.23 2.23z",
};

// Both rows show the same passage, with one shared playhead.
const peaks = [
    4, 9, 7, 13, 8, 6, 4, 12, 16, 10, 12, 6, 4, 7, 3, 5, 10, 7, 12, 17, 9, 13, 6, 7, 4, 8, 11, 13, 8, 6,
    12, 9, 5, 7, 12, 5, 3, 6, 9, 6, 14, 10, 7, 12, 9, 5, 7, 4,
];

export function SyncExample() {
    return (
        <figure className="design-sync">
            <div className="design-sync-chart" aria-hidden="true">
                {(["spotify", "tidal"] as const).map((player) => (
                    <div className="design-sync-track" key={player}>
                        <Surface as="span" className="design-brand-well">
                            <svg viewBox="0 0 24 24" width="30" height="30" fill="currentColor">
                                <path fillRule="evenodd" d={paths[player]} />
                            </svg>
                        </Surface>
                        <svg className="design-passage" viewBox="0 0 240 40" preserveAspectRatio="none">
                            {peaks.map((height, i) => (
                                <rect
                                    key={i}
                                    x={i * 5 + 1}
                                    y={20 - height}
                                    width="3"
                                    height={height * 2}
                                    rx="1.5"
                                    opacity={i < 24 ? 1 : 0.32}
                                />
                            ))}
                        </svg>
                    </div>
                ))}
                <span className="design-playhead">2:14</span>
            </div>
            <figcaption>
                <strong>Someone goes back to 2:14 in Orca</strong>
                <br />
                <i>&ldquo;Okay, NOW listen.&rdquo;</i>
            </figcaption>
        </figure>
    );
}
