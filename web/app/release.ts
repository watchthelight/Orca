// <wtl> project: orca | file: web/app/release.ts | author: watchthelight </wtl>
export const repo = "https://github.com/watchthelight/Orca";

// Keep the installer and its label together if GitHub is unavailable during export.
const fallback = { tag: "v2.5.0", published: "2026-12-16T04:07:38Z" };
const installer = (tag: string) => `${repo}/releases/download/${tag}/Orca.exe`;

export async function windowsRelease() {
    try {
        const response = await fetch(
            "https://api.github.com/repos/watchthelight/Orca/releases/latest",
            {
                cache: "no-store",
                signal: AbortSignal.timeout(4000),
            },
        );
        if (!response.ok) throw new Error(`GitHub returned ${response.status}`);
        const { tag_name: tag, published_at: published, assets } = await response.json();
        if (
            /^v\d+\.\d+\.\d+$/.test(tag) &&
            Number.isFinite(Date.parse(published)) &&
            assets.some(
                (asset: { browser_download_url: string }) =>
                    asset.browser_download_url === installer(tag),
            )
        ) {
            return { tag, published, url: installer(tag) };
        }
        throw new Error("No matching Windows release");
    } catch (error) {
        console.warn("Using the bundled Orca release.", error);
        return { ...fallback, url: installer(fallback.tag) };
    }
}
