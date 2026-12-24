import { type ReactNode, useEffect, useRef } from "react";

/** A line too long for its room slides to show its end, then comes back. */
export function Marquee({ children }: { children: ReactNode }) {
  const box = useRef<HTMLDivElement>(null);
  useEffect(() => {
    const element = box.current;
    if (!element) return;
    const measure = () => {
      const beyond = element.scrollWidth - element.clientWidth;
      element.toggleAttribute("data-sliding", beyond > 0);
      element.style.setProperty("--beyond", `${beyond}px`);
    };
    const observer = new ResizeObserver(measure);
    observer.observe(element);
    measure();
    return () => observer.disconnect();
  }, []);
  return (
    <div className="marquee" ref={box}>
      {children}
    </div>
  );
}
