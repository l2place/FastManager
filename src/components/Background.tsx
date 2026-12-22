/** Application backdrop: dark surface with a red top glow and a fine grid. Deliberately static. */
export function Atmosphere() {
  return (
    <div className="atmosphere" aria-hidden="true">
      <div className="beam" />
    </div>
  );
}
