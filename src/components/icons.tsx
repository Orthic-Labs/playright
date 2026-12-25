// The app's line icons. Each is decoration: its button carries the name.
import type { ReactNode } from "react";

const icon = (body: ReactNode, size = 20, stroke = 2) => (
  <svg width={size} height={size} viewBox="0 0 24 24" fill="none" stroke="currentColor" strokeWidth={stroke} strokeLinecap="round" strokeLinejoin="round" aria-hidden="true">
    {body}
  </svg>
);

export const PlayIcon = ({ size = 16 }: { size?: number }) => (
  <svg width={size} height={size} viewBox="0 0 16 16" aria-hidden="true">
    <path d="M3 1.5v13l11-6.5z" fill="currentColor" />
  </svg>
);
export const PauseIcon = () => (
  <svg width="20" height="20" viewBox="0 0 20 20" aria-hidden="true">
    <rect x="4" y="3" width="4" height="14" rx="1" fill="currentColor" />
    <rect x="12" y="3" width="4" height="14" rx="1" fill="currentColor" />
  </svg>
);
export const MiniIcon = () => icon(<><rect x="3" y="4" width="18" height="16" rx="2" /><rect x="12" y="12" width="7" height="6" rx="1" fill="currentColor" /></>, 18, 1.8);
export const SettingsIcon = () => icon(<><circle cx="12" cy="12" r="3" /><path d="M12 2v3M12 19v3M2 12h3M19 12h3M5 5l2 2M17 17l2 2M19 5l-2 2M7 17l-2 2" /></>, 18, 1.8);
export const SearchIcon = () => icon(<><circle cx="11" cy="11" r="7" /><path d="M20 20l-4-4" /></>, 16);
export const BackIcon = ({ size = 20 }: { size?: number }) => icon(<path d="M15 5l-7 7 7 7" />, size, 2.4);
export const ForwardIcon = () => icon(<path d="M9 5l7 7-7 7" />, 18, 2.2);
export const ReloadIcon = () => icon(<path d="M20 11a8 8 0 1 0-2.3 6.2M20 4v7h-7" />, 17);
export const OutIcon = () => icon(<path d="M7 17L17 7M9 7h8v8" />, 17);
export const TickIcon = ({ size = 18 }: { size?: number }) => icon(<path d="M5 12l5 5L19 7" />, size, 2.6);
export const SoundIcon = ({ off }: { off?: boolean }) => icon(<path d={off ? "M4 9v6h4l5 4V5L8 9zM17 9l5 6M22 9l-5 6" : "M4 9v6h4l5 4V5L8 9zM17 9a4 4 0 010 6M19.5 6.5a8 8 0 010 11"} />, 20);
export const FullIcon = () => icon(<path d="M4 9V4h5M20 9V4h-5M4 15v5h5M20 15v5h-5" />, 20, 2.2);
