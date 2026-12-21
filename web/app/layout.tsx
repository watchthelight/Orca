// <wtl> project: orca | file: web/app/layout.tsx | author: watchthelight </wtl>
import type { Metadata, Viewport } from "next";
import "./fonts.css";
import "./materials.css";
import "./sunrise.css";

export const metadata: Metadata = {
    title: "Orca | Listen together on Spotify and TIDAL",
    description:
        "Share a queue and keep Spotify and TIDAL in sync on Windows. Each of you listens through your own music app.",
    icons: { icon: "/design/orca.svg" },
};

export const viewport: Viewport = {
    colorScheme: "only light",
};

export default function Layout({ children }: { children: React.ReactNode }) {
    return (
        <html lang="en" data-theme="light" suppressHydrationWarning>
            <head>
                <script
                    dangerouslySetInnerHTML={{
                        __html: `try { if (localStorage.getItem("orca.theme") === "dark") document.documentElement.dataset.theme = "dark"; } catch {}`,
                    }}
                />
            </head>
            <body>{children}</body>
        </html>
    );
}
