export function BrandMark({ size = 24 }: { size?: number }) {
  return (
    <svg
      xmlns="http://www.w3.org/2000/svg"
      viewBox="0 0 64 64"
      width={size}
      height={size}
      className="shrink-0"
      aria-hidden="true"
    >
      <defs>
        <linearGradient id="launcherSunGrad" x1="0" y1="0" x2="1" y2="1">
          <stop offset="0%" stopColor="#E11D64" />
          <stop offset="55%" stopColor="#FB7185" />
          <stop offset="100%" stopColor="#FDBA74" />
        </linearGradient>
        <mask id="launcherViCut">
          <rect width="64" height="64" fill="#FFFFFF" />
          <rect x="8" y="34" width="48" height="2.4" fill="#000000" />
          <rect x="8" y="39.5" width="48" height="2.4" fill="#000000" />
        </mask>
      </defs>
      <rect
        x="3"
        y="3"
        width="58"
        height="58"
        rx="15"
        fill="url(#launcherSunGrad)"
        stroke="rgba(255,255,255,0.25)"
        strokeWidth="1.5"
      />
      <g mask="url(#launcherViCut)" fill="#FFFFFF">
        <path d="M11.5 18h8.4l7.1 20.5L34.1 18h8.4L30.8 46h-7.6L11.5 18Z" />
        <rect x="44.8" y="18" width="7.7" height="28" rx="1.6" />
      </g>
    </svg>
  );
}

