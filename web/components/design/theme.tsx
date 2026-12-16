// <wtl> project: orca | file: web/components/design/theme.tsx | author: watchthelight </wtl>
"use client";

import { createContext, useLayoutEffect, useState, type ReactNode } from "react";
import LightRays from "@/vendor/react-bits/LightRays";

export const Theme = createContext({ dark: false, toggle: () => {} });

export function SiteTheme({ children }: { children: ReactNode }) {
    const [dark, setDark] = useState(false);
    useLayoutEffect(() => {
        // The layout restores the saved palette before the first paint.
        setDark(document.documentElement.dataset.theme === "dark");
    }, []);

    function toggle() {
        const next = dark ? "light" : "dark";
        document.documentElement.dataset.theme = next;
        setDark(!dark);
        try {
            localStorage.setItem("orca.theme", next);
        } catch {
            // Storage may be disabled. The switch still works on this page.
        }
    }

    return (
        <Theme.Provider value={{ dark, toggle }}>
            <div className="design-root">
                <div className="design-rays" aria-hidden="true">
                    <LightRays
                        followMouse={false}
                        cursorShadow={false}
                        clickPulse={false}
                        raysColor={dark ? "#7eaff9" : "#ffc982"}
                        lightMode={!dark}
                        intensity={dark ? 1 : 1.6}
                        raySharpness={dark ? 0.35 : 0.58}
                        glow={dark ? 0.6 : 0.36}
                        opacity={dark ? 1 : 0.9}
                        tilt={8}
                        atmosphere={dark ? 0.85 : 0.44}
                        haze={0.8}
                        fadeDistance={dark ? 1.5 : 2.5}
                        rayLength={dark ? 3 : 4}
                    />
                </div>
                {children}
            </div>
        </Theme.Provider>
    );
}
