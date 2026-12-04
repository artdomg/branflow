import React from "react";

interface BrandMarkProps {
  className?: string;
}

/**
 * BranFlow geometric Aperture Hex brand mark.
 * Uses current theme primary ink + electric cobalt accent facet.
 */
export const BrandMark: React.FC<BrandMarkProps> = ({
  className = "h-6 w-6",
}) => (
  <svg
    viewBox="0 0 64 64"
    fill="none"
    aria-hidden="true"
    className={`shrink-0 ${className}`}
  >
    <path
      d="M30.05 5.13L30.05 21.6L7.82 41.05Q4.5 43.96 4.5 39.55L4.5 22.99Q4.5 20 7.08 18.5Z"
      fill="var(--text-primary)"
    />
    <path
      d="M30.05 58.87L8.03 46.05L21.13 34.59L30.05 42.4Z"
      fill="var(--text-primary)"
    />
    <path
      d="M33.95 58.87L33.95 42.4L56.18 22.95Q59.5 20.04 59.5 24.45L59.5 41.01Q59.5 44 56.92 45.5Z"
      fill="var(--text-primary)"
    />
    <path
      d="M33.95 5.13L55.97 17.95L42.87 29.41L33.95 21.6Z"
      fill="#2563EB"
    />
  </svg>
);
