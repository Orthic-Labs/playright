// Stremio's search field: the Search page follows the text. Ctrl/⌘ K or "/" focuses it from any Stremio page.
import { useEffect, useRef } from "react";
import { SearchIcon } from "./icons";

export default function SearchField(props: {
  value: string;
  onChange: (value: string) => void;
  onSubmit: () => void;
  /** "Ctrl" or "⌘". */
  mod: string;
}) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing = target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable);
      const slash = e.key === "/" && !typing && !e.ctrlKey && !e.metaKey && !e.altKey;
      const k = e.key.toLowerCase() === "k" && (e.ctrlKey || e.metaKey) && !e.altKey && !e.shiftKey;
      if (slash || k) {
        // The shell opens its command list with the same keys; here they mean the search field.
        e.preventDefault();
        e.stopImmediatePropagation();
        ref.current?.focus();
        ref.current?.select();
      }
    };
    window.addEventListener("keydown", key, true);
    return () => window.removeEventListener("keydown", key, true);
  }, []);
  return (
    <label className="pr-field" data-testid="stremio-search">
      <span aria-hidden="true" className="pr-field-icon"><SearchIcon /></span>
      <input
        ref={ref}
        type="search"
        value={props.value}
        maxLength={200}
        placeholder="Search films and series"
        aria-label="Search films and series"
        onChange={(e) => props.onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") props.onSubmit();
          if (e.key === "Escape") (e.target as HTMLInputElement).blur();
        }}
        data-testid="search-input"
      />
      <kbd className="pr-kbd" aria-hidden="true">{props.mod === "⌘" ? "⌘K" : "Ctrl K"}</kbd>
    </label>
  );
}
