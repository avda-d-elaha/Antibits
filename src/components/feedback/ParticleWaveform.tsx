interface ParticleWaveformProps {
  active?: boolean;
  label?: string;
}

const BAR_HEIGHTS = [7, 13, 18, 11, 16, 9, 15, 8];

/**
 * Clean, rounded indeterminate activity indicator.
 * Used strictly for operations without measurable percentage progress.
 */
export function ParticleWaveform({ active = true, label = "Activity in progress" }: ParticleWaveformProps) {
  return (
    <div
      className="inline-flex items-center gap-2"
      role="status"
      aria-label={label}
    >
      <div className="inline-flex items-center gap-[3px] h-5" aria-hidden="true">
        {BAR_HEIGHTS.map((h, i) => (
          <span
            key={i}
            className={active ? "ab-wave-bar block w-[3px] rounded-full bg-accent" : "block w-[3px] rounded-full bg-fg-muted/40"}
            style={{
              height: `${h}px`,
              animationDelay: active ? `${i * 110}ms` : undefined,
            }}
          />
        ))}
      </div>
      {label && <span className="text-secondary text-fg-secondary">{label}</span>}
    </div>
  );
}
