// Stream's icons, all drawn by the shell's Icon. Each is decoration: its button carries the name. The table holds only the
// glyphs the shell has no match for.
import { Icon } from "@rightkit/react-shell/react";

const solid = { fill: "currentColor", stroke: "none" };
const glyphs = {
  start: [["path", { d: "M5 3v18l16-9z", ...solid }]],
  hold: [["rect", { x: "5", y: "4", width: "5", height: "16", rx: "1", ...solid }], ["rect", { x: "14", y: "4", width: "5", height: "16", rx: "1", ...solid }]],
  mini: [["rect", { x: "3", y: "4", width: "18", height: "16", rx: "2" }], ["rect", { x: "12", y: "12", width: "7", height: "6", rx: "1", ...solid }]],
  search: [["circle", { cx: "11", cy: "11", r: "7" }], ["path", { d: "M20 20l-4-4" }]],
  reload: [["path", { d: "M20 11a8 8 0 1 0-2.3 6.2M20 4v7h-7" }]],
  out: [["path", { d: "M7 17L17 7M9 7h8v8" }]],
} as const;

export const PlayIcon = ({ size = 16 }: { size?: number }) => <Icon name="start" glyphs={glyphs} size={size} />;
export const PauseIcon = () => <Icon name="hold" glyphs={glyphs} size={20} />;
export const MiniIcon = () => <Icon name="mini" glyphs={glyphs} size={18} />;
export const SearchIcon = () => <Icon name="search" glyphs={glyphs} />;
export const ReloadIcon = () => <Icon name="reload" glyphs={glyphs} size={17} />;
export const OutIcon = () => <Icon name="out" glyphs={glyphs} size={17} />;
export const SettingsIcon = () => <Icon name="settings" size={18} />;
export const BackIcon = ({ size = 20 }: { size?: number }) => <Icon name="chevron-left" size={size} />;
export const ForwardIcon = () => <Icon name="chevron-right" size={18} />;
export const TickIcon = ({ size = 18 }: { size?: number }) => <Icon name="check" size={size} />;
export const SoundIcon = ({ off }: { off?: boolean }) => <Icon name={off ? "volume-x" : "volume"} size={20} />;
export const FullIcon = () => <Icon name="maximize" size={20} />;
