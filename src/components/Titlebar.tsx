import { LogoMark } from "./Logo";
import { WindowControls } from "./WindowControls";

/** 36px frameless title bar: brand at the left, window controls at the right. */
export function Titlebar() {
  return (
    <header className="drag-region relative z-40 flex h-9 shrink-0 items-center border-b border-line bg-[#070707] pl-3.5">
      <div className="flex items-center gap-2.5">
        <LogoMark size={18} />
        <div className="flex flex-col leading-none">
          <span className="whitespace-nowrap text-[13px] font-bold leading-none text-ink-hi">FastManager</span>
          <span className="mt-0.5 whitespace-nowrap text-[9px] font-medium uppercase leading-none tracking-[0.1em] text-ink-low">
            Desktop Download Manager
          </span>
        </div>
      </div>
      <div className="no-drag ml-auto flex h-full items-center">
        <WindowControls />
      </div>
    </header>
  );
}
