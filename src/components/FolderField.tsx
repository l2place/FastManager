import { FolderOpen } from "lucide-react";
import { pickDirectory } from "../services/api";

interface FolderFieldProps {
  value: string;
  onChange: (v: string) => void;
  placeholder?: string;
  label?: string;
  hint?: string;
  id?: string;
}

export function FolderField({ value, onChange, placeholder, label, hint, id }: FolderFieldProps) {
  const browse = async () => {
    const dir = await pickDirectory("Choose folder", value || undefined);
    if (dir) onChange(dir);
  };
  return (
    <div>
      {label && (
        <label className="label" htmlFor={id}>
          {label}
        </label>
      )}
      <div className="flex gap-2">
        <input
          id={id}
          className="input font-mono text-[12px]"
          value={value}
          placeholder={placeholder}
          onChange={(e) => onChange(e.target.value)}
          spellCheck={false}
        />
        <button type="button" className="btn-secondary shrink-0 px-3" onClick={browse} title="Browse for a folder">
          <FolderOpen size={15} />
        </button>
      </div>
      {hint && <div className="hint">{hint}</div>}
    </div>
  );
}
