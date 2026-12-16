// <wtl> project: orca | file: web/components/design/materials.tsx | author: watchthelight </wtl>
"use client";

import { Surface } from "./surface";
import { useContext, type ReactNode } from "react";
import { Theme } from "./theme";

export function ThemeButton() {
    const { dark, toggle } = useContext(Theme);
    return (
        <Surface
            as="button"
            type="button"
            className="design-button design-theme"
            aria-label={dark ? "Light mode" : "Dark mode"}
            onClick={toggle}
        >
            <GlassLayers />
            <svg className="design-icon" viewBox="0 0 24 24" aria-hidden="true">
                {dark ? (
                    <>
                        <circle cx="12" cy="12" r="4" />
                        <path d="M12 2v2m0 16v2M2 12h2m16 0h2M5 5l1.5 1.5m11 11L19 19M5 19l1.5-1.5m11-11L19 5" />
                    </>
                ) : (
                    <path d="M20.8 13.8A9 9 0 0 1 10.2 3.2 9 9 0 1 0 20.8 13.8Z" />
                )}
            </svg>
        </Surface>
    );
}

export function GlassLayers() {
    return <span className="design-tint" aria-hidden="true" />;
}
export function Icon({ name }: { name: "arrow" | "download" | "github" }) {
    if (name === "arrow" || name === "download")
        return (
            <img
                className={`design-icon icon-${name}`}
                src={`/design/arrow-${name === "arrow" ? "right" : "download"}.svg`}
                alt=""
                aria-hidden="true"
            />
        );
    return (
        <svg className={`design-icon icon-${name}`} viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 .5C5.65 .5 .5 5.65 .5 12a11.5 11.5 0 0 0 7.86 10.92c.58 .1 .79-.25 .79-.56v-2c-3.2 .7-3.87-1.36-3.87-1.36-.52-1.33-1.28-1.69-1.28-1.69-1.05-.72 .08-.7 .08-.7 1.16 .08 1.77 1.19 1.77 1.19 1.03 1.76 2.7 1.25 3.36 .96 .1-.75 .4-1.25 .73-1.54-2.55-.29-5.24-1.28-5.24-5.68 0-1.26 .45-2.28 1.19-3.09-.12-.29-.52-1.46 .11-3.05 0 0 .97-.31 3.17 1.18a11 11 0 0 1 5.77 0c2.2-1.49 3.17-1.18 3.17-1.18 .63 1.59 .23 2.76 .11 3.05 .74 .81 1.19 1.83 1.19 3.09 0 4.41-2.69 5.39-5.25 5.67 .41 .36 .78 1.06 .78 2.14v3.17c0 .31 .21 .67 .8 .56A11.5 11.5 0 0 0 23.5 12C23.5 5.65 18.35 .5 12 .5Z" />
        </svg>
    );
}
export function GlassButton({
    children,
    href,
    primary = false,
    windows = false,
    icon = "arrow",
    onClick,
    type = "button",
    disabled = false,
}: {
    children: ReactNode;
    href?: string;
    primary?: boolean;
    windows?: boolean;
    icon?: Parameters<typeof Icon>[0]["name"];
    onClick?: () => void;
    type?: "button" | "submit";
    disabled?: boolean;
}) {
    const content = (
        <>
            <GlassLayers />
            {windows && (
                <svg className="design-windows" viewBox="0 0 24 24" fill="currentColor" aria-hidden="true">
                    <path d="M0 0h11.4v11.4H0zM12.6 0H24v11.4H12.6zM0 12.6h11.4V24H0zM12.6 12.6H24V24H12.6z" />
                </svg>
            )}
            <span>{children}</span>
            <Surface as="span" className="design-icon-well">
                <Icon name={icon} />
            </Surface>
        </>
    );
    const className = `design-button${primary ? " is-primary" : ""}`;
    return href ? (
        <Surface as="a" href={href} className={className} onClick={onClick}>
            {content}
        </Surface>
    ) : (
        <Surface as="button" type={type} className={className} onClick={onClick} disabled={disabled}>
            {content}
        </Surface>
    );
}
