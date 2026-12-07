import { useState } from "react";
import { getInitials } from "../lib/format";

export function BrandMark({ size = 28 }: { size?: number }) {
  return (
    <svg
      width={size}
      height={size}
      viewBox="0 0 64 64"
      fill="none"
      xmlns="http://www.w3.org/2000/svg"
      className="shrink-0"
      aria-hidden="true"
    >
      <rect width="64" height="64" rx="16" fill="#4F46E5" />
      <path
        d="M32 14L46 46H38.5L35.4 38.4H28.6L25.5 46H18L32 14ZM32 24.4L30.1 32.8H33.9L32 24.4Z"
        fill="#FFFFFF"
      />
      <path d="M18 51H46" stroke="#A5B4FC" strokeWidth="3.5" strokeLinecap="round" />
      <circle cx="49" cy="17" r="5" fill="#34D399" />
    </svg>
  );
}

interface AvatarBadgeProps {
  name: string;
  email?: string | null;
  avatarUrl?: string | null;
  color: string;
  size?: "sm" | "md" | "lg";
}

export function AvatarBadge({
  name,
  email,
  avatarUrl,
  color,
  size = "md",
}: AvatarBadgeProps) {
  const [imgFailed, setImgFailed] = useState(false);

  const dims =
    size === "sm"
      ? "w-8 h-8 text-xs rounded-lg"
      : size === "lg"
        ? "w-11 h-11 text-sm rounded-xl"
        : "w-9 h-9 text-xs rounded-xl";

  if (avatarUrl && !imgFailed) {
    return (
      <img
        src={avatarUrl}
        alt={name}
        referrerPolicy="no-referrer"
        onError={() => setImgFailed(true)}
        className={`${dims} object-cover border border-zinc-200 dark:border-zinc-700 shrink-0`}
      />
    );
  }

  return (
    <div
      className={`${dims} flex items-center justify-center text-white font-semibold shrink-0`}
      style={{ backgroundColor: color }}
    >
      {getInitials(name, email)}
    </div>
  );
}
