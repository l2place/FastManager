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
import { cn, extOf } from "../lib/format";

interface TypeStyle {
  icon: LucideIcon;
  accent: boolean;
}

const ICONS: Record<string, LucideIcon> = {
  videos: FileVideo,
  music: FileAudio,
  documents: FileText,
  archives: FileArchive,
  software: Package,
  images: FileImage,
  other: File,
  magnet: Magnet,
  torrent: FileArchive,
};

export function styleForCategory(category: string, ext?: string): TypeStyle {
  const key = category in ICONS ? category : ext && ext in ICONS ? ext : "other";
  return { icon: ICONS[key] ?? File, accent: key === "magnet" || key === "torrent" };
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
      className={cn(
        "flex shrink-0 items-center justify-center rounded-[3px] border",
        style.accent ? "border-accent/35 bg-accent-soft text-accent" : "border-line bg-field text-ink-mid",
        className
      )}
      style={{ width: size, height: size }}
      aria-hidden="true"
    >
      <Icon size={Math.min(16, Math.max(12, Math.round(size * 0.4)))} strokeWidth={1.5} />
    </div>
  );
}
