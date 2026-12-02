interface BrandIconProps {
  size?: number;
  className?: string;
}

/**
 * Minimalist jbhttp "Run Monolith" (|▶) emblem matching the macOS/Windows app icon.
 */
export function BrandIcon({ size = 20, className }: BrandIconProps) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 64 64"
      width={size}
      height={size}
      className={className}
      aria-label="jbhttp logo"
    >
      <defs>
        <linearGradient id="jbMonoBg" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stopColor="#22252C" />
          <stop offset="100%" stopColor="#13151A" />
        </linearGradient>
        <linearGradient id="jbMonoBar" x1="0%" y1="0%" x2="0%" y2="100%">
          <stop offset="0%" stopColor="#60A5FA" />
          <stop offset="100%" stopColor="#3574F0" />
        </linearGradient>
        <linearGradient id="jbMonoPlay" x1="0%" y1="0%" x2="100%" y2="100%">
          <stop offset="0%" stopColor="#6EE7B7" />
          <stop offset="100%" stopColor="#22C55E" />
        </linearGradient>
      </defs>

      <rect x="2" y="2" width="60" height="60" rx="14" fill="url(#jbMonoBg)" />
      <rect
        x="2.75"
        y="2.75"
        width="58.5"
        height="58.5"
        rx="13.25"
        fill="none"
        stroke="#FFFFFF"
        strokeOpacity="0.12"
        strokeWidth="1.5"
      />
      <rect x="16.5" y="17.5" width="5.5" height="29" rx="2.75" fill="url(#jbMonoBar)" />
      <path
        d="M 27 19.5 C 27 17.4 29.4 16.2 31.2 17.3 L 48.6 29.3 C 50.3 30.5 50.3 33.5 48.6 34.7 L 31.2 46.7 C 29.4 47.8 27 46.6 27 44.5 Z"
        fill="url(#jbMonoPlay)"
      />
    </svg>
  );
}
