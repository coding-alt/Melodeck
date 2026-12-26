import { useEffect, useState } from "react";
import { Music2 } from "lucide-react";

interface Props {
  coverUrl?: string;
  title: string;
  source?: string;
  className?: string;
  rounded?: "md" | "lg" | "full";
}

const palettes = [
  ["#0f8a68", "#54c7a1", "#f6d59a"],
  ["#b85b3b", "#ef9c72", "#f4d6a0"],
  ["#4e5eaa", "#8fa4e8", "#efd6ce"],
  ["#71569d", "#c398df", "#f2d9b7"],
  ["#2a7188", "#65b9ca", "#f0d39a"],
];

function paletteFor(value: string): string[] {
  let hash = 0;
  for (let i = 0; i < value.length; i += 1) hash = (hash * 31 + value.charCodeAt(i)) | 0;
  return palettes[Math.abs(hash) % palettes.length];
}

export function TrackArtwork({ coverUrl, title, source, className = "", rounded = "md" }: Props) {
  const [failed, setFailed] = useState(false);
  useEffect(() => setFailed(false), [coverUrl]);
  const palette = paletteFor(`${source ?? ""}:${title}`);
  return (
    <div
      className={`artwork artwork--${rounded} ${className}`}
      style={{ "--art-a": palette[0], "--art-b": palette[1], "--art-c": palette[2] } as React.CSSProperties}
      aria-hidden="true"
    >
      {coverUrl && !failed ? (
        <img src={coverUrl} alt="" loading="lazy" referrerPolicy="no-referrer" onError={() => setFailed(true)} />
      ) : (
        <div className="artwork__fallback">
          <span className="artwork__disc" />
          <Music2 size={18} />
        </div>
      )}
    </div>
  );
}
