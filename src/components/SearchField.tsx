// The bar's search field. In Stremio it searches titles (the Search page follows the text); in a service,
// Enter runs that service's own search and Shift+Enter searches everywhere. "/" focuses it from anywhere.
import { useEffect, useRef } from "react";

export default function SearchField(props: {
  value: string;
  placeholder: string;
  onChange: (value: string) => void;
  onSubmit: (everywhere: boolean) => void;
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
    <label className="pr-field" data-testid="bar-search">
      <span aria-hidden="true" className="pr-field-icon">⌕</span>
      <input
        ref={ref}
        type="search"
        value={props.value}
        maxLength={200}
        placeholder={props.placeholder}
        aria-label={props.placeholder}
        onChange={(e) => props.onChange(e.target.value)}
        onKeyDown={(e) => {
          if (e.key === "Enter") props.onSubmit(e.shiftKey);
          if (e.key === "Escape") (e.target as HTMLInputElement).blur();
        }}
        data-testid="search-input"
      />
      <kbd className="pr-kbd" aria-hidden="true">/</kbd>
    </label>
  );
}
