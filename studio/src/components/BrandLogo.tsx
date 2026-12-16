// Renders the user's authentic woodcut warhorse logo seamlessly across all 3 themes:
// - dark:    logo.png inverted + screen blend -> crisp silver engraving on matte charcoal
// - light:   logo.png multiply blend          -> crisp black ink directly on stone/paper
// - warband: seal.png parchment seal          -> authentic aged parchment warhorse medallion

import logoUrl from "../assets/logo.png";
import sealUrl from "../assets/seal.png";
import type { StudioTheme } from "../store";

export default function BrandLogo({
  theme,
  size = 24,
}: {
  theme: StudioTheme;
  size?: number;
}) {
  if (theme === "warband") {
    return (
      <img
        src={sealUrl}
        alt="UW Studio"
        width={size}
        height={size}
        style={{
          width: size,
          height: size,
          borderRadius: "50%",
          objectFit: "cover",
          border: "1px solid #8f7d60",
          boxShadow: "inset 0 0 0 1px rgba(255, 250, 238, 0.35)",
          display: "block",
          flexShrink: 0,
        }}
      />
    );
  }

  return (
    <img
      src={logoUrl}
      alt="UW Studio"
      width={size}
      height={size}
      style={{
        width: size,
        height: size,
        objectFit: "contain",
        display: "block",
        flexShrink: 0,
        filter: theme === "dark" ? "invert(0.92) contrast(1.08)" : "contrast(1.06)",
        mixBlendMode: theme === "dark" ? "screen" : "multiply",
      }}
    />
  );
}
