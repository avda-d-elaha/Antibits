interface AntibitsLogoProps {
  variant?: "compact" | "stacked" | "mark";
  size?: number;
  showBits?: boolean;
  className?: string;
}

const DELTA_ARROW_PATH =
  "M50 2 L98 95 L55.5 79 L55.5 64.5 L67.5 69.5 L50 36.5 L32.5 69.5 L44.5 64.5 L44.5 79 L2 95 Z";

/**
 * Official vectorized Antibits emblem and wordmark (1:1 traced from brand reference).
 * Single solid Delta 'A' with upward negative-space arrow cutout, '1010101', and
 * mint (#00E5A3) / cobalt (#0091FF) dual-bit dots on the two 'i' characters.
 */
export function AntibitsLogo({
  variant = "compact",
  size,
  showBits = variant === "stacked",
  className = "",
}: AntibitsLogoProps) {
  if (variant === "mark") {
    const w = size ?? 20;
    const vh = showBits ? 114 : 98;
    return (
      <svg
        width={w}
        height={Math.round((w * vh) / 100)}
        viewBox={`0 0 100 ${vh}`}
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        className={className}
        aria-hidden="true"
      >
        <path d={DELTA_ARROW_PATH} fill="currentColor" />
        {showBits && (
          <text
            x="50"
            y="108"
            textAnchor="middle"
            fill="currentColor"
            fontFamily="Inter, 'Segoe UI', sans-serif"
            fontSize="15.5"
            fontWeight="700"
            letterSpacing="0.4"
          >
            1010101
          </text>
        )}
      </svg>
    );
  }

  if (variant === "stacked") {
    const w = size ?? 64;
    return (
      <div className={`inline-flex flex-col items-center select-none ${className}`}>
        <svg
          width={w}
          height={Math.round((w * 114) / 100)}
          viewBox="0 0 100 114"
          fill="none"
          xmlns="http://www.w3.org/2000/svg"
          aria-hidden="true"
        >
          <path d={DELTA_ARROW_PATH} fill="#FFFFFF" />
          <text
            x="50"
            y="108"
            textAnchor="middle"
            fill="#FFFFFF"
            fontFamily="Inter, 'Segoe UI', sans-serif"
            fontSize="15.5"
            fontWeight="700"
            letterSpacing="0.4"
          >
            1010101
          </text>
        </svg>
        <span className="sr-only">Antibits</span>
        <span
          aria-hidden="true"
          className="mt-2 inline-flex items-baseline text-[28px] font-bold tracking-[-0.03em] leading-none text-fg-primary"
        >
          <span>Ant</span>
          <span className="relative inline-block">
            &#305;
            <span className="absolute left-1/2 -translate-x-1/2 top-[2.5px] w-[4.8px] h-[4.8px] rounded-full bg-[#00E5A3]" />
          </span>
          <span>b</span>
          <span className="relative inline-block">
            &#305;
            <span className="absolute left-1/2 -translate-x-1/2 top-[2.5px] w-[4.8px] h-[4.8px] rounded-full bg-[#0091FF]" />
          </span>
          <span>ts</span>
        </span>
      </div>
    );
  }

  // compact horizontal lockup (Top Bar / About / Headers)
  const w = size ?? 17;
  return (
    <span className={`inline-flex items-center gap-2 select-none ${className}`}>
      <svg
        width={w}
        height={Math.round((w * 98) / 100)}
        viewBox="0 0 100 98"
        fill="none"
        xmlns="http://www.w3.org/2000/svg"
        aria-hidden="true"
      >
        <path d={DELTA_ARROW_PATH} fill="#FFFFFF" />
      </svg>
      <span className="sr-only">Antibits</span>
      <span
        aria-hidden="true"
        className="inline-flex items-baseline text-[13.5px] font-bold tracking-[-0.025em] leading-none text-fg-primary"
      >
        <span>Ant</span>
        <span className="relative inline-block">
          &#305;
          <span className="absolute left-1/2 -translate-x-1/2 top-[1px] w-[2.8px] h-[2.8px] rounded-full bg-[#00E5A3]" />
        </span>
        <span>b</span>
        <span className="relative inline-block">
          &#305;
          <span className="absolute left-1/2 -translate-x-1/2 top-[1px] w-[2.8px] h-[2.8px] rounded-full bg-[#0091FF]" />
        </span>
        <span>ts</span>
      </span>
    </span>
  );
}

export function GitHubMarkIcon({ className = "h-3.5 w-3.5" }: { className?: string }) {
  return (
    <svg
      viewBox="0 0 24 24"
      fill="currentColor"
      className={className}
      aria-hidden="true"
    >
      <path d="M12 .5C5.65.5.5 5.65.5 12c0 5.08 3.29 9.39 7.86 10.91.57.1.78-.25.78-.55v-2.1c-3.2.7-3.87-1.36-3.87-1.36-.52-1.33-1.28-1.68-1.28-1.68-1.05-.72.08-.7.08-.7 1.16.08 1.77 1.19 1.77 1.19 1.03 1.76 2.7 1.25 3.36.96.1-.75.4-1.25.73-1.54-2.55-.29-5.24-1.28-5.24-5.68 0-1.25.45-2.28 1.18-3.08-.12-.29-.51-1.46.11-3.05 0 0 .97-.31 3.17 1.18a10.9 10.9 0 0 1 5.77 0c2.2-1.49 3.17-1.18 3.17-1.18.62 1.59.23 2.76.11 3.05.74.8 1.18 1.83 1.18 3.08 0 4.41-2.69 5.39-5.26 5.67.41.36.78 1.06.78 2.14v3.17c0 .31.21.66.79.55A11.51 11.51 0 0 0 23.5 12C23.5 5.65 18.35.5 12 .5z" />
    </svg>
  );
}
