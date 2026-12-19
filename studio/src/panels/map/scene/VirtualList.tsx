// Small fixed-row virtual list shared by the Scene Atelier source and object
// lists. Renders only the visible window; the 500-row `.slice` cap is gone.

import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type CSSProperties,
  type MutableRefObject,
  type ReactNode,
} from "react";

interface Props<T> {
  items: readonly T[];
  rowHeight: number;
  height?: number | string;
  overscan?: number;
  renderRow: (item: T, index: number) => ReactNode;
  keyOf: (item: T, index: number) => string;
  empty?: ReactNode;
  style?: CSSProperties;
  listRef?: MutableRefObject<HTMLDivElement | null> | ((node: HTMLDivElement | null) => void);
}

export default function VirtualList<T>({
  items,
  rowHeight,
  height = "100%",
  overscan = 6,
  renderRow,
  keyOf,
  empty,
  style,
  listRef,
}: Props<T>) {
  const scrollRef = useRef<HTMLDivElement | null>(null);
  const [scrollTop, setScrollTop] = useState(0);
  const [viewport, setViewport] = useState(400);

  const setRefs = useCallback(
    (node: HTMLDivElement | null) => {
      scrollRef.current = node;
      if (typeof listRef === "function") listRef(node);
      else if (listRef && typeof listRef === "object") {
        (listRef as MutableRefObject<HTMLDivElement | null>).current = node;
      }
    },
    [listRef],
  );

  useEffect(() => {
    const node = scrollRef.current;
    if (!node) return;
    const measure = () => setViewport(node.clientHeight || 400);
    measure();
    const obs = new ResizeObserver(measure);
    obs.observe(node);
    return () => obs.disconnect();
  }, []);

  useEffect(() => {
    setScrollTop(0);
    if (scrollRef.current) scrollRef.current.scrollTop = 0;
  }, [items]);

  const total = items.length;
  const start = Math.max(0, Math.floor(scrollTop / rowHeight) - overscan);
  const visibleCount = Math.ceil(viewport / rowHeight) + overscan * 2;
  const end = Math.min(total, start + visibleCount);
  const rows: ReactNode[] = [];
  for (let i = start; i < end; i += 1) {
    const item = items[i]!;
    rows.push(
      <div
        key={keyOf(item, i)}
        style={{
          position: "absolute",
          top: i * rowHeight,
          left: 0,
          right: 0,
          height: rowHeight,
        }}
      >
        {renderRow(item, i)}
      </div>,
    );
  }

  return (
    <div
      ref={setRefs}
      className="uw-scroll"
      style={{ height, minHeight: 0, overflowY: "auto", position: "relative", ...style }}
      onScroll={(e) => setScrollTop(e.currentTarget.scrollTop)}
    >
      {total === 0 ? (
        empty
      ) : (
        <div style={{ height: total * rowHeight, position: "relative" }}>{rows}</div>
      )}
    </div>
  );
}
