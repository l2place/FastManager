import {
  File,
  FileArchive,
  FileAudio,
  FileImage,
  FileText,
  FileVideo,
  Magnet,
  Package,
  type LucideIcon,
} from "lucide-react";
import { extOf } from "../lib/format";

interface TypeStyle {
  icon: LucideIcon;
  color: string;
  bg: string;
  ring: string;
}

const STYLES: Record<string, TypeStyle> = {
  videos: { icon: FileVideo, color: "#FF6B7A", bg: "rgba(248,113,113,0.12)", ring: "rgba(248,113,113,0.25)" },
  music: { icon: FileAudio, color: "#C084FC", bg: "rgba(192,132,252,0.12)", ring: "rgba(192,132,252,0.25)" },
  documents: { icon: FileText, color: "#60A5FA", bg: "rgba(96,165,250,0.12)", ring: "rgba(96,165,250,0.25)" },
  archives: { icon: FileArchive, color: "#FBBF24", bg: "rgba(251,191,36,0.12)", ring: "rgba(251,191,36,0.25)" },
  software: { icon: Package, color: "#34D399", bg: "rgba(52,211,153,0.12)", ring: "rgba(52,211,153,0.25)" },
  images: { icon: FileImage, color: "#F472B6", bg: "rgba(244,114,182,0.12)", ring: "rgba(244,114,182,0.25)" },
  other: { icon: File, color: "#A1A1AA", bg: "rgba(161,161,170,0.1)", ring: "rgba(161,161,170,0.22)" },
  magnet: { icon: Magnet, color: "#FF6B7A", bg: "rgba(239,35,60,0.13)", ring: "rgba(239,35,60,0.3)" },
  torrent: { icon: FileArchive, color: "#FBBF24", bg: "rgba(251,191,36,0.12)", ring: "rgba(251,191,36,0.25)" },
};

export function styleForCategory(category: string, ext?: string): TypeStyle {
  const key = category in STYLES ? category : STYLES[ext ?? ""] ? (ext as string) : "other";
  return STYLES[key] ?? STYLES.other;
}

interface Props {
  category?: string;
  filename?: string;
  size?: number;
  className?: string;
}

export function FileTypeIcon({ category = "other", filename, size = 38, className }: Props) {
  const ext = filename ? extOf(filename) : "";
  const style = styleForCategory(category, ext);
  const Icon = style.icon;
  return (
    <div
      className={`flex shrink-0 items-center justify-center rounded-xl border ${className ?? ""}`}
      style={{
        width: size,
        height: size,
        background: style.bg,
        borderColor: style.ring,
        color: style.color,
      }}
      aria-hidden="true"
    >
      <Icon size={Math.round(size * 0.46)} strokeWidth={1.8} />
    </div>
  );
}
