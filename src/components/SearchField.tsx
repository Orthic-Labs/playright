// Stremio's search field: the Search page follows the text. "/" focuses it from any Stremio page.
import { useEffect, useRef } from "react";

export default function SearchField(props: {
  value: string;
  onChange: (value: string) => void;
  onSubmit: () => void;
}) {
  const ref = useRef<HTMLInputElement>(null);
  useEffect(() => {
    const key = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      const typing = target && (target.tagName === "INPUT" || target.tagName === "TEXTAREA" || target.isContentEditable);
      if (e.key === "/" && !typing && !e.ctrlKey && !e.metaKey && !e.altKey) {
        e.preventDefault();
        ref.current?.focus();
        ref.current?.select();
      }
    };
    window.addEventListener("keydown", key);
    return () => window.removeEventListener("keydown", key);
  }, []);
  return (
    <label className="pr-field" data-testid="stremio-search">
      <span aria-hidden="true" className="pr-field-icon">⌕</span>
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
      <kbd className="pr-kbd" aria-hidden="true">/</kbd>
    </label>
  );
}
