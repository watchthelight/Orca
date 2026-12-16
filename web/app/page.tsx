// <wtl> project: orca | file: web/app/page.tsx | author: watchthelight </wtl>
import { Surface } from "@/components/design/surface";
import { GlassButton, GlassLayers, ThemeButton } from "@/components/design/materials";
import { CatalogArrow } from "@/components/design/catalog-arrow";
import { SyncExample } from "@/components/design/guide";
import { SiteTheme } from "@/components/design/theme";
import { repo, windowsRelease } from "./release";

// Fetch the release once per build and keep the exported page static.
export const dynamic = "force-static";

export default async function Home() {
    const { tag, published, url } = await windowsRelease();
    const date = new Intl.DateTimeFormat("en-US", {
        month: "short",
        day: "numeric",
        year: "numeric",
        timeZone: "America/New_York",
    }).format(new Date(published));

    return (
        <SiteTheme>
            <header className="design-header">
                <GlassLayers />
                <div className="design-container design-header-inner">
                    <Surface as="a" href="/" className="design-wordmark" aria-label="Orca home">
                        <Surface as="span" className="design-brand-well" aria-hidden="true">
                            <span className="design-orca-logo" />
                        </Surface>
                        <span>Orca</span>
                    </Surface>
                    <nav aria-label="Main navigation">
                        <ThemeButton />
                        <GlassButton href={repo} icon="github">
                            GitHub
                        </GlassButton>
                    </nav>
                </div>
            </header>
            <main className="design-body">
                <section className="design-container">
                    <div className="design-catalog-hero">
                        <div className="design-hero-copy">
                            <h1>
                                You&rsquo;re on Spotify.
                                <br />
                                They&rsquo;re on TIDAL🤦‍♂️.
                            </h1>
                            <div className="design-lede">
                                <p><i>Or maybe your Jam just keeps breaking randomly.</i></p>
                                <p>
                                    Keep both your tracks in sync for once. Orca is waiting for you and your friends.
                                </p>
                            </div>
                            <div className="design-actions">
                                <GlassButton href={url} primary icon="download" windows>
                                    Download for Windows
                                    <small className="design-release">
                                        {tag} &middot; <time dateTime={published}>{date}</time>
                                    </small>
                                </GlassButton>
                                <GlassButton href={`${repo}/tree/${tag}`} icon="github">
                                    View source
                                </GlassButton>
                            </div>
                        </div>
                        <div className="design-swimmer" aria-hidden="true">
                            <span className="design-orca-logo" />
                            <span className="design-snout" />
                        </div>
                        <CatalogArrow />
                    </div>
                </section>
                <section
                    id="how-it-works"
                    className="design-container design-guide"
                    aria-labelledby="guide-title"
                >
                    <Surface className="design-rea-panel">
                        <div className="design-guide-copy">
                            <h2 id="guide-title">How it works 🐟🎧 🐟🎧</h2>
                            <p>
                                Once you both have Orca open on Windows, hit{" "}
                                <strong>Create a Pod</strong> and send your friend the link.
                            </p>
                            <p>
                                Find any song on one app, and the other one already has it.
                            </p>
                            <p>
                                Now you can spend the entire guitar solo telling them how good the
                                guitar solo is.
                            </p>
                        </div>
                        <SyncExample />
                    </Surface>
                </section>
            </main>
        </SiteTheme>
    );
}
